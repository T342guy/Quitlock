//! Builds the shared test vectors and checks them against `protocol/vectors/`.
//!
//! Ed25519 signatures are deterministic, so the vectors are reproducible byte
//! for byte. After an intended change, regenerate with:
//!
//!     QUITLOCK_REGEN_VECTORS=1 cargo test --test vectors
//!
//! The signing keys here are test keys derived from public labels. They
//! protect nothing and must never be enrolled on a real device.

use std::path::PathBuf;

use ed25519_dalek::SigningKey;
use quitlock::bundle::{key_id, BundleType, Envelope, Payload, DEVICE_ID_LEN};
use quitlock::cjson::Value;
use serde_json::{json, Value as Json};
use sha2::{Digest, Sha256};

const NOW_MS: u64 = 1_800_000_000_000;
const MINUTE_MS: u64 = 60_000;
const DAY_MS: u64 = 24 * 60 * MINUTE_MS;
const DEVICE_ID: [u8; DEVICE_ID_LEN] = [
    0x51, 0x4c, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
];
const OTHER_DEVICE_ID: [u8; DEVICE_ID_LEN] = [0xee; DEVICE_ID_LEN];

fn test_key(name: &str) -> SigningKey {
    let seed: [u8; 32] = Sha256::digest(format!("quitlock test vector key: {name}")).into();
    SigningKey::from_bytes(&seed)
}

fn public_hex(key: &SigningKey) -> String {
    hex::encode(key.verifying_key().to_bytes())
}

fn config(blocklist: &[&str]) -> Value {
    Value::object([
        ("schema", Value::Int(1)),
        (
            "dns",
            Value::object([(
                "provider_host",
                Value::string("family-filter-dns.cleanbrowsing.org"),
            )]),
        ),
        ("delay", Value::object([("tier", Value::string("long"))])),
        (
            "apps",
            Value::object([
                ("install_policy", Value::string("trusted_installers")),
                (
                    "trusted_installers",
                    Value::strings(["com.android.vending", "org.fdroid.fdroid"]),
                ),
                ("blocklist", Value::strings(blocklist.iter().copied())),
                ("allowlist", Value::strings::<String>([])),
                ("browser_allowlist", Value::strings::<String>([])),
            ]),
        ),
        (
            "chrome",
            Value::object([
                ("force_safesearch", Value::Bool(true)),
                ("disable_incognito", Value::Bool(true)),
                ("url_blocklist", Value::strings::<String>([])),
                ("url_allowlist", Value::strings::<String>([])),
            ]),
        ),
    ])
}

/// Canonical JSON to serde_json, for embedding in the vector file.
fn to_json(value: &Value) -> Json {
    serde_json::from_slice(&value.encode().unwrap()).unwrap()
}

fn payload(bundle_type: BundleType, body: Value) -> Payload {
    Payload {
        bundle_type,
        device_id: DEVICE_ID,
        seq: NOW_MS - MINUTE_MS,
        expires: NOW_MS + DAY_MS,
        body,
    }
}

fn signed(payload: &Payload, keys: &[&SigningKey]) -> Envelope {
    let mut envelope = Envelope::new(payload.encode().unwrap());
    for key in keys {
        envelope.sign(key);
    }
    envelope
}

struct Keys {
    owner: SigningKey,
    owner2: SigningKey,
    partner: SigningKey,
    stranger: SigningKey,
}

/// Device state before the bundle arrives.
fn device(keys: &Keys, state: &str, partner: bool) -> Json {
    json!({
        "state": state,
        "device_id": hex::encode(DEVICE_ID),
        "owner_keys": [public_hex(&keys.owner)],
        "partner_key": if partner { json!(public_hex(&keys.partner)) } else { Json::Null },
        "last_seq": NOW_MS - DAY_MS,
        "pending_action": false,
        "config": to_json(&config(&[])),
    })
}

fn fresh_device() -> Json {
    json!({
        "state": "unarmed",
        "device_id": Json::Null,
        "owner_keys": [],
        "partner_key": Json::Null,
        "last_seq": 0,
        "pending_action": false,
        "config": Json::Null,
    })
}

fn vector(name: &str, description: &str, device: Json, bundle: Vec<u8>, expect: &str) -> Json {
    let expect = match expect {
        "accept" => json!({ "result": "accept" }),
        code => json!({ "result": "reject", "code": code }),
    };
    json!({
        "name": name,
        "description": description,
        "device": device,
        "now_ms": NOW_MS,
        "bundle_hex": hex::encode(bundle),
        "expect": expect,
    })
}

