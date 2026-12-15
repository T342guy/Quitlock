//! Bundle envelope and payload, as defined in `docs/src/protocol/bundles.md`.
//!
//! This module only builds, signs and frames bundles. Deciding whether a
//! bundle is acceptable is the phone's job.

use std::fmt;

use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};

use crate::cjson::{self, Value};
use crate::rule::{MAX_PARTNERS, Rule};

pub const MAGIC: [u8; 4] = *b"QLB1";
/// Domain-separation prefix. The signed message is this followed by the payload bytes.
pub const SIGN_PREFIX: &[u8] = b"QuitLock bundle v1\0";
pub const FORMAT_VERSION: u64 = 1;
pub const MAX_PAYLOAD_LEN: usize = 1 << 20;
/// Enough for an owner, ten partners and a partner key being added.
pub const MAX_SIGNATURES: usize = 16;
/// Owner keys an enrolment may list.
pub const MAX_OWNER_KEYS: usize = 8;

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
            DecodeError::TooManySignatures => "more than 16 signatures",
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
    PartnerRemove,
    PhoneSecret,
    Exit,
    Rule,
}

impl BundleType {
    pub fn as_str(self) -> &'static str {
        match self {
            BundleType::Enrol => "enrol",
            BundleType::Config => "config",
            BundleType::Update => "update",
            BundleType::KeyAdd => "key_add",
            BundleType::KeyRemove => "key_remove",
            BundleType::PartnerRemove => "partner_remove",
            BundleType::PhoneSecret => "phone_secret",
            BundleType::Exit => "exit",
            BundleType::Rule => "rule",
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

    /// The canonical payload bytes, ready to be signed. Refuses one larger
    /// than an envelope may carry (a config with very long lists), so
    /// [`Envelope::encode`] never meets one.
    pub fn encode(&self) -> Result<Vec<u8>, cjson::Error> {
        let bytes = self.to_value().encode()?;
        if bytes.len() > MAX_PAYLOAD_LEN {
            return Err(cjson::Error::Unencodable(
                "the bundle is larger than 1 MiB; shorten the config's lists",
            ));
        }
        Ok(bytes)
    }
}

/// Lowercase hex of an exact byte length, as section 1 of the protocol requires.
fn fixed_hex<const N: usize>(value: Option<&Value>) -> Option<[u8; N]> {
    let Some(Value::String(text)) = value else {
        return None;
    };
    if text.len() != N * 2
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return None;
    }
    hex::decode(text).ok()?.try_into().ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Owner,
    Partner,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Owner => "owner",
            Role::Partner => "partner",
        }
    }
}

/// A body whose shape has been checked against section 4 of the protocol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    Enrol {
        owner_keys: Vec<[u8; 32]>,
        /// None to ten.
        partner_keys: Vec<[u8; 32]>,
        /// Only with partners, and one they can meet.
        rule: Option<Rule>,
        config: Value,
    },
    Config {
        config: Value,
        /// The config this one replaces, if the bundle says (protocol 4.2):
        /// the phone accepts it only while that is the config in force.
        replaces: Option<Value>,
    },
    Update {
        apk_sha256: [u8; 32],
        apk_size: u64,
    },
    KeyAdd {
        public_key: [u8; 32],
        role: Role,
    },
    KeyRemove {
        public_key: [u8; 32],
        role: Role,
    },
    /// Removes the partner key named, or with none, the one partner: key and
    /// phone secret (protocol 4.6).
    PartnerRemove {
        public_key: Option<[u8; 32]>,
    },
    /// A new rule for how many partners changes need.
    SetRule {
        rule: Rule,
    },
    /// That role's phone PIN or password, as an Argon2id hash of their key's
    /// PIN or password ([`crate::phone_secret`]; protocol 4.7).
    PhoneSecret {
        role: Role,
        kind: crate::phone_secret::SecretKind,
        salt: [u8; 16],
        hash: [u8; 32],
        memory_kib: u32,
        iterations: u32,
    },
    Exit,
}

