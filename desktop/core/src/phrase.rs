//! Recovery phrases and the rules for what unlocks a key file
//! (docs/src/design/authorisation.md, "Phone secrets"; docs/src/protocol/files.md).
//!
//! The phrase is the key's 32-byte seed as 24 words of the BIP-39 English
//! word list, with BIP-39's checksum. The words encode the seed itself;
//! BIP-39's own seed derivation (PBKDF2 with a passphrase) is not used.

use std::fmt;

use ed25519_dalek::SigningKey;
use zeroize::Zeroizing;

/// Words in a recovery phrase.
pub const WORDS: usize = 24;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// Not 24 words.
    WordCount(usize),
    /// A word that is not on the list: its position, from 1.
    UnknownWord(usize),
    /// Every word is on the list, but the checksum does not match: a word
    /// is wrong or two are swapped.
    Checksum,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::WordCount(n) => write!(f, "a recovery phrase has {WORDS} words; this has {n}"),
            Error::UnknownWord(i) => write!(
                f,
                "word {i} is not a recovery phrase word; check its spelling"
            ),
            Error::Checksum => write!(
                f,
                "the words do not check out: one of them is wrong, or two are in the wrong order"
            ),
        }
    }
}

impl std::error::Error for Error {}

/// The recovery phrase of `key`: 24 words, separated by single spaces.
pub fn of(key: &SigningKey) -> Zeroizing<String> {
    let seed = Zeroizing::new(key.to_bytes());
    let mnemonic = bip39::Mnemonic::from_entropy_in(bip39::Language::English, seed.as_ref())
        .expect("32 bytes is a valid BIP-39 entropy length");
    Zeroizing::new(mnemonic.words().collect::<Vec<_>>().join(" "))
}

/// The key a recovery phrase encodes. Case and spacing do not matter.
pub fn key_from(phrase: &str) -> Result<SigningKey, Error> {
    let normal = Zeroizing::new(phrase.to_lowercase());
    let words: Vec<&str> = normal.split_whitespace().collect();
    if words.len() != WORDS {
        return Err(Error::WordCount(words.len()));
    }
    let list = bip39::Language::English;
    for (i, word) in words.iter().enumerate() {
        if list.find_word(word).is_none() {
            return Err(Error::UnknownWord(i + 1));
        }
    }
    let joined = Zeroizing::new(words.join(" "));
    let mnemonic =
        bip39::Mnemonic::parse_in_normalized(list, &joined).map_err(|_| Error::Checksum)?;
    let (entropy, len) = mnemonic.to_entropy_array();
    let entropy = Zeroizing::new(entropy);
    let seed: Zeroizing<[u8; 32]> = Zeroizing::new(
        entropy[..len]
            .try_into()
            .map_err(|_| Error::WordCount(words.len()))?,
    );
    Ok(SigningKey::from_bytes(&seed))
}

/// What a new key file is unlocked by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlock {
    Pin,
    Password,
}

pub const PIN_MIN: usize = 8;
pub const PASSWORD_MIN: usize = 10;

/// Check what was chosen to unlock a new key file: digits only make a PIN
/// of at least 8 digits, anything else a password of at least 10
/// characters. It is also the person's phone PIN or password, so it must be
/// one the phone's keypad can type ([`crate::phone_secret::kind_of`]).
/// Existing key files are not checked.
pub fn check_new(secret: &str) -> Result<Unlock, String> {
    crate::phone_secret::kind_of(secret)?;
    let chars = secret.chars().count();
    if !secret.is_empty() && secret.chars().all(|c| c.is_ascii_digit()) {
        if chars < PIN_MIN {
            return Err(format!(
                "a PIN for a key file is at least {PIN_MIN} digits; this has {chars}"
            ));
        }
        return Ok(Unlock::Pin);
    }
    if chars < PASSWORD_MIN {
        return Err(format!(
            "a password for a key file is at least {PASSWORD_MIN} characters; this has {chars}"
        ));
    }
    Ok(Unlock::Password)
}

/// Said when a PIN is chosen for a key file.
pub const PIN_WARNING: &str = "A PIN is easy to type, but anyone who copies the key file can try every PIN\n  on their own computer, without limit. A password resists that far better.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phrase_brings_back_the_same_key() {
        let key = crate::keyfile::generate().unwrap();
        let phrase = of(&key);
        assert_eq!(phrase.split(' ').count(), WORDS);
        let back = key_from(&phrase).unwrap();
        assert_eq!(back.to_bytes(), key.to_bytes());
        // Case and spacing do not matter.
        let messy = format!("  {}\n", phrase.to_uppercase().replace(' ', "   "));
        assert_eq!(key_from(&messy).unwrap().to_bytes(), key.to_bytes());
    }

    #[test]
    fn the_phrase_encodes_the_seed_itself() {
        // BIP-39 test vector: 32 zero bytes of entropy.
        let key = SigningKey::from_bytes(&[0u8; 32]);
        let words = "abandon ".repeat(23) + "art";
        assert_eq!(*of(&key), words);
        let key = SigningKey::from_bytes(&[0xffu8; 32]);
        assert_eq!(*of(&key), "zoo ".repeat(23) + "vote");
    }

    #[test]
    fn mistakes_are_named() {
        let key = SigningKey::from_bytes(&[7u8; 32]);
        let phrase = of(&key);
        let mut words: Vec<&str> = phrase.split(' ').collect();
        assert_eq!(
            key_from(&words[..23].join(" ")).err(),
            Some(Error::WordCount(23))
        );
        words[4] = "notaword";
        assert_eq!(
            key_from(&words.join(" ")).err(),
            Some(Error::UnknownWord(5))
        );
        let mut words: Vec<&str> = phrase.split(' ').collect();
        words.swap(0, 1);
        if words[0] != words[1] {
            assert_eq!(key_from(&words.join(" ")).err(), Some(Error::Checksum));
        }
    }

    #[test]
    fn key_file_unlock_rules() {
        assert_eq!(check_new("12345678"), Ok(Unlock::Pin));
        assert!(check_new("1234567").is_err());
        assert_eq!(check_new("correct horse"), Ok(Unlock::Password));
        assert!(check_new("short pass").is_ok());
        assert!(check_new("shortpass").is_err());
        assert!(check_new("").is_err());
        // Also the phone PIN or password: only what the phone's keypad types.
        assert!(check_new("naïve password").is_err());
        assert!(check_new(&"1".repeat(33)).is_err());
    }
}
