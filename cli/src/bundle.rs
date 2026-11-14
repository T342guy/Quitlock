//! Bundle envelope and payload, as defined in `protocol/SPEC.md`.
//!
//! This module only builds, signs and frames bundles. Deciding whether a
//! bundle is acceptable is the phone's job.

use std::fmt;

use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};

use crate::cjson::{self, Value};

pub const MAGIC: [u8; 4] = *b"QLB1";
/// Domain-separation prefix. The signed message is this followed by the payload bytes.
pub const SIGN_PREFIX: &[u8] = b"QuitLock bundle v1\0";
pub const FORMAT_VERSION: u64 = 1;
pub const MAX_PAYLOAD_LEN: usize = 1 << 20;
pub const MAX_SIGNATURES: usize = 8;

pub const KEY_ID_LEN: usize = 32;
pub const SIGNATURE_LEN: usize = 64;
pub const DEVICE_ID_LEN: usize = 16;

/// A key is identified by the SHA-256 of its 32-byte public key.
pub fn key_id(public_key: &[u8; 32]) -> [u8; KEY_ID_LEN] {
    Sha256::digest(public_key).into()
}

/// The exact bytes a signature covers for a given payload.
pub fn signed_message(payload: &[u8]) -> Vec<u8> {
    [SIGN_PREFIX, payload].concat()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub key_id: [u8; KEY_ID_LEN],
    pub signature: [u8; SIGNATURE_LEN],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    pub payload: Vec<u8>,
    pub signatures: Vec<Signature>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    Truncated,
    BadMagic,
    PayloadTooLarge,
    TooManySignatures,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DecodeError::Truncated => "bundle is truncated",
            DecodeError::BadMagic => "not a QuitLock bundle",
            DecodeError::PayloadTooLarge => "payload is larger than 1 MiB",
            DecodeError::TooManySignatures => "more than 8 signatures",
        })
    }
}

impl std::error::Error for DecodeError {}

impl Envelope {
    pub fn new(payload: Vec<u8>) -> Envelope {
        Envelope {
            payload,
            signatures: Vec::new(),
        }
    }

    /// Append a signature over the payload exactly as it is held here.
    pub fn sign(&mut self, key: &SigningKey) {
        let signature = key.sign(&signed_message(&self.payload));
        self.signatures.push(Signature {
            key_id: key_id(&key.verifying_key().to_bytes()),
            signature: signature.to_bytes(),
        });
    }

    pub fn encode(&self) -> Vec<u8> {
        assert!(self.payload.len() <= MAX_PAYLOAD_LEN, "payload too large");
        assert!(
            self.signatures.len() <= MAX_SIGNATURES,
            "too many signatures"
        );
        let mut out = Vec::with_capacity(
            9 + self.payload.len() + self.signatures.len() * (KEY_ID_LEN + SIGNATURE_LEN),
        );
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&(self.payload.len() as u32).to_be_bytes());
        out.extend_from_slice(&self.payload);
        out.push(self.signatures.len() as u8);
        for sig in &self.signatures {
            out.extend_from_slice(&sig.key_id);
            out.extend_from_slice(&sig.signature);
        }
        out
    }

    /// Split an envelope off the front of `bytes`. Returns the envelope and
    /// whatever follows it. The payload is kept byte for byte and is not parsed.
    pub fn decode(bytes: &[u8]) -> Result<(Envelope, &[u8]), DecodeError> {
        let (magic, rest) = split(bytes, 4)?;
        if magic != MAGIC {
            return Err(DecodeError::BadMagic);
        }
        let (len, rest) = split(rest, 4)?;
        let len = u32::from_be_bytes(len.try_into().unwrap()) as usize;
        if len > MAX_PAYLOAD_LEN {
            return Err(DecodeError::PayloadTooLarge);
        }
        let (payload, rest) = split(rest, len)?;
        let (count, mut rest) = split(rest, 1)?;
        let count = count[0] as usize;
        if count > MAX_SIGNATURES {
            return Err(DecodeError::TooManySignatures);
        }
        let mut signatures = Vec::with_capacity(count);
        for _ in 0..count {
            let (key_id, after_id) = split(rest, KEY_ID_LEN)?;
            let (signature, after_sig) = split(after_id, SIGNATURE_LEN)?;
            signatures.push(Signature {
                key_id: key_id.try_into().unwrap(),
                signature: signature.try_into().unwrap(),
            });
            rest = after_sig;
        }
        Ok((
            Envelope {
                payload: payload.to_vec(),
                signatures,
            },
            rest,
        ))
    }
}

