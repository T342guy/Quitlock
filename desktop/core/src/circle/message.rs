//! How a phone signs what it sends (docs/src/protocol/group-server.md,
//! "Signed messages"). A phone makes one link key for each server it joins.
//! It signs reports only: it is no QuitLock key, so nothing it signs can
//! change a phone.

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};

/// Keeps a link signature from ever counting as one over a bundle, whose
/// prefix differs.
const PREFIX: &[u8] = b"QuitLock circle v1\0";
const MAGIC: &[u8; 4] = b"QLC1";

/// The largest message a server reads: a full page of history, or an app log.
pub const MAX_MESSAGE: usize = 2 * 1024 * 1024;

/// One message from a phone: its link key, the signature and the payload,
/// whose bytes are verified as they arrived. The key is trusted for nothing
/// until the server finds the phone it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedMessage<'a> {
    pub public_key: [u8; 32],
    signature: [u8; 64],
    pub payload: &'a [u8],
}

impl<'a> SignedMessage<'a> {
    /// The parts of `bytes`, unverified, or None if they are no message.
    pub fn decode(bytes: &'a [u8]) -> Option<SignedMessage<'a>> {
        if bytes.len() > MAX_MESSAGE {
            return None;
        }
        let rest = bytes.strip_prefix(MAGIC)?;
        let (public_key, rest) = rest.split_first_chunk()?;
        let (signature, payload) = rest.split_first_chunk()?;
        (!payload.is_empty()).then_some(SignedMessage {
            public_key: *public_key,
            signature: *signature,
            payload,
        })
    }

    pub fn verifies(&self) -> bool {
        VerifyingKey::from_bytes(&self.public_key).is_ok_and(|key| {
            key.verify_strict(
                &[PREFIX, self.payload].concat(),
                &Signature::from_bytes(&self.signature),
            )
            .is_ok()
        })
    }
}

/// `payload` signed with a phone's link key, as sent. Phones do this in
/// Kotlin; here it is for the shared vectors and the server's own tests.
pub fn sign(key: &SigningKey, payload: &[u8]) -> Vec<u8> {
    let signature = key.sign(&[PREFIX, payload].concat());
    [
        MAGIC.as_slice(),
        key.verifying_key().as_bytes(),
        &signature.to_bytes(),
        payload,
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle;

    fn key() -> SigningKey {
        SigningKey::from_bytes(&std::array::from_fn(|i| i as u8))
    }

    #[test]
    fn any_changed_byte_no_longer_verifies() {
        let bytes = sign(&key(), b"{\"v\":1}");
        assert!(SignedMessage::decode(&bytes).unwrap().verifies());
        for at in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[at] ^= 1;
            let verifies = SignedMessage::decode(&changed).is_some_and(|m| m.verifies());
            assert!(!verifies, "byte {at} changed and it still verified");
        }
    }

    #[test]
    fn a_link_signature_is_never_a_bundle_signature() {
        let bytes = sign(&key(), b"{}");
        let message = SignedMessage::decode(&bytes).unwrap();
        let as_bundle = bundle::Signature {
            key_id: bundle::key_id(&message.public_key),
            signature: message.signature,
        };
        assert!(!bundle::signature_is_valid(
            b"{}",
            &message.public_key,
            &as_bundle
        ));
    }

    #[test]
    fn garbage_is_refused() {
        let valid = sign(&key(), b"{}");
        for length in 0..valid.len() - 1 {
            assert_eq!(SignedMessage::decode(&valid[..length]), None, "{length}");
        }
        assert_eq!(SignedMessage::decode(&vec![0; MAX_MESSAGE + 1]), None);
    }
}
