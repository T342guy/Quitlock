//! The invite file for a remote partner (docs/src/design/authorisation.md, "Becoming a partner";
//! docs/src/protocol/files.md).
//!
//! The owner's CLI writes it; the partner's CLI reads it to learn which phone
//! to make a `key_add` for. It holds no secrets and proves nothing: the phone
//! checks the reply bundle in full, and the partner compares fingerprints
//! with the owner over a call.

use crate::cjson::Value;
use crate::inspect::fingerprint;

/// The `quitlock_invite` field: this format's version.
pub const VERSION: u64 = 1;

/// An invite lasts as long as a bundle waiting for a partner.
pub const LIFETIME_MS: u64 = 7 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invite {
    pub device_id: [u8; 16],
    /// The owner keys enrolled on the phone when the invite was made, so
    /// the partner can read out their fingerprints.
    pub owner_keys: Vec<[u8; 32]>,
    pub created: u64,
    pub expires: u64,
}

impl Invite {
    /// Canonical JSON with a final newline.
    pub fn encode(&self) -> Vec<u8> {
        let value = Value::object([
            ("created", Value::Int(self.created)),
            ("device_id", Value::string(hex::encode(self.device_id))),
            ("expires", Value::Int(self.expires)),
            (
                "owner_keys",
                Value::strings(self.owner_keys.iter().map(hex::encode)),
            ),
            ("quitlock_invite", Value::Int(VERSION)),
        ]);
        let mut bytes = value.encode().expect("an invite always encodes");
        bytes.push(b'\n');
        bytes
    }

    pub fn parse(bytes: &[u8]) -> Result<Invite, String> {
        let text = bytes.strip_suffix(b"\n").unwrap_or(bytes);
        let value = Value::parse(text).map_err(|_| "this is not a QuitLock invite file")?;
        match value.get("quitlock_invite") {
            Some(Value::Int(VERSION)) => {}
            Some(Value::Int(v)) => {
                return Err(format!(
                    "this invite is format {v}, which this version of QuitLock does not read; update it"
                ));
            }
            _ => return Err("this is not a QuitLock invite file".into()),
        }
        let int = |key: &str| match value.get(key) {
            Some(Value::Int(n)) => Ok(*n),
            _ => Err(format!("the invite has no valid {key}")),
        };
        let device_id = match value.get("device_id") {
            Some(Value::String(s)) => {
                let mut id = [0u8; 16];
                hex::decode_to_slice(s, &mut id)
                    .map_err(|_| "the invite has a malformed device ID")?;
                id
            }
            _ => return Err("the invite has no device ID".into()),
        };
        let owner_keys = match value.get("owner_keys") {
            Some(Value::Array(keys)) if !keys.is_empty() && keys.len() <= 8 => keys
                .iter()
                .map(|k| match k {
                    Value::String(s) => hex::decode(s)
                        .ok()
                        .and_then(|b| b.try_into().ok())
                        .ok_or("the invite has a malformed owner key"),
                    _ => Err("the invite has a malformed owner key"),
                })
                .collect::<Result<Vec<[u8; 32]>, _>>()?,
            _ => return Err("the invite names no owner key".into()),
        };
        Ok(Invite {
            device_id,
            owner_keys,
            created: int("created")?,
            expires: int("expires")?,
        })
    }

    /// The owner keys as people compare them.
    pub fn owner_fingerprints(&self) -> Vec<String> {
        self.owner_keys.iter().map(fingerprint).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Invite {
        Invite {
            device_id: [0xab; 16],
            owner_keys: vec![[1; 32], [2; 32]],
            created: 1_700_000_000_000,
            expires: 1_700_000_000_000 + LIFETIME_MS,
        }
    }

    #[test]
    fn round_trip() {
        let invite = sample();
        let bytes = invite.encode();
        assert!(bytes.ends_with(b"}\n"));
        assert_eq!(Invite::parse(&bytes).unwrap(), invite);
        assert_eq!(invite.owner_fingerprints().len(), 2);
    }

    #[test]
    fn refuses_what_is_not_an_invite() {
        assert!(Invite::parse(b"QLB1....").is_err());
        assert!(
            Invite::parse(br#"{"quitlock_invite":2}"#)
                .unwrap_err()
                .contains("format 2")
        );
        let no_keys = String::from_utf8(sample().encode()).unwrap().replace(
            &format!(
                "\"{}\",\"{}\"",
                hex::encode([1u8; 32]),
                hex::encode([2u8; 32])
            ),
            "",
        );
        assert!(Invite::parse(no_keys.as_bytes()).is_err());
    }
}