fn split(bytes: &[u8], at: usize) -> Result<(&[u8], &[u8]), DecodeError> {
    if bytes.len() < at {
        Err(DecodeError::Truncated)
    } else {
        Ok(bytes.split_at(at))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BundleType {
    Enrol,
    Config,
    Update,
    KeyAdd,
    KeyRemove,
    Exit,
}

impl BundleType {
    pub fn as_str(self) -> &'static str {
        match self {
            BundleType::Enrol => "enrol",
            BundleType::Config => "config",
            BundleType::Update => "update",
            BundleType::KeyAdd => "key_add",
            BundleType::KeyRemove => "key_remove",
            BundleType::Exit => "exit",
        }
    }
}

/// The signed content of a bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payload {
    pub bundle_type: BundleType,
    pub device_id: [u8; DEVICE_ID_LEN],
    /// Creation time in Unix milliseconds.
    pub seq: u64,
    /// Expiry time in Unix milliseconds.
    pub expires: u64,
    pub body: Value,
}

impl Payload {
    pub fn to_value(&self) -> Value {
        Value::object([
            ("v", Value::Int(FORMAT_VERSION)),
            ("type", Value::string(self.bundle_type.as_str())),
            ("device_id", Value::string(hex::encode(self.device_id))),
            ("seq", Value::Int(self.seq)),
            ("expires", Value::Int(self.expires)),
            ("body", self.body.clone()),
        ])
    }

    /// The canonical payload bytes, ready to be signed.
    pub fn encode(&self) -> Result<Vec<u8>, cjson::Error> {
        self.to_value().encode()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::Verifier;

    fn key() -> SigningKey {
        SigningKey::from_bytes(&[7; 32])
    }

    fn payload() -> Payload {
        Payload {
            bundle_type: BundleType::Exit,
            device_id: [0xab; DEVICE_ID_LEN],
            seq: 1_800_000_000_000,
            expires: 1_800_000_600_000,
            body: Value::object::<String>([]),
        }
    }

    #[test]
    fn payload_encoding_is_canonical() {
        assert_eq!(
            String::from_utf8(payload().encode().unwrap()).unwrap(),
            r#"{"body":{},"device_id":"abababababababababababababababab","expires":1800000600000,"seq":1800000000000,"type":"exit","v":1}"#
        );
    }

    #[test]
    fn envelope_round_trips_and_returns_trailing_bytes() {
        let mut envelope = Envelope::new(payload().encode().unwrap());
        envelope.sign(&key());
        let mut bytes = envelope.encode();
        bytes.extend_from_slice(b"tail");
        let (decoded, rest) = Envelope::decode(&bytes).unwrap();
        assert_eq!(decoded, envelope);
        assert_eq!(rest, b"tail");
    }

    #[test]
    fn signature_covers_prefix_and_exact_payload() {
        let mut envelope = Envelope::new(b"not even json".to_vec());
        envelope.sign(&key());
        let sig = &envelope.signatures[0];
        assert_eq!(sig.key_id, key_id(&key().verifying_key().to_bytes()));
        let signature = ed25519_dalek::Signature::from_bytes(&sig.signature);
        let verifying = key().verifying_key();
        assert!(verifying
            .verify(&signed_message(&envelope.payload), &signature)
            .is_ok());
        assert!(verifying.verify(&envelope.payload, &signature).is_err());
    }

    #[test]
    fn decode_rejects_bad_framing() {
        let mut envelope = Envelope::new(payload().encode().unwrap());
        envelope.sign(&key());
        let good = envelope.encode();

        for cut in 0..good.len() {
            assert_eq!(
                Envelope::decode(&good[..cut]).unwrap_err(),
                DecodeError::Truncated,
                "cut at {cut}"
            );
        }

        let mut bad_magic = good.clone();
        bad_magic[3] = b'2';
        assert_eq!(
            Envelope::decode(&bad_magic).unwrap_err(),
            DecodeError::BadMagic
        );

        let mut huge = good.clone();
        huge[4..8].copy_from_slice(&((MAX_PAYLOAD_LEN as u32) + 1).to_be_bytes());
        assert_eq!(
            Envelope::decode(&huge).unwrap_err(),
            DecodeError::PayloadTooLarge
        );

        let mut many = good.clone();
        many[8 + envelope.payload.len()] = (MAX_SIGNATURES as u8) + 1;
        assert_eq!(
            Envelope::decode(&many).unwrap_err(),
            DecodeError::TooManySignatures
        );
    }
}
