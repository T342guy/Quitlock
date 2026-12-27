//! The phone PIN or password: the same PIN or password that unlocks a
//! person's key file. The computer hashes it with Argon2id and sends the hash
//! in a signed `phone_secret` bundle, so the phone holds only the hash and
//! nothing can be set on the phone itself. The phone checks a typed secret
//! against it with the same parameters (android/core/.../People.kt,
//! `SecretHasher`); the shared `phone_secret_*` vectors, made from a known
//! password, keep the two in step.
//! See docs/src/design/authorisation.md, "Phone secrets".

use argon2::{Algorithm, Argon2, Params, Version};
use zeroize::Zeroizing;

use crate::bundle::Role;
use crate::cjson::Value;

/// What the phone asks for: digits on a number pad, or text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretKind {
    Pin,
    Password,
}

impl SecretKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SecretKind::Pin => "pin",
            SecretKind::Password => "password",
        }
    }

    /// For people: "PIN" or "password".
    pub fn words(self) -> &'static str {
        match self {
            SecretKind::Pin => "PIN",
            SecretKind::Password => "password",
        }
    }

    pub fn parse(text: &str) -> Option<SecretKind> {
        match text {
            "pin" => Some(SecretKind::Pin),
            "password" => Some(SecretKind::Password),
            _ => None,
        }
    }
}

/// The phone's own limits (`SecretRules` in the app).
pub const PIN_MAX: usize = 32;
pub const PASSWORD_MAX: usize = 128;

/// What new hashes use: the same as new key files (64 MiB, 3 passes, 1 lane).
pub const MEMORY_KIB: u32 = 64 * 1024;
pub const ITERATIONS: u32 = 3;

/// What a `phone_secret` bundle may carry, as the phone accepts it.
pub const MEMORY_KIB_RANGE: std::ops::RangeInclusive<u32> = 64 * 1024..=256 * 1024;
pub const ITERATIONS_RANGE: std::ops::RangeInclusive<u32> = 3..=16;

/// The kind of phone secret [secret] makes, or why the phone could not take
/// it: digits for a PIN, and for a password only the printable characters of
/// a US keyboard, which any phone keyboard types (no accents, no emoji).
/// The lower limits are the key file's, which are stricter than the phone's.
pub fn kind_of(secret: &str) -> Result<SecretKind, String> {
    let chars = secret.chars().count();
    if !secret.is_empty() && secret.chars().all(|c| c.is_ascii_digit()) {
        if chars > PIN_MAX {
            return Err(format!(
                "a PIN is at most {PIN_MAX} digits, since it is also typed on the phone; this has {chars}"
            ));
        }
        return Ok(SecretKind::Pin);
    }
    if chars > PASSWORD_MAX {
        return Err(format!(
            "a password is at most {PASSWORD_MAX} characters, since it is also typed on the phone; this has {chars}"
        ));
    }
    if let Some(c) = secret.chars().find(|c| !(' '..='~').contains(c)) {
        return Err(format!(
            "'{c}' cannot be used, since not every phone keyboard has it. Use letters a to z, digits, spaces and the symbols on a US keyboard"
        ));
    }
    Ok(SecretKind::Password)
}

/// Argon2id of [secret], 32 bytes, exactly as the phone computes it.
pub fn hash(
    secret: &str,
    salt: &[u8; 16],
    memory_kib: u32,
    iterations: u32,
) -> Result<Zeroizing<[u8; 32]>, String> {
    let params = Params::new(memory_kib, iterations, 1, Some(32))
        .map_err(|e| format!("bad hash parameters: {e}"))?;
    let mut out = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(secret.as_bytes(), salt, out.as_mut())
        .map_err(|e| format!("could not hash the PIN or password: {e}"))?;
    Ok(out)
}

/// A PIN or password, hashed for the phone: made once, while the typed
/// secret is at hand, and sent later for whichever role it is.
#[derive(Clone, PartialEq, Eq)]
pub struct Hashed {
    pub kind: SecretKind,
    salt: [u8; 16],
    hash: Zeroizing<[u8; 32]>,
}

impl std::fmt::Debug for Hashed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Hashed({})", self.kind.as_str())
    }
}

impl Hashed {
    /// Hash [secret] with a fresh random salt. Slow on purpose (Argon2id).
    pub fn of(secret: &str) -> Result<Hashed, String> {
        let mut salt = [0u8; 16];
        getrandom::fill(&mut salt).map_err(|_| "could not get random bytes for the salt")?;
        Hashed::with_salt(secret, &salt)
    }

    /// [Hashed::of] with a given salt, for the shared test vectors.
    pub fn with_salt(secret: &str, salt: &[u8; 16]) -> Result<Hashed, String> {
        Ok(Hashed {
            kind: kind_of(secret)?,
            salt: *salt,
            hash: hash(secret, salt, MEMORY_KIB, ITERATIONS)?,
        })
    }

    /// The body of a `phone_secret` bundle that gives it to [role].
    pub fn body(&self, role: Role) -> Value {
        Value::object([
            ("role", Value::string(role.as_str())),
            ("kind", Value::string(self.kind.as_str())),
            ("salt", Value::string(hex::encode(self.salt))),
            ("hash", Value::string(hex::encode(*self.hash))),
            ("memory_kib", Value::Int(u64::from(MEMORY_KIB))),
            ("iterations", Value::Int(u64::from(ITERATIONS))),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kind_follows_what_the_phone_takes() {
        assert_eq!(kind_of("12345678"), Ok(SecretKind::Pin));
        assert_eq!(kind_of("correct horse 42!"), Ok(SecretKind::Password));
        assert!(kind_of(&"1".repeat(33)).is_err());
        assert!(kind_of(&"a".repeat(129)).is_err());
        assert!(kind_of("naïve password").unwrap_err().contains("'ï'"));
    }

    #[test]
    fn the_body_names_its_parameters_and_never_the_secret() {
        let hashed = Hashed::with_salt("correct horse 42", &[7; 16]).unwrap();
        let body = hashed.body(Role::Owner);
        let text = String::from_utf8(body.encode().unwrap()).unwrap();
        assert!(text.contains("\"kind\":\"password\""), "{text}");
        assert!(text.contains("\"memory_kib\":65536"), "{text}");
        assert!(!text.contains("correct horse"), "{text}");
        // Same password and salt, same hash; another salt, another hash.
        assert_eq!(
            hashed,
            Hashed::with_salt("correct horse 42", &[7; 16]).unwrap()
        );
        assert_ne!(
            hashed,
            Hashed::with_salt("correct horse 42", &[8; 16]).unwrap()
        );
        assert!(!format!("{hashed:?}").contains(&hex::encode(*hashed.hash)));
    }
}