fn build() -> (Json, Json) {
    let keys = Keys {
        owner: test_key("owner"),
        owner2: test_key("owner2"),
        partner: test_key("partner"),
        stranger: test_key("stranger"),
    };

    let key_list: Vec<Json> = [
        ("owner", &keys.owner),
        ("owner2", &keys.owner2),
        ("partner", &keys.partner),
        ("stranger", &keys.stranger),
    ]
    .iter()
    .map(|(name, key)| {
        json!({
            "name": name,
            "public_key": public_hex(key),
            "key_id": hex::encode(key_id(&key.verifying_key().to_bytes())),
        })
    })
    .collect();
    let keys_json = json!({
        "warning": "Test keys only. The private keys are derivable from public labels (see README.md). Never enrol them on a real device.",
        "keys": key_list,
    });

    let solo = || device(&keys, "armed", false);
    let partnered = || device(&keys, "armed", true);
    let mut vectors = Vec::new();

    // --- enrol ---------------------------------------------------------
    let enrol_body = |owners: &[&SigningKey]| {
        Value::object([
            ("device_id", Value::string(hex::encode(DEVICE_ID))),
            (
                "owner_keys",
                Value::strings(owners.iter().map(|k| public_hex(k))),
            ),
            ("config", config(&[])),
        ])
    };
    let enrol = payload(BundleType::Enrol, enrol_body(&[&keys.owner]));

    vectors.push(vector(
        "enrol_valid",
        "Enrolment signed by the owner key it enrols, on a device with no keys.",
        fresh_device(),
        signed(&enrol, &[&keys.owner]).encode(),
        "accept",
    ));
    vectors.push(vector(
        "enrol_two_owners_valid",
        "Enrolment listing two owner keys, signed by one of them.",
        fresh_device(),
        signed(
            &payload(BundleType::Enrol, enrol_body(&[&keys.owner, &keys.owner2])),
            &[&keys.owner2],
        )
        .encode(),
        "accept",
    ));
    vectors.push(vector(
        "enrol_signed_by_unlisted_key",
        "Enrolment signed by a key that is not among the owner keys it lists.",
        fresh_device(),
        signed(&enrol, &[&keys.stranger]).encode(),
        "unknown_key",
    ));
    let mut corrupted = signed(&enrol, &[&keys.owner]);
    corrupted.signatures[0].signature[10] ^= 0x01;
    vectors.push(vector(
        "enrol_bad_signature",
        "Valid enrolment with one bit of the signature flipped.",
        fresh_device(),
        corrupted.encode(),
        "bad_signature",
    ));
    vectors.push(vector(
        "enrol_when_armed",
        "A correctly signed enrolment arriving at an armed device that already has keys.",
        solo(),
        signed(&enrol, &[&keys.owner]).encode(),
        "wrong_state",
    ));

    // --- config --------------------------------------------------------
    let config_body = |blocklist: &[&str]| Value::object([("config", config(blocklist))]);
    let tighten = payload(BundleType::Config, config_body(&["com.example.one"]));
    let good = signed(&tighten, &[&keys.owner]);

    vectors.push(vector(
        "config_valid",
        "Solo mode. Adds one app to the blocklist (tightening), signed by the owner.",
        solo(),
        good.encode(),
        "accept",
    ));

    // Same length as the signed payload, so only the signature check can catch it.
    let altered = payload(BundleType::Config, config_body(&["com.example.two"]));
    let mut tampered = good.clone();
    tampered.payload = altered.encode().unwrap();
    assert_eq!(tampered.payload.len(), good.payload.len());
    vectors.push(vector(
        "config_bad_signature",
        "Payload changed after signing: the blocklist entry differs from the one signed.",
        solo(),
        tampered.encode(),
        "bad_signature",
    ));
    vectors.push(vector(
        "config_unknown_key",
        "Validly signed by a key that is not enrolled on the device.",
        solo(),
        signed(&tighten, &[&keys.stranger]).encode(),
        "unknown_key",
    ));
    vectors.push(vector(
        "config_wrong_device",
        "Validly signed by the owner, but addressed to another device ID.",
        solo(),
        signed(
            &Payload {
                device_id: OTHER_DEVICE_ID,
                ..tighten.clone()
            },
            &[&keys.owner],
        )
        .encode(),
        "wrong_device",
    ));
    vectors.push(vector(
        "config_stale_sequence",
        "Sequence number equal to the last one the device accepted (a replay).",
        solo(),
        signed(
            &Payload {
                seq: NOW_MS - DAY_MS,
                ..tighten.clone()
            },
            &[&keys.owner],
        )
        .encode(),
        "stale_sequence",
    ));
    vectors.push(vector(
        "config_expired",
        "Expiry time equal to the current time. A bundle is valid only strictly before its expiry.",
        solo(),
        signed(
            &Payload {
                expires: NOW_MS,
                ..tighten.clone()
            },
            &[&keys.owner],
        )
        .encode(),
        "expired",
    ));
    vectors.push(vector(
        "config_sequence_in_future",
        "Sequence number more than 24 hours ahead of the device clock.",
        solo(),
        signed(
            &Payload {
                seq: NOW_MS + DAY_MS + 1,
                expires: NOW_MS + 2 * DAY_MS,
                ..tighten.clone()
            },
            &[&keys.owner],
        )
        .encode(),
        "sequence_in_future",
    ));
    vectors.push(vector(
        "config_unsigned",
        "Well-formed bundle carrying no signatures.",
        solo(),
        Envelope::new(tighten.encode().unwrap()).encode(),
        "missing_signature",
    ));

    let mut spaced = Envelope::new(tighten.encode().unwrap());
    spaced.payload.insert(1, b' ');
    spaced.sign(&keys.owner);
    vectors.push(vector(
        "config_non_canonical_payload",
        "Payload has a space after the opening brace. The signature is valid over those bytes, but the payload is not canonical JSON.",
        solo(),
        spaced.encode(),
        "malformed",
    ));

    let mut version_two = tighten.to_value();
    if let Value::Object(map) = &mut version_two {
        map.insert("v".into(), Value::Int(2));
    }
    let mut future = Envelope::new(version_two.encode().unwrap());
    future.sign(&keys.owner);
    vectors.push(vector(
        "config_unsupported_version",
        "Validly signed payload with format version 2.",
        solo(),
        future.encode(),
        "unsupported_version",
    ));

    let mut doubled = good.clone();
    doubled.sign(&keys.owner);
    vectors.push(vector(
        "config_duplicate_signature",
        "The same key signs twice.",
        solo(),
        doubled.encode(),
        "malformed",
    ));

    let bytes = good.encode();
    vectors.push(vector(
        "config_truncated",
        "Valid bundle with the final byte missing.",
        solo(),
        bytes[..bytes.len() - 1].to_vec(),
        "malformed",
    ));
    vectors.push(vector(
        "config_trailing_bytes",
        "Valid bundle followed by one extra byte. Only update bundles may be followed by data.",
        solo(),
        [bytes.as_slice(), &[0x00]].concat(),
        "malformed",
    ));
    let mut bad_magic = bytes.clone();
    bad_magic[..4].copy_from_slice(b"QLB2");
    vectors.push(vector(
        "config_bad_magic",
        "Valid bundle with the magic changed to QLB2.",
        solo(),
        bad_magic,
        "malformed",
    ));

    // --- exit ----------------------------------------------------------
    let exit = payload(BundleType::Exit, Value::object::<String>([]));
    vectors.push(vector(
        "exit_partner_mode_valid",
        "Partner mode. Signed exit carrying both the owner and the partner signature.",
        partnered(),
        signed(&exit, &[&keys.owner, &keys.partner]).encode(),
        "accept",
    ));
    vectors.push(vector(
        "exit_partner_mode_owner_only",
        "Partner mode. Signed exit carrying only the owner signature.",
        partnered(),
        signed(&exit, &[&keys.owner]).encode(),
        "insufficient_signatures",
    ));
    vectors.push(vector(
        "exit_solo_mode",
        "Solo mode has no signed exit; the keyless exit on the phone is the only way out.",
        solo(),
        signed(&exit, &[&keys.owner]).encode(),
        "not_permitted",
    ));

    let bundles_json = json!({
        "vector_format": 1,
        "about": "Shared QuitLock bundle test vectors. Generated by cli/tests/vectors.rs; do not edit by hand. See README.md in this directory.",
        "vectors": vectors,
    });
    (keys_json, bundles_json)
}

