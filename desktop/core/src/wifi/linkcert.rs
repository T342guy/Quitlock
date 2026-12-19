//! The link certificate (docs/src/protocol/wifi.md, "Link certificate"): a
//! computer's Noise key, signed once by an owner or partner key enrolled on
//! the phone. Over Wi-Fi more than the device in hand can reach the phone,
//! so the phone answers only a computer that shows one. It is not a bundle:
//! it changes nothing on the phone.

use std::fmt;

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};

use crate::bundle::{DEVICE_ID_LEN, KEY_ID_LEN, SIGNATURE_LEN, key_id};
use crate::cjson::Value;

const MAGIC: [u8; 4] = *b"QLL1";
/// What a signature covers before the payload, so that it can never also
/// count as a bundle's signature, or a bundle's as a certificate's.
pub const SIGN_PREFIX: &[u8] = b"QuitLock wifi link v1\0";
const MAX_PAYLOAD_LEN: usize = 512;
const DAY_MS: u64 = 24 * 60 * 60 * 1000;
/// How long a certificate the desktop programs make lasts.
pub const LIFETIME_MS: u64 = 365 * DAY_MS;
/// The longest the phone accepts.
pub const MAX_LIFETIME_MS: u64 = 400 * DAY_MS;
/// A certificate this close to expiring is made again the next time the key is unlocked.
pub const RENEW_WITHIN_MS: u64 = 30 * DAY_MS;
/// How far ahead of the phone's clock a computer's may be.
pub const CLOCK_SKEW_MS: u64 = 5 * 60 * 1000;

/// What a certificate says, read without checking it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkCert {
    pub device_id: [u8; DEVICE_ID_LEN],
    /// The computer's Noise static public key.
    pub link_key: [u8; 32],
    pub issued_ms: u64,
    pub expires_ms: u64,
    /// The key ID of the key that signed it.
    pub key_id: [u8; KEY_ID_LEN],
}

/// Why the phone refuses a certificate. The computer sees only `not_linked`;
/// the codes are for the shared vectors and the developer log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Malformed,
    WrongDevice,
    KeyMismatch,
    UnknownKey,
    BadSignature,
    NotYet,
    Expired,
    TooLong,
    Forgotten,
}

impl Problem {
    pub fn code(self) -> &'static str {
        match self {
            Problem::Malformed => "malformed",
            Problem::WrongDevice => "wrong_device",
            Problem::KeyMismatch => "key_mismatch",
            Problem::UnknownKey => "unknown_key",
            Problem::BadSignature => "bad_signature",
            Problem::NotYet => "not_yet",
            Problem::Expired => "expired",
            Problem::TooLong => "too_long",
            Problem::Forgotten => "forgotten",
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// A certificate for `link_key` on the phone with `device_id`, signed by
/// `key`, valid from `issued_ms` to `expires_ms`.
pub fn sign(
    key: &SigningKey,
    device_id: &[u8; DEVICE_ID_LEN],
    link_key: &[u8; 32],
    issued_ms: u64,
    expires_ms: u64,
) -> Vec<u8> {
    let payload = Value::object([
        ("device_id", Value::string(hex::encode(device_id))),
        ("expires", Value::Int(expires_ms)),
        ("issued", Value::Int(issued_ms)),
        ("link_key", Value::string(hex::encode(link_key))),
        ("type", Value::string("wifi_link")),
        ("v", Value::Int(1)),
    ])
    .encode()
    .expect("a link certificate's payload is always encodable");
    let signature = key.sign(&[SIGN_PREFIX, &payload].concat());
    let public = key.verifying_key().to_bytes();
    let mut out = Vec::with_capacity(6 + payload.len() + KEY_ID_LEN + SIGNATURE_LEN);
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    out.extend_from_slice(&payload);
    out.extend_from_slice(&key_id(&public));
    out.extend_from_slice(&signature.to_bytes());
    out
}

/// A certificate the desktop programs make now: [`LIFETIME_MS`] from `now_ms`.
pub fn issue(
    key: &SigningKey,
    device_id: &[u8; DEVICE_ID_LEN],
    link_key: &[u8; 32],
    now_ms: u64,
) -> Vec<u8> {
    sign(key, device_id, link_key, now_ms, now_ms + LIFETIME_MS)
}

/// Whether a certificate should be made again: it cannot be read, or it
/// expires within [`RENEW_WITHIN_MS`].
pub fn needs_renewal(bytes: &[u8], now_ms: u64) -> bool {
    decode(bytes).is_none_or(|(cert, _, _)| cert.expires_ms <= now_ms + RENEW_WITHIN_MS)
}

/// Read a certificate: what it says, its payload bytes and its signature.
/// Checks the form only (step 1 of the phone's checks), not the signature.
pub fn decode(bytes: &[u8]) -> Option<(LinkCert, &[u8], [u8; SIGNATURE_LEN])> {
    if bytes.len() < 6 || bytes[..4] != MAGIC {
        return None;
    }
    let len = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    if len > MAX_PAYLOAD_LEN || bytes.len() != 6 + len + KEY_ID_LEN + SIGNATURE_LEN {
        return None;
    }
    let payload = &bytes[6..6 + len];
    let Value::Object(fields) = Value::parse(payload).ok()? else {
        return None;
    };
    let keys: Vec<&str> = fields.keys().map(String::as_str).collect();
    if keys != ["device_id", "expires", "issued", "link_key", "type", "v"] {
        return None;
    }
    let text = |name: &str| match fields.get(name) {
        Some(Value::String(s)) => Some(s.as_str()),
        _ => None,
    };
    let int = |name: &str| match fields.get(name) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    };
    if text("type")? != "wifi_link" || int("v")? != 1 {
        return None;
    }
    let mut cert = LinkCert {
        device_id: [0; DEVICE_ID_LEN],
        link_key: [0; 32],
        issued_ms: int("issued")?,
        expires_ms: int("expires")?,
        key_id: [0; KEY_ID_LEN],
    };
    lower_hex(text("device_id")?, &mut cert.device_id)?;
    lower_hex(text("link_key")?, &mut cert.link_key)?;
    let at = 6 + len;
    cert.key_id.copy_from_slice(&bytes[at..at + KEY_ID_LEN]);
    let mut signature = [0u8; SIGNATURE_LEN];
    signature.copy_from_slice(&bytes[at + KEY_ID_LEN..]);
    Some((cert, payload, signature))
}

/// Lowercase hex of exactly `out.len()` bytes, as every hex field in the protocol is.
fn lower_hex(text: &str, out: &mut [u8]) -> Option<()> {
    if text.bytes().any(|b| b.is_ascii_uppercase()) {
        return None;
    }
    hex::decode_to_slice(text, out).ok()
}

/// What the phone knows when it checks a certificate.
pub struct Phone<'a> {
    pub device_id: [u8; DEVICE_ID_LEN],
    /// The owner and partner public keys enrolled on it.
    pub enrolled: &'a [[u8; 32]],
    pub now_ms: u64,
    /// When **Forget computers on Wi-Fi** was last used, if ever.
    pub forget_ms: Option<u64>,
}