impl Body {
    pub fn bundle_type(&self) -> BundleType {
        match self {
            Body::Enrol { .. } => BundleType::Enrol,
            Body::Config { .. } => BundleType::Config,
            Body::Update { .. } => BundleType::Update,
            Body::KeyAdd { .. } => BundleType::KeyAdd,
            Body::KeyRemove { .. } => BundleType::KeyRemove,
            Body::PartnerRemove { .. } => BundleType::PartnerRemove,
            Body::SetRule { .. } => BundleType::Rule,
            Body::PhoneSecret { .. } => BundleType::PhoneSecret,
            Body::Exit => BundleType::Exit,
        }
    }
}

/// A payload that passed steps 2a to 2e of the acceptance procedure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedPayload {
    pub device_id: [u8; DEVICE_ID_LEN],
    pub seq: u64,
    pub expires: u64,
    pub body: Body,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PayloadError {
    Malformed(&'static str),
    UnsupportedVersion(u64),
    UnsupportedType(String),
}

impl fmt::Display for PayloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PayloadError::Malformed(why) => write!(f, "malformed payload: {why}"),
            PayloadError::UnsupportedVersion(v) => write!(f, "unsupported format version {v}"),
            PayloadError::UnsupportedType(t) => write!(f, "unsupported bundle type '{t}'"),
        }
    }
}

impl std::error::Error for PayloadError {}

fn exact_keys(value: &Value, required: &[&str], optional: &[&str]) -> bool {
    let Value::Object(map) = value else {
        return false;
    };
    required.iter().all(|k| map.contains_key(*k))
        && map
            .keys()
            .all(|k| required.contains(&k.as_str()) || optional.contains(&k.as_str()))
}

