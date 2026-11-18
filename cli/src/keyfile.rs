//! Encrypted private key files, as defined in `protocol/SPEC.md` section 9.
//!
//! The 32-byte Ed25519 seed is encrypted with XChaCha20-Poly1305 under a key
//! derived from the passphrase with Argon2id. Everything needed to decrypt
//! (parameters, salt, nonce) is in the header, and the header is authenticated,
//! so parameters can be raised later without a format change.

use std::fmt;

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::XChaCha20Poly1305;
use ed25519_dalek::SigningKey;
use zeroize::Zeroizing;

pub const MAGIC: [u8; 4] = *b"QLK1";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
const PUBLIC_LEN: usize = 32;
const HEADER_LEN: usize = 4 + 12 + SALT_LEN + NONCE_LEN + PUBLIC_LEN;
const CIPHERTEXT_LEN: usize = 32 + 16;
pub const FILE_LEN: usize = HEADER_LEN + CIPHERTEXT_LEN;

/// Argon2id cost parameters, stored in each file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KdfParams {
    /// Memory in KiB.
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

impl KdfParams {
    /// Used for new keys: 64 MiB, 3 passes, 1 lane (the second recommended
    /// option in RFC 9106).
    pub const DEFAULT: KdfParams = KdfParams {
        memory_kib: 64 * 1024,
        iterations: 3,
        parallelism: 1,
    };

    /// Upper bounds accepted when reading a file, so a corrupt or hostile
    /// file cannot make the CLI allocate without limit.
    const MAX_MEMORY_KIB: u32 = 4 * 1024 * 1024;
    const MAX_ITERATIONS: u32 = 64;
    const MAX_PARALLELISM: u32 = 16;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    NotAKeyFile,
    BadParameters,
    /// Wrong passphrase, or the file was altered. The two cannot be told apart.
    WrongPassphrase,
    EmptyPassphrase,
    Random,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::NotAKeyFile => "not a QuitLock key file",
            Error::BadParameters => "key file has unsupported Argon2 parameters",
            Error::WrongPassphrase => "wrong PIN or password, or the key file is damaged",
            Error::EmptyPassphrase => "the PIN or password must not be empty",
            Error::Random => "could not get random bytes from the operating system",
        })
    }
}

impl std::error::Error for Error {}

/// The readable part of a key file. Available without the passphrase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub kdf: KdfParams,
    pub public_key: [u8; PUBLIC_LEN],
    salt: [u8; SALT_LEN],
    nonce: [u8; NONCE_LEN],
}

impl Header {
    fn encode(&self) -> [u8; HEADER_LEN] {
        let mut out = [0u8; HEADER_LEN];
        out[0..4].copy_from_slice(&MAGIC);
        out[4..8].copy_from_slice(&self.kdf.memory_kib.to_be_bytes());
        out[8..12].copy_from_slice(&self.kdf.iterations.to_be_bytes());
        out[12..16].copy_from_slice(&self.kdf.parallelism.to_be_bytes());
        out[16..32].copy_from_slice(&self.salt);
        out[32..56].copy_from_slice(&self.nonce);
        out[56..88].copy_from_slice(&self.public_key);
        out
    }

    /// Read and sanity-check the header of a key file.
    pub fn parse(file: &[u8]) -> Result<Header, Error> {
        if file.len() != FILE_LEN || file[0..4] != MAGIC {
            return Err(Error::NotAKeyFile);
        }
        let word = |at: usize| u32::from_be_bytes(file[at..at + 4].try_into().unwrap());
        let kdf = KdfParams {
            memory_kib: word(4),
            iterations: word(8),
            parallelism: word(12),
        };
        if kdf.memory_kib > KdfParams::MAX_MEMORY_KIB
            || kdf.iterations > KdfParams::MAX_ITERATIONS
            || kdf.parallelism > KdfParams::MAX_PARALLELISM
        {
            return Err(Error::BadParameters);
        }
        Ok(Header {
            kdf,
            salt: file[16..32].try_into().unwrap(),
            nonce: file[32..56].try_into().unwrap(),
            public_key: file[56..88].try_into().unwrap(),
        })
    }
}

fn cipher(passphrase: &[u8], header: &Header) -> Result<XChaCha20Poly1305, Error> {
    if passphrase.is_empty() {
        return Err(Error::EmptyPassphrase);
    }
    let params = Params::new(
        header.kdf.memory_kib,
        header.kdf.iterations,
        header.kdf.parallelism,
        Some(32),
    )
    .map_err(|_| Error::BadParameters)?;
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(passphrase, &header.salt, key.as_mut())
        .map_err(|_| Error::BadParameters)?;
    let key: &[u8; 32] = &key;
    Ok(XChaCha20Poly1305::new(key.into()))
}

