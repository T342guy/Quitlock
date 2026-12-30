//! What a phone and a group's own server say to each other
//! (docs/src/protocol/group-server.md): the server's half. The phone's half
//! is `android/circle`, and `protocol/vectors/circle.json` keeps the two from
//! reading a message differently.
//!
//! The desktop programs do not use this. QuitLock Circle, the server, does.

mod address;
pub mod fields;
mod message;
pub mod names;
mod overview;
mod reply;
mod request;

pub use address::ServerAddress;
pub use message::{MAX_MESSAGE, SignedMessage, sign};
pub use names::Role;
pub use overview::{Device, Overview};
pub use reply::{Item, ItemKind, Leader, Refusal, Reply};
pub use request::{Answer, Ask, Request, Step, Sync};

use crate::bundle::{BundleType, DEVICE_ID_LEN, Payload, Role as BundleRole};
use crate::cjson::{self, Value};

/// The version of the messages.
pub const VERSION: u64 = 1;

/// How long a change made on the server can wait: as long as QuitLock lets
/// one wait for a partner.
pub const LIFETIME_MS: u64 = 7 * 24 * 60 * 60 * 1000;

/// The payload that makes `key` a partner of `device`. It must be signed by
/// that same key.
pub fn add_partner(
    device: [u8; DEVICE_ID_LEN],
    key: &[u8; 32],
    now_ms: u64,
) -> Result<Vec<u8>, cjson::Error> {
    let body = Value::object([
        ("public_key", Value::string(hex::encode(key))),
        ("role", Value::string(BundleRole::Partner.as_str())),
    ]);
    payload(BundleType::KeyAdd, device, now_ms, body)
}

/// The payload that replaces `current` with `proposed`. Naming the config it
/// replaces ties it to what people were shown.
pub fn change_config(
    device: [u8; DEVICE_ID_LEN],
    current: &Value,
    proposed: &Value,
    now_ms: u64,
) -> Result<Vec<u8>, cjson::Error> {
    let body = Value::object([("config", proposed.clone()), ("replaces", current.clone())]);
    payload(BundleType::Config, device, now_ms, body)
}

fn payload(
    bundle_type: BundleType,
    device_id: [u8; DEVICE_ID_LEN],
    now_ms: u64,
    body: Value,
) -> Result<Vec<u8>, cjson::Error> {
    Payload {
        bundle_type,
        device_id,
        seq: now_ms,
        expires: now_ms + LIFETIME_MS,
        body,
    }
    .encode()
}