/// Parse payload bytes the way the phone does (protocol section 5, steps 2a to 2e).
pub fn parse_payload(bytes: &[u8]) -> Result<ParsedPayload, PayloadError> {
    use PayloadError::Malformed;

    let root = Value::parse(bytes).map_err(|_| Malformed("not canonical JSON"))?;
    let Some(Value::Int(version)) = root.get("v") else {
        return Err(Malformed("no integer format version"));
    };
    if *version != FORMAT_VERSION {
        return Err(PayloadError::UnsupportedVersion(*version));
    }
    if !exact_keys(
        &root,
        &["v", "type", "device_id", "seq", "expires", "body"],
        &[],
    ) {
        return Err(Malformed("wrong set of top-level keys"));
    }
    let (Some(Value::String(type_name)), Some(Value::Int(seq)), Some(Value::Int(expires))) =
        (root.get("type"), root.get("seq"), root.get("expires"))
    else {
        return Err(Malformed("top-level key of the wrong type"));
    };
    let device_id: [u8; DEVICE_ID_LEN] =
        fixed_hex(root.get("device_id")).ok_or(Malformed("device_id is not 32 hex characters"))?;
    if expires <= seq {
        return Err(Malformed("expires is not after seq"));
    }
    let body = root.get("body").expect("checked by exact_keys");
    if !matches!(body, Value::Object(_)) {
        return Err(Malformed("body is not an object"));
    }

    let role_of = |body: &Value| -> Result<Role, PayloadError> {
        match body.get("role") {
            Some(Value::String(r)) if r == "owner" => Ok(Role::Owner),
            Some(Value::String(r)) if r == "partner" => Ok(Role::Partner),
            _ => Err(Malformed("bad role")),
        }
    };
    let key_and_role = |body: &Value| -> Result<([u8; 32], Role), PayloadError> {
        if !exact_keys(body, &["public_key", "role"], &[]) {
            return Err(Malformed("wrong keys in body"));
        }
        let key = fixed_hex(body.get("public_key")).ok_or(Malformed("bad public_key"))?;
        Ok((key, role_of(body)?))
    };

    let body = match type_name.as_str() {
        "enrol" => {
            if !exact_keys(
                body,
                &["device_id", "owner_keys", "config"],
                &["partner_keys", "rule"],
            ) {
                return Err(Malformed("wrong keys in enrol body"));
            }
            if fixed_hex::<DEVICE_ID_LEN>(body.get("device_id")) != Some(device_id) {
                return Err(Malformed("enrol body device_id differs from the payload's"));
            }
            let Some(Value::Array(listed)) = body.get("owner_keys") else {
                return Err(Malformed("owner_keys is not an array"));
            };
            if listed.is_empty() || listed.len() > MAX_OWNER_KEYS {
                return Err(Malformed("owner_keys must list one to eight keys"));
            }
            let mut owner_keys = Vec::new();
            for item in listed {
                let key: [u8; 32] = fixed_hex(Some(item)).ok_or(Malformed("bad owner key"))?;
                if owner_keys.contains(&key) {
                    return Err(Malformed("duplicate owner key"));
                }
                owner_keys.push(key);
            }
            let mut partner_keys = Vec::new();
            if let Some(listed) = body.get("partner_keys") {
                let Value::Array(listed) = listed else {
                    return Err(Malformed("partner_keys is not an array"));
                };
                if listed.is_empty() || listed.len() as u64 > MAX_PARTNERS {
                    return Err(Malformed("partner_keys must list one to ten keys"));
                }
                for item in listed {
                    let key: [u8; 32] =
                        fixed_hex(Some(item)).ok_or(Malformed("bad partner key"))?;
                    if owner_keys.contains(&key) {
                        return Err(Malformed("partner key is also an owner key"));
                    }
                    if partner_keys.contains(&key) {
                        return Err(Malformed("duplicate partner key"));
                    }
                    partner_keys.push(key);
                }
            }
            let rule = match body.get("rule") {
                None => None,
                Some(value) => {
                    let rule = Rule::parse(value).ok_or(Malformed("bad rule"))?;
                    if !rule.fits(partner_keys.len() as u64) {
                        return Err(Malformed("the rule does not fit the partners"));
                    }
                    Some(rule)
                }
            };
            let Some(config @ Value::Object(_)) = body.get("config") else {
                return Err(Malformed("config is not an object"));
            };
            Body::Enrol {
                owner_keys,
                partner_keys,
                rule,
                config: config.clone(),
            }
        }
        "config" => {
            if !exact_keys(body, &["config"], &["replaces"]) {
                return Err(Malformed("wrong keys in config body"));
            }
            let Some(config @ Value::Object(_)) = body.get("config") else {
                return Err(Malformed("config is not an object"));
            };
            let replaces = match body.get("replaces") {
                None => None,
                Some(replaces @ Value::Object(_)) => Some(replaces.clone()),
                Some(_) => return Err(Malformed("replaces is not an object")),
            };
            Body::Config {
                config: config.clone(),
                replaces,
            }
        }
        "update" => {
            if !exact_keys(body, &["apk_sha256", "apk_size"], &[]) {
                return Err(Malformed("wrong keys in update body"));
            }
            let Some(Value::Int(apk_size)) = body.get("apk_size") else {
                return Err(Malformed("bad apk_size"));
            };
            Body::Update {
                apk_sha256: fixed_hex(body.get("apk_sha256")).ok_or(Malformed("bad apk_sha256"))?,
                apk_size: *apk_size,
            }
        }
        "key_add" => {
            let (public_key, role) = key_and_role(body)?;
            Body::KeyAdd { public_key, role }
        }
        "key_remove" => {
            let (public_key, role) = key_and_role(body)?;
            Body::KeyRemove { public_key, role }
        }
        "partner_remove" => {
            if !exact_keys(body, &[], &["public_key"]) {
                return Err(Malformed("wrong keys in partner_remove body"));
            }
            let public_key = match body.get("public_key") {
                None => None,
                some => Some(fixed_hex(some).ok_or(Malformed("bad public_key"))?),
            };
            Body::PartnerRemove { public_key }
        }
        "rule" => {
            if !exact_keys(body, &["rule"], &[]) {
                return Err(Malformed("wrong keys in rule body"));
            }
            let rule = body
                .get("rule")
                .and_then(Rule::parse)
                .ok_or(Malformed("bad rule"))?;
            Body::SetRule { rule }
        }
        "phone_secret" => {
            use crate::phone_secret::{ITERATIONS_RANGE, MEMORY_KIB_RANGE, SecretKind};
            let keys = ["role", "kind", "salt", "hash", "memory_kib", "iterations"];
            if !exact_keys(body, &keys, &[]) {
                return Err(Malformed("wrong keys in phone_secret body"));
            }
            let kind = match body.get("kind") {
                Some(Value::String(k)) => SecretKind::parse(k),
                _ => None,
            }
            .ok_or(Malformed("bad kind"))?;
            let number = |key: &str, range: std::ops::RangeInclusive<u32>| match body.get(key) {
                Some(Value::Int(n)) => u32::try_from(*n).ok().filter(|n| range.contains(n)),
                _ => None,
            };
            Body::PhoneSecret {
                role: role_of(body)?,
                kind,
                salt: fixed_hex(body.get("salt")).ok_or(Malformed("bad salt"))?,
                hash: fixed_hex(body.get("hash")).ok_or(Malformed("bad hash"))?,
                memory_kib: number("memory_kib", MEMORY_KIB_RANGE)
                    .ok_or(Malformed("memory_kib out of range"))?,
                iterations: number("iterations", ITERATIONS_RANGE)
                    .ok_or(Malformed("iterations out of range"))?,
            }
        }
        "exit" => {
            if !exact_keys(body, &[], &[]) {
                return Err(Malformed("exit body must be empty"));
            }
            Body::Exit
        }
        other => return Err(PayloadError::UnsupportedType(other.to_string())),
    };

    Ok(ParsedPayload {
        device_id,
        seq: *seq,
        expires: *expires,
        body,
    })
}