fn vectors_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../protocol/vectors")
}

#[test]
fn vectors_on_disk_match_generator() {
    let (keys, bundles) = build();
    let regen = std::env::var_os("QUITLOCK_REGEN_VECTORS").is_some();
    for (file, expected) in [("keys.json", keys), ("bundles.json", bundles)] {
        let path = vectors_dir().join(file);
        if regen {
            let text = serde_json::to_string_pretty(&expected).unwrap() + "\n";
            std::fs::write(&path, text).unwrap();
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
        let on_disk: Json = serde_json::from_str(&text).unwrap();
        assert_eq!(
            on_disk, expected,
            "{file} is out of date; see the comment at the top of this test"
        );
    }
}

#[test]
fn vector_names_are_unique_and_envelopes_decode_as_expected() {
    let (_, bundles) = build();
    let vectors = bundles["vectors"].as_array().unwrap();
    let mut names: Vec<&str> = vectors
        .iter()
        .map(|v| v["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    let before = names.len();
    names.dedup();
    assert_eq!(names.len(), before, "duplicate vector name");

    // Framing-level expectations the Rust side can already check on its own.
    for v in vectors {
        let name = v["name"].as_str().unwrap();
        let bytes = hex::decode(v["bundle_hex"].as_str().unwrap()).unwrap();
        let decoded = Envelope::decode(&bytes);
        match name {
            "config_truncated" | "config_bad_magic" => assert!(decoded.is_err(), "{name}"),
            "config_trailing_bytes" => assert_eq!(decoded.unwrap().1, [0x00], "{name}"),
            _ => assert!(decoded.unwrap().1.is_empty(), "{name}"),
        }
    }
}