/// The phone's checks, in the order the protocol gives them. `remote_static`
/// is the Noise static key the computer just proved it holds. The phone has
/// its own implementation; this one is for the tests and the fake phone.
pub fn check(bytes: &[u8], remote_static: &[u8; 32], phone: &Phone) -> Result<LinkCert, Problem> {
    let (cert, payload, signature) = decode(bytes).ok_or(Problem::Malformed)?;
    if cert.device_id != phone.device_id {
        return Err(Problem::WrongDevice);
    }
    if cert.link_key != *remote_static {
        return Err(Problem::KeyMismatch);
    }
    let signer = phone
        .enrolled
        .iter()
        .find(|k| key_id(k) == cert.key_id)
        .ok_or(Problem::UnknownKey)?;
    let verifies = VerifyingKey::from_bytes(signer).is_ok_and(|key| {
        key.verify_strict(
            &[SIGN_PREFIX, payload].concat(),
            &Signature::from_bytes(&signature),
        )
        .is_ok()
    });
    if !verifies {
        return Err(Problem::BadSignature);
    }
    if cert.issued_ms > phone.now_ms + CLOCK_SKEW_MS {
        return Err(Problem::NotYet);
    }
    if cert.expires_ms <= phone.now_ms {
        return Err(Problem::Expired);
    }
    if cert.expires_ms.saturating_sub(cert.issued_ms) > MAX_LIFETIME_MS {
        return Err(Problem::TooLong);
    }
    if phone
        .forget_ms
        .is_some_and(|forget| cert.issued_ms < forget)
    {
        return Err(Problem::Forgotten);
    }
    Ok(cert)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: [u8; DEVICE_ID_LEN] = [5; DEVICE_ID_LEN];
    const LINK: [u8; 32] = [6; 32];
    const NOW: u64 = 1_800_000_000_000;

    fn key() -> SigningKey {
        SigningKey::from_bytes(&[3; 32])
    }

    fn phone(enrolled: &[[u8; 32]]) -> Phone<'_> {
        Phone {
            device_id: ID,
            enrolled,
            now_ms: NOW,
            forget_ms: None,
        }
    }

    #[test]
    fn a_certificate_from_an_enrolled_key_is_accepted() {
        let enrolled = [key().verifying_key().to_bytes()];
        let cert = check(&issue(&key(), &ID, &LINK, NOW), &LINK, &phone(&enrolled)).unwrap();
        assert_eq!(cert.expires_ms, NOW + LIFETIME_MS);
    }

    #[test]
    fn renewal_comes_in_the_last_month() {
        let cert = issue(&key(), &ID, &LINK, NOW);
        assert!(!needs_renewal(
            &cert,
            NOW + LIFETIME_MS - RENEW_WITHIN_MS - 1
        ));
        assert!(needs_renewal(&cert, NOW + LIFETIME_MS - RENEW_WITHIN_MS));
        assert!(needs_renewal(b"not a certificate", NOW));
    }

    #[test]
    fn a_forget_drops_older_certificates_only() {
        let enrolled = [key().verifying_key().to_bytes()];
        let mut phone = phone(&enrolled);
        phone.forget_ms = Some(NOW);
        let before = issue(&key(), &ID, &LINK, NOW - 1);
        assert_eq!(check(&before, &LINK, &phone), Err(Problem::Forgotten));
        assert!(check(&issue(&key(), &ID, &LINK, NOW), &LINK, &phone).is_ok());
    }

    #[test]
    fn a_trailing_byte_makes_it_malformed() {
        let enrolled = [key().verifying_key().to_bytes()];
        let mut cert = issue(&key(), &ID, &LINK, NOW);
        cert.push(0);
        assert_eq!(
            check(&cert, &LINK, &phone(&enrolled)),
            Err(Problem::Malformed)
        );
    }
}