/// Encrypt a signing key. Returns the complete file contents.
pub fn seal(key: &SigningKey, passphrase: &[u8], kdf: KdfParams) -> Result<Vec<u8>, Error> {
    let mut header = Header {
        kdf,
        public_key: key.verifying_key().to_bytes(),
        salt: [0; SALT_LEN],
        nonce: [0; NONCE_LEN],
    };
    getrandom::fill(&mut header.salt).map_err(|_| Error::Random)?;
    getrandom::fill(&mut header.nonce).map_err(|_| Error::Random)?;

    let header_bytes = header.encode();
    let seed = Zeroizing::new(key.to_bytes());
    let ciphertext = cipher(passphrase, &header)?
        .encrypt(
            (&header.nonce).into(),
            Payload {
                msg: seed.as_ref(),
                aad: &header_bytes,
            },
        )
        .expect("encryption of a 32-byte message cannot fail");

    let mut file = header_bytes.to_vec();
    file.extend_from_slice(&ciphertext);
    debug_assert_eq!(file.len(), FILE_LEN);
    Ok(file)
}

/// Decrypt a key file.
pub fn open(file: &[u8], passphrase: &[u8]) -> Result<SigningKey, Error> {
    let header = Header::parse(file)?;
    let seed = cipher(passphrase, &header)?
        .decrypt(
            (&header.nonce).into(),
            Payload {
                msg: &file[HEADER_LEN..],
                aad: &file[..HEADER_LEN],
            },
        )
        .map(Zeroizing::new)
        .map_err(|_| Error::WrongPassphrase)?;
    let seed: Zeroizing<[u8; 32]> = Zeroizing::new(
        seed.as_slice()
            .try_into()
            .map_err(|_| Error::WrongPassphrase)?,
    );
    let key = SigningKey::from_bytes(&seed);
    // The header is authenticated, so this only fails for a file that was
    // built wrongly in the first place.
    if key.verifying_key().to_bytes() != header.public_key {
        return Err(Error::NotAKeyFile);
    }
    Ok(key)
}

/// Make a new random signing key.
pub fn generate() -> Result<SigningKey, Error> {
    let mut seed = Zeroizing::new([0u8; 32]);
    getrandom::fill(seed.as_mut()).map_err(|_| Error::Random)?;
    Ok(SigningKey::from_bytes(&seed))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cheap parameters so tests stay fast.
    const FAST: KdfParams = KdfParams {
        memory_kib: 64,
        iterations: 1,
        parallelism: 1,
    };

    #[test]
    fn round_trip() {
        let key = generate().unwrap();
        let file = seal(&key, b"correct horse", FAST).unwrap();
        assert_eq!(file.len(), FILE_LEN);
        let opened = open(&file, b"correct horse").unwrap();
        assert_eq!(opened.to_bytes(), key.to_bytes());
    }

    #[test]
    fn header_is_readable_without_passphrase() {
        let key = generate().unwrap();
        let file = seal(&key, b"pw", FAST).unwrap();
        let header = Header::parse(&file).unwrap();
        assert_eq!(header.public_key, key.verifying_key().to_bytes());
        assert_eq!(header.kdf, FAST);
    }

    #[test]
    fn wrong_passphrase_is_rejected() {
        let file = seal(&generate().unwrap(), b"right", FAST).unwrap();
        assert_eq!(open(&file, b"wrong").unwrap_err(), Error::WrongPassphrase);
        assert_eq!(open(&file, b"").unwrap_err(), Error::EmptyPassphrase);
    }

    #[test]
    fn any_changed_byte_is_rejected() {
        let file = seal(&generate().unwrap(), b"pw", FAST).unwrap();
        for i in 0..file.len() {
            let mut bad = file.clone();
            bad[i] ^= 0x01;
            assert!(open(&bad, b"pw").is_err(), "byte {i} is not protected");
        }
    }

    #[test]
    fn plaintext_seed_is_not_in_the_file() {
        let key = generate().unwrap();
        let file = seal(&key, b"pw", FAST).unwrap();
        let seed = key.to_bytes();
        assert!(!file.windows(seed.len()).any(|w| w == seed));
    }

    #[test]
    fn two_seals_of_one_key_differ() {
        let key = generate().unwrap();
        assert_ne!(
            seal(&key, b"pw", FAST).unwrap(),
            seal(&key, b"pw", FAST).unwrap()
        );
    }

    #[test]
    fn rejects_wrong_size_magic_and_absurd_parameters() {
        let file = seal(&generate().unwrap(), b"pw", FAST).unwrap();
        assert_eq!(
            open(&file[..FILE_LEN - 1], b"pw").unwrap_err(),
            Error::NotAKeyFile
        );
        let mut magic = file.clone();
        magic[0] = b'X';
        assert_eq!(open(&magic, b"pw").unwrap_err(), Error::NotAKeyFile);
        let mut huge = file.clone();
        huge[4..8].copy_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(open(&huge, b"pw").unwrap_err(), Error::BadParameters);
    }
}
