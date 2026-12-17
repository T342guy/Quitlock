//! A partner joining in person may send their phone PIN or password in the
//! same step (docs/src/design/authorisation.md, "Becoming a partner"). The
//! phone takes it only from an enrolled partner key, and the key is
//! enrolled only once the owner confirms it on the phone. So it is sealed
//! while the key is unlocked, then held here, in memory only, and sent
//! once the phone shows the key enrolled.

use ed25519_dalek::SigningKey;
use quitlock_core::bundle::{BundleType, Role};
use quitlock_core::phone::{self, DAY_MS};
use quitlock_core::phone_secret::Hashed;
use quitlock_core::status::PhoneStatus;

/// A partner's phone PIN or password: a `phone_secret` bundle signed by
/// their key, waiting for that key to be enrolled. Never written to disk.
pub struct HeldSecret {
    /// The partner key that signed it.
    pub key: [u8; 32],
    /// The phone it was made for, as the hello names it.
    pub device_id: String,
    /// The sealed bundle.
    pub bytes: Vec<u8>,
    /// When the bundle expires (ms since 1970).
    pub expires: u64,
}

/// What to do with a [`HeldSecret`], from what the phone says now.
#[derive(Debug, PartialEq, Eq)]
pub enum Due {
    /// The key is the phone's one partner key: send it.
    Send,
    /// The owner has not confirmed the key yet, or this is another phone.
    Wait,
    /// It cannot be used; the words say why.
    Drop(&'static str),
}

impl HeldSecret {
    /// Seal `hashed` as the partner's phone PIN or password, signed by
    /// `key`, for the phone `device_id` (the hello's, in hex).
    pub fn seal(
        key: &SigningKey,
        device_id: &str,
        hashed: &Hashed,
    ) -> Result<HeldSecret, quitlock_core::Error> {
        let mut id = [0u8; quitlock_core::bundle::DEVICE_ID_LEN];
        hex::decode_to_slice(device_id, &mut id)
            .map_err(|_| "the phone reported a malformed device ID")?;
        let sealed = phone::seal(
            id,
            Some(key),
            BundleType::PhoneSecret,
            hashed.body(Role::Partner),
            false,
        )?;
        Ok(HeldSecret {
            key: key.verifying_key().to_bytes(),
            device_id: device_id.into(),
            bytes: sealed.bytes,
            expires: sealed.created + DAY_MS,
        })
    }

    /// Whether to send it now, given the status of the phone `device_id`.
    /// A phone PIN or password is for a single partner only, and the phone
    /// refuses one otherwise; this only saves sending it in vain.
    pub fn due(&self, device_id: &str, status: &PhoneStatus, now: u64) -> Due {
        if now >= self.expires {
            return Due::Drop("the owner had not confirmed your key within a day");
        }
        if device_id != self.device_id {
            return Due::Wait;
        }
        if status.partner_lock.is_some() {
            return Due::Drop("the phone has a partner's phone PIN or password already");
        }
        match status.partner_keys.as_slice() {
            [only] if *only == self.key => Due::Send,
            [] if waits_for_a_key(status) => Due::Wait,
            [] => Due::Drop("your key was not confirmed on the phone"),
            _ => Due::Drop(
                "the phone has more than one partner, and a phone PIN or password is for a single partner",
            ),
        }
    }
}

/// A new key is waiting for approval on the phone, or counting down.
fn waits_for_a_key(status: &PhoneStatus) -> bool {
    status.waiting.as_ref().is_some_and(|w| w.kind == "key_add")
        || status.pending.as_ref().is_some_and(|p| p.kind == "key_add")
}

#[cfg(test)]
mod tests {
    use super::*;
    use quitlock_core::status::{Pending, Waiting};

    const KEY: [u8; 32] = [7; 32];
    const PHONE: &str = "0a0b";

    fn held() -> HeldSecret {
        HeldSecret {
            key: KEY,
            device_id: PHONE.into(),
            bytes: vec![1, 2, 3],
            expires: 1_000,
        }
    }

    fn waiting_key() -> PhoneStatus {
        PhoneStatus {
            mode: "solo".into(),
            waiting: Some(Waiting {
                kind: "key_add".into(),
                approved: vec!["partner".into()],
                needs: vec!["owner".into()],
                expires: Some(1_000),
                approved_partners: Vec::new(),
                partners_needed: 0,
            }),
            ..PhoneStatus::default()
        }
    }

    fn enrolled(keys: &[[u8; 32]]) -> PhoneStatus {
        PhoneStatus {
            mode: "partner".into(),
            partner_keys: keys.to_vec(),
            ..PhoneStatus::default()
        }
    }

    #[test]
    fn it_is_the_partners_phone_pin_signed_by_their_key() {
        use quitlock_core::bundle::{self, Body, Envelope};
        let key = SigningKey::from_bytes(&[4; 32]);
        let hashed = Hashed::with_salt("7319", &[1; 16]).unwrap();
        let held = HeldSecret::seal(&key, "000102030405060708090a0b0c0d0e0f", &hashed).unwrap();
        assert_eq!(held.key, key.verifying_key().to_bytes());
        let (envelope, rest) = Envelope::decode(&held.bytes).unwrap();
        assert!(rest.is_empty());
        assert_eq!(envelope.signatures.len(), 1);
        assert_eq!(envelope.signatures[0].key_id, bundle::key_id(&held.key));
        let payload = bundle::parse_payload(&envelope.payload).unwrap();
        assert_eq!(payload.device_id, core::array::from_fn(|i| i as u8));
        assert_eq!(payload.expires, held.expires);
        assert_eq!(payload.expires, payload.seq + DAY_MS);
        assert!(matches!(
            payload.body,
            Body::PhoneSecret {
                role: Role::Partner,
                ..
            }
        ));
        assert!(HeldSecret::seal(&key, "not hex", &hashed).is_err());
    }

    #[test]
    fn it_waits_for_the_owner_then_goes_once_the_key_is_the_partner() {
        assert_eq!(held().due(PHONE, &waiting_key(), 10), Due::Wait);
        assert_eq!(held().due(PHONE, &enrolled(&[KEY]), 10), Due::Send);
    }

    #[test]
    fn it_waits_out_a_countdown_for_the_key() {
        let status = PhoneStatus {
            pending: Some(Pending {
                kind: "key_add".into(),
                remaining_ms: Some(5),
                deadline: Some(15),
            }),
            ..PhoneStatus::default()
        };
        assert_eq!(held().due(PHONE, &status, 10), Due::Wait);
    }

    #[test]
    fn another_phone_is_not_a_reason_to_give_up() {
        assert_eq!(held().due("ffff", &PhoneStatus::default(), 10), Due::Wait);
    }

    #[test]
    fn it_is_dropped_when_it_cannot_be_used() {
        let gone =
            |status: PhoneStatus, now: u64| matches!(held().due(PHONE, &status, now), Due::Drop(_));
        assert!(gone(waiting_key(), 1_000), "expired");
        assert!(
            gone(PhoneStatus::default(), 10),
            "the owner cancelled the key"
        );
        assert!(
            gone(enrolled(&[[9; 32]]), 10),
            "someone else is the partner"
        );
        assert!(gone(enrolled(&[KEY, [9; 32]]), 10), "two partners");
        let set = PhoneStatus {
            partner_lock: Some("pin".into()),
            ..enrolled(&[KEY])
        };
        assert!(gone(set, 10), "one was sent already");
    }
}