/// Check one signature against a known public key, over the exact payload bytes.
pub fn signature_is_valid(payload: &[u8], public_key: &[u8; 32], signature: &Signature) -> bool {
    let Ok(key) = ed25519_dalek::VerifyingKey::from_bytes(public_key) else {
        return false;
    };
    key_id(public_key) == signature.key_id
        && key
            .verify_strict(
                &signed_message(payload),
                &ed25519_dalek::Signature::from_bytes(&signature.signature),
            )
            .is_ok()
}

/// Add `key`'s signature to an already signed bundle file, for
/// `quitlock partner sign`. The payload and any bytes after the envelope (an
/// update's APK) are kept exactly as they are; only a signature is appended.
pub fn add_signature(bytes: &[u8], key: &SigningKey) -> Result<Vec<u8>, String> {
    let (mut envelope, rest) = Envelope::decode(bytes).map_err(|e| e.to_string())?;
    let id = key_id(&key.verifying_key().to_bytes());
    if envelope.signatures.iter().any(|s| s.key_id == id) {
        return Err("it already carries this key's signature".into());
    }
    if envelope.signatures.len() >= MAX_SIGNATURES {
        return Err("it already carries the most signatures a bundle can have".into());
    }
    envelope.sign(key);
    Ok([envelope.encode().as_slice(), rest].concat())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::Verifier;

    #[test]
    fn a_second_signature_keeps_the_payload_and_what_follows() {
        let mut envelope = Envelope::new(payload().encode().unwrap());
        envelope.sign(&key());
        let file = [envelope.encode().as_slice(), b"apk bytes"].concat();
        let partner = SigningKey::from_bytes(&[9; 32]);

        let both = add_signature(&file, &partner).unwrap();
        let (decoded, rest) = Envelope::decode(&both).unwrap();
        assert_eq!(decoded.payload, envelope.payload);
        assert_eq!(rest, b"apk bytes");
        assert_eq!(decoded.signatures.len(), 2);
        assert_eq!(decoded.signatures[0], envelope.signatures[0]);
        assert!(signature_is_valid(
            &decoded.payload,
            &partner.verifying_key().to_bytes(),
            &decoded.signatures[1]
        ));

        assert!(
            add_signature(&both, &partner)
                .unwrap_err()
                .contains("already")
        );
        assert!(add_signature(b"junk", &partner).is_err());
    }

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
        assert!(
            verifying
                .verify(&signed_message(&envelope.payload), &signature)
                .is_ok()
        );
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

    #[test]
    fn parse_accepts_what_encode_produces() {
        let parsed = parse_payload(&payload().encode().unwrap()).unwrap();
        assert_eq!(parsed.body, Body::Exit);
        assert_eq!(parsed.device_id, [0xab; DEVICE_ID_LEN]);
        assert_eq!(parsed.seq, 1_800_000_000_000);
    }

    fn with(key: &str, value: Option<Value>) -> Vec<u8> {
        let Value::Object(mut map) = payload().to_value() else {
            unreachable!()
        };
        match value {
            Some(v) => map.insert(key.to_string(), v),
            None => map.remove(key),
        };
        Value::Object(map).encode().unwrap()
    }

    #[test]
    fn parse_rejects_bad_shapes() {
        use PayloadError::*;
        let malformed = |bytes: Vec<u8>| matches!(parse_payload(&bytes), Err(Malformed(_)));

        assert!(malformed(b"{ }".to_vec()));
        assert!(malformed(with("v", None)));
        assert!(malformed(with("v", Some(Value::string("1")))));
        assert!(malformed(with("extra", Some(Value::Int(1)))));
        assert!(malformed(with("seq", None)));
        assert!(malformed(with("device_id", Some(Value::string("ab")))));
        assert!(malformed(with(
            "device_id",
            Some(Value::string("AB".repeat(16)))
        )));
        assert!(malformed(with("expires", Some(Value::Int(1)))));
        assert!(malformed(with("body", Some(Value::Int(1)))));
        assert!(malformed(with(
            "body",
            Some(Value::object([("x", Value::Int(1))]))
        )));
        assert_eq!(
            parse_payload(&with("v", Some(Value::Int(2)))),
            Err(UnsupportedVersion(2))
        );
        assert_eq!(
            parse_payload(&with("type", Some(Value::string("nuke")))),
            Err(UnsupportedType("nuke".into()))
        );
        // Version is judged before anything else about the payload.
        let mut both = payload().to_value();
        if let Value::Object(map) = &mut both {
            map.insert("v".into(), Value::Int(9));
            map.insert("extra".into(), Value::Int(1));
        }
        assert_eq!(
            parse_payload(&both.encode().unwrap()),
            Err(UnsupportedVersion(9))
        );
    }

    #[test]
    fn parse_checks_key_bodies() {
        let body = |role: &str, key: &str| {
            let mut p = payload();
            p.bundle_type = BundleType::KeyAdd;
            p.body = Value::object([
                ("public_key", Value::string(key)),
                ("role", Value::string(role)),
            ]);
            parse_payload(&p.encode().unwrap())
        };
        let key = "11".repeat(32);
        assert_eq!(
            body("partner", &key).unwrap().body,
            Body::KeyAdd {
                public_key: [0x11; 32],
                role: Role::Partner
            }
        );
        assert!(body("admin", &key).is_err());
        assert!(body("owner", "11").is_err());
    }

    #[test]
    fn signature_check_is_exact() {
        let mut envelope = Envelope::new(payload().encode().unwrap());
        envelope.sign(&key());
        let public = key().verifying_key().to_bytes();
        let sig = envelope.signatures[0].clone();
        assert!(signature_is_valid(&envelope.payload, &public, &sig));

        let mut other = envelope.payload.clone();
        *other.last_mut().unwrap() ^= 1;
        assert!(!signature_is_valid(&other, &public, &sig));

        let stranger = SigningKey::from_bytes(&[8; 32]).verifying_key().to_bytes();
        assert!(!signature_is_valid(&envelope.payload, &stranger, &sig));

        let mut bad = sig.clone();
        bad.signature[0] ^= 1;
        assert!(!signature_is_valid(&envelope.payload, &public, &bad));
    }
}
