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
use quitlock_core::bundle::{BundleType, DEVICE_ID_LEN, Envelope, Payload, Role, key_id};
use quitlock_core::cjson::Value;
use quitlock_core::phone_secret::Hashed;
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};

const NOW_MS: u64 = 1_800_000_000_000;
const MINUTE_MS: u64 = 60_000;
const DAY_MS: u64 = 24 * 60 * MINUTE_MS;
const DEVICE_ID: [u8; DEVICE_ID_LEN] = [
    0x51, 0x4c, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
];
/// The password behind the `phone_secret` vectors. The phone's tests
/// (SessionAndProcessorTest) check it against the hash in `phone_secret_owner`.
const PHONE_SECRET_PASSWORD: &str = "correct horse 42";
const OTHER_DEVICE_ID: [u8; DEVICE_ID_LEN] = [0xee; DEVICE_ID_LEN];

fn test_key(name: &str) -> SigningKey {
    let seed: [u8; 32] = Sha256::digest(format!("quitlock test vector key: {name}")).into();
    SigningKey::from_bytes(&seed)
}

fn public_hex(key: &SigningKey) -> String {
    hex::encode(key.verifying_key().to_bytes())
}

fn config(blocklist: &[&str]) -> Value {
    config_with_tier(blocklist, "long")
}

fn config_with_tier(blocklist: &[&str], tier: &str) -> Value {
    Value::object([
        ("schema", Value::Int(1)),
        // The desktop programs' default (config_tests.rs checks they agree).
        (
            "dns",
            Value::object([
                ("provider_host", Value::string("family.cloudflare-dns.com")),
                (
                    "fallback_host",
                    Value::string("adult-filter-dns.cleanbrowsing.org"),
                ),
            ]),
        ),
        ("delay", Value::object([("tier", Value::string(tier))])),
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
                // On in the default config (docs/src/design/config.md).
                ("safe_sites", Value::Bool(true)),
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
    partner2: SigningKey,
    stranger: SigningKey,
}

/// Device state before the bundle arrives.
fn device(keys: &Keys, state: &str, partner: bool) -> Json {
    json!({
        "state": state,
        "device_id": hex::encode(DEVICE_ID),
        "owner_keys": [public_hex(&keys.owner)],
        "partner_keys": if partner { json!([public_hex(&keys.partner)]) } else { json!([]) },
        "last_seq": NOW_MS - DAY_MS,
        "pending_action": false,
        "config": to_json(&config(&[])),
        "awaiting_re_enrolment": false,
    })
}

fn fresh_device() -> Json {
    json!({
        "state": "unarmed",
        "device_id": Json::Null,
        "owner_keys": [],
        "partner_keys": [],
        "last_seq": 0,
        "pending_action": false,
        "config": Json::Null,
        "awaiting_re_enrolment": false,
    })
}

fn vector(name: &str, description: &str, device: Json, bundle: Vec<u8>, expect: &str) -> Json {
    let expect = match expect {
        "accept" => json!({ "result": "accept" }),
        "accept:immediate" => json!({ "result": "accept", "effect": "immediate" }),
        "accept:delayed" => json!({ "result": "accept", "effect": "delayed" }),
        "accept:waiting" => json!({ "result": "accept", "effect": "waiting" }),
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
        partner2: test_key("partner2"),
        stranger: test_key("stranger"),
    };

    let key_list: Vec<Json> = [
        ("owner", &keys.owner),
        ("owner2", &keys.owner2),
        ("partner", &keys.partner),
        ("partner2", &keys.partner2),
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
        "accept:immediate",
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
        "accept:immediate",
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

    // A re-pair started on the phone: it keeps its keys until one new
    // enrolment replaces them, and while armed that enrolment must not loosen.
    let re_pairing = || {
        let mut device = solo();
        device["awaiting_re_enrolment"] = json!(true);
        device
    };
    let re_enrol = |config: Value| {
        payload(
            BundleType::Enrol,
            Value::object([
                ("device_id", Value::string(hex::encode(DEVICE_ID))),
                ("owner_keys", Value::strings([public_hex(&keys.owner2)])),
                ("config", config),
            ]),
        )
    };
    vectors.push(vector(
        "enrol_after_re_pair_valid",
        "Armed phone waiting for a re-pair. Enrolment of a new owner key with the config in force.",
        re_pairing(),
        signed(&re_enrol(config(&[])), &[&keys.owner2]).encode(),
        "accept:immediate",
    ));
    vectors.push(vector(
        "enrol_after_re_pair_tightening",
        "Armed phone waiting for a re-pair. Enrolment whose config only adds a blocklist entry.",
        re_pairing(),
        signed(&re_enrol(config(&["com.example.one"])), &[&keys.owner2]).encode(),
        "accept:immediate",
    ));
    vectors.push(vector(
        "enrol_after_re_pair_loosening",
        "Armed phone waiting for a re-pair. Enrolment whose config shortens the delay, which would skip it.",
        re_pairing(),
        signed(&re_enrol(config_with_tier(&[], "short")), &[&keys.owner2]).encode(),
        "not_permitted",
    ));
    let mut other_device = re_enrol(config(&[]));
    other_device.device_id = OTHER_DEVICE_ID;
    other_device.body = Value::object([
        ("device_id", Value::string(hex::encode(OTHER_DEVICE_ID))),
        ("owner_keys", Value::strings([public_hex(&keys.owner2)])),
        ("config", config(&[])),
    ]);
    vectors.push(vector(
        "enrol_after_re_pair_wrong_device",
        "Armed phone waiting for a re-pair. Enrolment made for another device ID.",
        re_pairing(),
        signed(&other_device, &[&keys.owner2]).encode(),
        "wrong_device",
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
        "accept:immediate",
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
        "Well-formed bundle carrying no signatures: a draft. It waits on the phone for the owner's approval there.",
        solo(),
        Envelope::new(tighten.encode().unwrap()).encode(),
        "accept:waiting",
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
        "accept:delayed",
    ));
    vectors.push(vector(
        "exit_partner_mode_owner_only",
        "Partner mode. Signed exit carrying only the owner signature: it waits on the phone for the partner.",
        partnered(),
        signed(&exit, &[&keys.owner]).encode(),
        "accept:waiting",
    ));
    vectors.push(vector(
        "exit_solo_mode",
        "Solo mode. Signed exit with the owner signature; it waits out the delay.",
        solo(),
        signed(&exit, &[&keys.owner]).encode(),
        "accept:delayed",
    ));

    // Signature malleability: S replaced by S + L, where L is the group
    // order. Lenient verifiers accept this; both of ours must not.
    const L: [u8; 32] = [
        0xed, 0xd3, 0xf5, 0x5c, 0x1a, 0x63, 0x12, 0x58, 0xd6, 0x9c, 0xf7, 0xa2, 0xde, 0xf9, 0xde,
        0x14, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x10,
    ];
    let mut malleated = good.clone();
    let mut carry = 0u16;
    for (byte, l) in malleated.signatures[0].signature[32..].iter_mut().zip(L) {
        let sum = *byte as u16 + l as u16 + carry;
        *byte = sum as u8;
        carry = sum >> 8;
    }
    assert_eq!(carry, 0);
    vectors.push(vector(
        "config_signature_s_not_reduced",
        "Valid signature with the group order added to S. Mathematically it still satisfies the equation; strict verification rejects it.",
        solo(),
        malleated.encode(),
        "bad_signature",
    ));

    // --- config validity (step 8) ------------------------------------------
    let mut bad_tier = config(&[]);
    if let Value::Object(map) = &mut bad_tier {
        map.insert(
            "delay".into(),
            Value::object([("tier", Value::string("never"))]),
        );
    }
    vectors.push(vector(
        "config_invalid",
        "Validly signed config whose delay tier is not a known tier.",
        solo(),
        signed(
            &payload(
                BundleType::Config,
                Value::object([("config", bad_tier.clone())]),
            ),
            &[&keys.owner],
        )
        .encode(),
        "invalid_config",
    ));
    vectors.push(vector(
        "config_invalid_partner_mode_owner_only",
        "Partner mode, invalid config, owner signature only. A bundle that would wait must pass every other check first, so the invalid config is reported.",
        partnered(),
        signed(
            &payload(BundleType::Config, Value::object([("config", bad_tier.clone())])),
            &[&keys.owner],
        )
        .encode(),
        "invalid_config",
    ));
    let mut bad_enrol_body = enrol_body(&[&keys.owner]);
    if let Value::Object(map) = &mut bad_enrol_body {
        map.insert("config".into(), bad_tier);
    }
    vectors.push(vector(
        "enrol_invalid_config",
        "Enrolment whose config is invalid. Nothing is enrolled.",
        fresh_device(),
        signed(&payload(BundleType::Enrol, bad_enrol_body), &[&keys.owner]).encode(),
        "invalid_config",
    ));
    let mut future_config = config(&["com.example.one"]);
    if let Value::Object(map) = &mut future_config {
        map.insert("future_setting".into(), Value::Bool(true));
    }
    vectors.push(vector(
        "config_unknown_key_is_loosening",
        "Adds a blocklist entry (tightening) but also carries a setting this version does not know. Valid, but treated as loosening: delayed.",
        solo(),
        signed(
            &payload(BundleType::Config, Value::object([("config", future_config)])),
            &[&keys.owner],
        )
        .encode(),
        "accept:delayed",
    ));

    // --- more signer and ordering cases ----------------------------------
    // Step 4 comes before step 5: a bundle that is both for another device
    // and expired is reported as wrong_device.
    vectors.push(vector(
        "config_wrong_device_and_expired",
        "For another device and also expired. The device check comes first.",
        solo(),
        signed(
            &Payload {
                device_id: OTHER_DEVICE_ID,
                expires: NOW_MS - 1,
                seq: NOW_MS - MINUTE_MS,
                ..tighten.clone()
            },
            &[&keys.owner],
        )
        .encode(),
        "wrong_device",
    ));
    vectors.push(vector(
        "config_one_good_one_unknown_signature",
        "Owner signature is valid, but a second signature is from a key that is not enrolled. Every signature must pass.",
        solo(),
        signed(&tighten, &[&keys.owner, &keys.stranger]).encode(),
        "unknown_key",
    ));

    // A DNS host change is loosening under any classifier.
    let mut other_dns = config(&[]);
    if let Value::Object(map) = &mut other_dns {
        map.insert(
            "dns".into(),
            Value::object([("provider_host", Value::string("dns.example.org"))]),
        );
    }
    let loosen = payload(
        BundleType::Config,
        Value::object([("config", other_dns.clone())]),
    );
    vectors.push(vector(
        "config_loosening_solo_valid",
        "Solo mode. Changes the DNS host, which is loosening: accepted, but delayed.",
        solo(),
        signed(&loosen, &[&keys.owner]).encode(),
        "accept:delayed",
    ));
    let mut pending = solo();
    pending["pending_action"] = json!(true);
    vectors.push(vector(
        "config_loosening_while_pending",
        "A loosening change arrives while another loosening action is counting down.",
        pending,
        signed(&loosen, &[&keys.owner]).encode(),
        "pending_action_exists",
    ));
    vectors.push(vector(
        "config_loosening_partner_mode_owner_only",
        "Partner mode. A loosening change signed by the owner alone: it waits on the phone for the partner.",
        partnered(),
        signed(&loosen, &[&keys.owner]).encode(),
        "accept:waiting",
    ));
    vectors.push(vector(
        "config_loosening_partner_mode_valid",
        "Partner mode. A loosening change with both signatures: accepted, delayed.",
        partnered(),
        signed(&loosen, &[&keys.partner, &keys.owner]).encode(),
        "accept:delayed",
    ));
    // `replaces` names the config in force; the bundle holds only while it is.
    let replacing = |replaces: Value| {
        payload(
            BundleType::Config,
            Value::object([("config", other_dns.clone()), ("replaces", replaces)]),
        )
    };
    vectors.push(vector(
        "config_replaces_current_partner_mode_valid",
        "Partner mode. A loosening change that names the config in force as the one it replaces, with both signatures: accepted, delayed.",
        partnered(),
        signed(&replacing(config(&[])), &[&keys.owner, &keys.partner]).encode(),
        "accept:delayed",
    ));
    vectors.push(vector(
        "config_replaces_other_config",
        "Partner mode, both signatures, but the config it says it replaces is not the one in force (it was approved against an older config).",
        partnered(),
        signed(
            &replacing(config(&["com.example.gone"])),
            &[&keys.owner, &keys.partner],
        )
        .encode(),
        "config_changed",
    ));
    vectors.push(vector(
        "config_replaces_other_config_owner_only",
        "Partner mode, owner alone, and a stale `replaces`: it cannot wait, because the config it replaces is not the one in force.",
        partnered(),
        signed(&replacing(config(&["com.example.gone"])), &[&keys.owner]).encode(),
        "config_changed",
    ));
    vectors.push(vector(
        "config_replaces_not_an_object",
        "A config body whose `replaces` is a string.",
        solo(),
        signed(&replacing(Value::string("anything")), &[&keys.owner]).encode(),
        "malformed",
    ));

    let mut unarmed = solo();
    unarmed["state"] = json!("unarmed");
    vectors.push(vector(
        "config_loosening_unarmed",
        "Enrolled but not armed. Nothing is enforced yet, so even a loosening change applies at once.",
        unarmed,
        signed(&loosen, &[&keys.owner]).encode(),
        "accept:immediate",
    ));

    let mut odd_type = tighten.to_value();
    if let Value::Object(map) = &mut odd_type {
        map.insert("type".into(), Value::string("factory_reset"));
    }
    let mut odd = Envelope::new(odd_type.encode().unwrap());
    odd.sign(&keys.owner);
    vectors.push(vector(
        "unsupported_type",
        "Validly signed payload with a type this version does not know.",
        solo(),
        odd.encode(),
        "unsupported_type",
    ));

    // --- enrol with a partner ----------------------------------------------
    let mut partner_enrol_body = enrol_body(&[&keys.owner]);
    if let Value::Object(map) = &mut partner_enrol_body {
        map.insert(
            "partner_keys".into(),
            Value::strings([public_hex(&keys.partner)]),
        );
    }
    vectors.push(vector(
        "enrol_with_partner_valid",
        "Enrolment that also enrols a partner key, signed by the owner.",
        fresh_device(),
        signed(
            &payload(BundleType::Enrol, partner_enrol_body.clone()),
            &[&keys.owner],
        )
        .encode(),
        "accept:immediate",
    ));
    vectors.push(vector(
        "enrol_signed_by_partner_only",
        "Enrolment signed only by the partner key it lists. An owner signature is required.",
        fresh_device(),
        signed(
            &payload(BundleType::Enrol, partner_enrol_body),
            &[&keys.partner],
        )
        .encode(),
        "insufficient_signatures",
    ));

    // --- update ----------------------------------------------------------
    let apk = b"not really an APK";
    let update = payload(
        BundleType::Update,
        Value::object([
            (
                "apk_sha256",
                Value::string(hex::encode(Sha256::digest(apk))),
            ),
            ("apk_size", Value::Int(apk.len() as u64)),
        ]),
    );
    vectors.push(vector(
        "update_valid",
        "Solo mode, armed. An update bundle followed directly by its APK bytes, as in a file: it applies at once. The APK checks (step 10) need the platform and are not covered by these vectors.",
        solo(),
        [signed(&update, &[&keys.owner]).encode().as_slice(), apk].concat(),
        "accept:immediate",
    ));
    vectors.push(vector(
        "update_partner_mode_owner_only",
        "Partner mode, armed. An update signed by the owner alone, followed by its APK: it applies at once, since an update needs no partner.",
        partnered(),
        [signed(&update, &[&keys.owner]).encode().as_slice(), apk].concat(),
        "accept:immediate",
    ));
    let mut counting = solo();
    counting["pending_action"] = json!(true);
    vectors.push(vector(
        "update_while_pending",
        "An update arrives while an exit is counting down: it applies at once, and the countdown goes on.",
        counting,
        [signed(&update, &[&keys.owner]).encode().as_slice(), apk].concat(),
        "accept:immediate",
    ));
    vectors.push(vector(
        "update_partner_only",
        "Partner mode. An update signed by the partner alone: it waits for the owner, who must still approve it.",
        partnered(),
        [signed(&update, &[&keys.partner]).encode().as_slice(), apk].concat(),
        "accept:waiting",
    ));

    // --- key_add and key_remove ------------------------------------------
    let key_body = |key: &SigningKey, role: &str| {
        Value::object([
            ("public_key", Value::string(public_hex(key))),
            ("role", Value::string(role)),
        ])
    };
    let mut two_owners = solo();
    two_owners["owner_keys"] = json!([public_hex(&keys.owner), public_hex(&keys.owner2)]);

    vectors.push(vector(
        "key_add_owner_valid",
        "Solo mode. Adds a second owner key: accepted, delayed.",
        solo(),
        signed(
            &payload(BundleType::KeyAdd, key_body(&keys.owner2, "owner")),
            &[&keys.owner],
        )
        .encode(),
        "accept:delayed",
    ));
    vectors.push(vector(
        "key_add_partner_valid",
        "Solo mode. Enrols a partner, signed by the owner and by the new partner key itself: accepted, immediate.",
        solo(),
        signed(
            &payload(BundleType::KeyAdd, key_body(&keys.partner, "partner")),
            &[&keys.owner, &keys.partner],
        )
        .encode(),
        "accept:immediate",
    ));
    vectors.push(vector(
        "key_add_partner_without_proof",
        "Solo mode. Enrols a partner key that has not signed the bundle itself.",
        solo(),
        signed(
            &payload(BundleType::KeyAdd, key_body(&keys.partner, "partner")),
            &[&keys.owner],
        )
        .encode(),
        "insufficient_signatures",
    ));
    let mut ready = solo();
    ready["partner_ready"] = json!(true);
    vectors.push(vector(
        "key_add_partner_in_person",
        "Solo mode, ready for a partner key. A partner key signed only by itself: it waits for the owner to confirm on the phone.",
        ready,
        signed(
            &payload(BundleType::KeyAdd, key_body(&keys.partner, "partner")),
            &[&keys.partner],
        )
        .encode(),
        "accept:waiting",
    ));
    let mut phone_partner = solo();
    phone_partner["partner_phone_secret"] = json!(true);
    vectors.push(vector(
        "key_add_partner_with_phone_partner",
        "Partner mode with a phone PIN partner and no partner key. The partner adds a key signed only by itself: it waits for the partner's approval on the phone.",
        phone_partner.clone(),
        signed(
            &payload(BundleType::KeyAdd, key_body(&keys.partner, "partner")),
            &[&keys.partner],
        )
        .encode(),
        "accept:waiting",
    ));
    vectors.push(vector(
        "config_loosening_phone_partner_owner_only",
        "Partner mode through a partner phone PIN alone. A loosening change signed by the owner waits for the partner.",
        phone_partner.clone(),
        signed(&loosen, &[&keys.owner]).encode(),
        "accept:waiting",
    ));
    vectors.push(vector(
        "key_add_already_enrolled",
        "Tries to add the owner key that is already enrolled, this time as partner.",
        solo(),
        signed(
            &payload(BundleType::KeyAdd, key_body(&keys.owner, "partner")),
            &[&keys.owner],
        )
        .encode(),
        "not_permitted",
    ));
    vectors.push(vector(
        "key_add_second_partner",
        "Partner mode. Another partner, approved by the owner and the partner, but not signed by the key it adds.",
        partnered(),
        signed(
            &payload(BundleType::KeyAdd, key_body(&keys.stranger, "partner")),
            &[&keys.owner, &keys.partner],
        )
        .encode(),
        "insufficient_signatures",
    ));
    vectors.push(vector(
        "key_add_owner_partner_mode_owner_only",
        "Partner mode. Adding an owner key needs the partner too: it waits for them.",
        partnered(),
        signed(
            &payload(BundleType::KeyAdd, key_body(&keys.owner2, "owner")),
            &[&keys.owner],
        )
        .encode(),
        "accept:waiting",
    ));
    vectors.push(vector(
        "key_remove_partner_role",
        "Partner mode, both signatures, but key_remove no longer removes the partner (partner_remove does).",
        partnered(),
        signed(
            &payload(BundleType::KeyRemove, key_body(&keys.partner, "partner")),
            &[&keys.owner, &keys.partner],
        )
        .encode(),
        "not_permitted",
    ));
    let partner_remove = payload(BundleType::PartnerRemove, Value::object::<String>([]));
    vectors.push(vector(
        "partner_remove_valid",
        "Partner mode. Removes the partner with both signatures: accepted, delayed.",
        partnered(),
        signed(&partner_remove, &[&keys.owner, &keys.partner]).encode(),
        "accept:delayed",
    ));
    vectors.push(vector(
        "partner_remove_owner_only",
        "Partner mode. The owner alone asks to remove the partner: it waits for the partner.",
        partnered(),
        signed(&partner_remove, &[&keys.owner]).encode(),
        "accept:waiting",
    ));
    vectors.push(vector(
        "partner_remove_phone_partner_valid",
        "Partner mode through a phone PIN alone. The owner signs and the partner has approved on the phone (a waiting change completed with the same bytes): accepted, delayed.",
        {
            let mut device = phone_partner.clone();
            device["waiting"] = json!({
                "bundle_hex": hex::encode(signed(&partner_remove, &[&keys.owner]).encode()),
                "phone_approvals": ["partner"],
            });
            device
        },
        signed(&partner_remove, &[&keys.owner]).encode(),
        "accept:delayed",
    ));
    vectors.push(vector(
        "partner_remove_solo",
        "Solo mode: there is no partner to remove.",
        solo(),
        signed(&partner_remove, &[&keys.owner]).encode(),
        "not_permitted",
    ));
    // A phone secret from a known password, so the phone's tests can check
    // that its Argon2id gives the same hash (PHONE_SECRET_PASSWORD).
    let hashed = Hashed::with_salt(PHONE_SECRET_PASSWORD, &[0x5a; 16]).unwrap();
    let phone_secret = |role: Role| payload(BundleType::PhoneSecret, hashed.body(role));
    vectors.push(vector(
        "phone_secret_owner",
        "Solo mode. The owner's key sets the owner's phone password, from the key's own: immediate. The password is PHONE_SECRET_PASSWORD in desktop/core/tests/vectors.rs.",
        solo(),
        signed(&phone_secret(Role::Owner), &[&keys.owner]).encode(),
        "accept:immediate",
    ));
    vectors.push(vector(
        "phone_secret_partner",
        "Partner mode. The partner's key sets the partner's phone password: immediate.",
        partnered(),
        signed(&phone_secret(Role::Partner), &[&keys.partner]).encode(),
        "accept:immediate",
    ));
    vectors.push(vector(
        "phone_secret_partner_by_owner",
        "Partner mode. The owner's key cannot set the partner's, and it never waits for an approval on the phone: only the partner's key can.",
        partnered(),
        signed(&phone_secret(Role::Partner), &[&keys.owner]).encode(),
        "insufficient_signatures",
    ));
    vectors.push(vector(
        "phone_secret_partner_solo",
        "Solo mode: there is no partner to set one for.",
        solo(),
        signed(&phone_secret(Role::Partner), &[&keys.owner]).encode(),
        "not_permitted",
    ));
    vectors.push(vector(
        "phone_secret_unsigned",
        "Solo mode. Unsigned, as a draft: refused, never left to be approved on the phone, or the phone password could replace itself.",
        solo(),
        Envelope::new(phone_secret(Role::Owner).encode().unwrap()).encode(),
        "insufficient_signatures",
    ));
    let weak = {
        let mut body = hashed.body(Role::Owner);
        if let Value::Object(map) = &mut body {
            map.insert("memory_kib".into(), Value::Int(1024));
        }
        payload(BundleType::PhoneSecret, body)
    };
    vectors.push(vector(
        "phone_secret_weak_parameters",
        "Solo mode. A hash made with less memory than key files use would make the phone the weaker copy: malformed.",
        solo(),
        signed(&weak, &[&keys.owner]).encode(),
        "malformed",
    ));

    // --- waiting changes (docs/src/protocol/verification.md, "Waiting changes")
    let owner_signed_loosen = signed(&loosen, &[&keys.owner]).encode();
    let waiting_for_partner = || {
        let mut device = partnered();
        device["waiting"] = json!({
            "bundle_hex": hex::encode(&owner_signed_loosen),
            "phone_approvals": [],
        });
        device
    };
    vectors.push(vector(
        "waiting_completed_by_partner_signature",
        "A loosening change waits for the partner. The same payload arrives signed by the partner alone: the stored owner signature and the new one together complete it.",
        waiting_for_partner(),
        signed(&loosen, &[&keys.partner]).encode(),
        "accept:delayed",
    ));
    vectors.push(vector(
        "waiting_completed_after_a_newer_bundle",
        "As above, but a newer bundle was accepted while it waited, so its sequence number is now old. A waiting change is not checked for that again.",
        {
            let mut device = waiting_for_partner();
            device["last_seq"] = json!(NOW_MS - 1);
            device
        },
        signed(&loosen, &[&keys.partner]).encode(),
        "accept:delayed",
    ));
    vectors.push(vector(
        "waiting_completed_with_phone_approval",
        "The waiting change has the partner's approval from the phone; the same bundle sent again completes it.",
        {
            let mut device = waiting_for_partner();
            device["waiting"]["phone_approvals"] = json!(["partner"]);
            device
        },
        owner_signed_loosen.clone(),
        "accept:delayed",
    ));
    vectors.push(vector(
        "waiting_another_change_arrives",
        "A change is already waiting; a different one that would also wait is refused.",
        waiting_for_partner(),
        signed(&exit, &[&keys.owner]).encode(),
        "approval_pending",
    ));
    vectors.push(vector(
        "waiting_tightening_still_applies",
        "A change is waiting; a tightening change needs no one else and applies as usual.",
        waiting_for_partner(),
        signed(&tighten, &[&keys.owner]).encode(),
        "accept:immediate",
    ));
    vectors.push(vector(
        "waiting_while_a_countdown_runs",
        "A countdown is running. A loosening change that still lacks the partner may wait; only a complete one is refused for the countdown.",
        {
            let mut device = partnered();
            device["pending_action"] = json!(true);
            device
        },
        signed(&loosen, &[&keys.owner]).encode(),
        "accept:waiting",
    ));
    vectors.push(vector(
        "draft_enrol",
        "An enrolment with no signature: never accepted, not even to wait.",
        fresh_device(),
        Envelope::new(enrol.encode().unwrap()).encode(),
        "missing_signature",
    ));
    vectors.push(vector(
        "key_remove_owner_valid",
        "Solo mode with two owner keys. One owner removes the other: accepted, delayed.",
        two_owners.clone(),
        signed(
            &payload(BundleType::KeyRemove, key_body(&keys.owner2, "owner")),
            &[&keys.owner],
        )
        .encode(),
        "accept:delayed",
    ));
    vectors.push(vector(
        "key_remove_last_owner",
        "Tries to remove the only owner key.",
        solo(),
        signed(
            &payload(BundleType::KeyRemove, key_body(&keys.owner, "owner")),
            &[&keys.owner],
        )
        .encode(),
        "not_permitted",
    ));
    vectors.push(vector(
        "key_remove_wrong_role",
        "Names an enrolled owner key but calls it the partner.",
        two_owners,
        signed(
            &payload(BundleType::KeyRemove, key_body(&keys.owner2, "partner")),
            &[&keys.owner],
        )
        .encode(),
        "not_permitted",
    ));

    // --- several partners and their rule ----------------------------------
    let rule = |delayed: u64, at_once: u64, tighten: u64| {
        Value::object([
            ("at_once", Value::Int(at_once)),
            ("delayed", Value::Int(delayed)),
            ("tighten", Value::Int(tighten)),
        ])
    };
    // Two partners. Loosening: the owner and 1, then the delay; with both, at
    // once. Both may tighten without the owner.
    let group = |r: Value| {
        let mut d = partnered();
        d["partner_keys"] = json!([public_hex(&keys.partner), public_hex(&keys.partner2)]);
        d["rule"] = to_json(&r);
        d
    };
    let two = || group(rule(1, 2, 2));

    vectors.push(vector(
        "key_add_second_partner_valid",
        "Partner mode, default rule. Another partner, signed by the key it adds, the owner and the partner: a loosening action, so delayed.",
        partnered(),
        signed(
            &payload(BundleType::KeyAdd, key_body(&keys.partner2, "partner")),
            &[&keys.partner2, &keys.owner, &keys.partner],
        )
        .encode(),
        "accept:delayed",
    ));
    vectors.push(vector(
        "key_add_second_partner_owner_only",
        "Partner mode. Another partner, signed by the key it adds and the owner: waits for the partner.",
        partnered(),
        signed(
            &payload(BundleType::KeyAdd, key_body(&keys.partner2, "partner")),
            &[&keys.partner2, &keys.owner],
        )
        .encode(),
        "accept:waiting",
    ));
    let mut keyed_phone_partner = partnered();
    keyed_phone_partner["partner_phone_secret"] = json!(true);
    vectors.push(vector(
        "key_add_second_partner_beside_phone_secret",
        "The partner has a key and a phone PIN. A phone PIN belongs to one partner, so a second partner key is refused.",
        keyed_phone_partner,
        signed(
            &payload(BundleType::KeyAdd, key_body(&keys.partner2, "partner")),
            &[&keys.partner2, &keys.owner, &keys.partner],
        )
        .encode(),
        "not_permitted",
    ));

    let enrol_group = |partners: Value, r: Option<Value>| {
        let mut body = enrol_body(&[&keys.owner]);
        if let Value::Object(map) = &mut body {
            map.insert("partner_keys".into(), partners);
            if let Some(r) = r {
                map.insert("rule".into(), r);
            }
        }
        signed(&payload(BundleType::Enrol, body), &[&keys.owner]).encode()
    };
    let both = || Value::strings([public_hex(&keys.partner), public_hex(&keys.partner2)]);
    vectors.push(vector(
        "enrol_two_partners_and_rule_valid",
        "Enrolment with two partner keys and a rule: either partner then the delay, both at once, both may tighten.",
        fresh_device(),
        enrol_group(both(), Some(rule(1, 2, 2))),
        "accept:immediate",
    ));
    let mut no_partners = enrol_body(&[&keys.owner]);
    if let Value::Object(map) = &mut no_partners {
        map.insert("rule".into(), rule(1, 0, 0));
    }
    vectors.push(vector(
        "enrol_rule_without_partners",
        "Enrolment with a rule and no partner keys.",
        fresh_device(),
        signed(&payload(BundleType::Enrol, no_partners), &[&keys.owner]).encode(),
        "malformed",
    ));
    vectors.push(vector(
        "enrol_rule_does_not_fit",
        "Enrolment with two partners and a rule that needs three.",
        fresh_device(),
        enrol_group(both(), Some(rule(3, 0, 0))),
        "malformed",
    ));
    vectors.push(vector(
        "enrol_duplicate_partner_key",
        "Enrolment that lists the same partner key twice.",
        fresh_device(),
        enrol_group(
            Value::strings([public_hex(&keys.partner), public_hex(&keys.partner)]),
            None,
        ),
        "malformed",
    ));

    vectors.push(vector(
        "group_loosening_one_partner",
        "Two partners, rule 1/2/2. A loosening change signed by the owner and one partner: delayed.",
        two(),
        signed(&loosen, &[&keys.owner, &keys.partner2]).encode(),
        "accept:delayed",
    ));
    vectors.push(vector(
        "group_loosening_at_once",
        "Two partners, rule 1/2/2. A loosening change signed by the owner and both partners: at once.",
        two(),
        signed(&loosen, &[&keys.owner, &keys.partner, &keys.partner2]).encode(),
        "accept:immediate",
    ));
    vectors.push(vector(
        "group_loosening_partners_only",
        "Two partners, rule 1/2/2. A loosening change signed by both partners but not the owner: waits for the owner.",
        two(),
        signed(&loosen, &[&keys.partner, &keys.partner2]).encode(),
        "accept:waiting",
    ));
    vectors.push(vector(
        "group_loosening_never_at_once",
        "Two partners, rule 1/0/0. Signed by the owner and both partners: still delayed, at once is off.",
        group(rule(1, 0, 0)),
        signed(&loosen, &[&keys.owner, &keys.partner, &keys.partner2]).encode(),
        "accept:delayed",
    ));
    vectors.push(vector(
        "group_loosening_needs_two",
        "Two partners, rule 2/0/0. Signed by the owner and one partner: waits for the other.",
        group(rule(2, 0, 0)),
        signed(&loosen, &[&keys.owner, &keys.partner]).encode(),
        "accept:waiting",
    ));
    vectors.push(vector(
        "group_tightening_by_partners",
        "Two partners, rule 1/2/2. A tightening change signed by both partners alone: the rule lets them, at once.",
        two(),
        signed(&tighten, &[&keys.partner, &keys.partner2]).encode(),
        "accept:immediate",
    ));
    vectors.push(vector(
        "group_tightening_by_one_partner",
        "Two partners, rule 1/2/2. A tightening change signed by one partner: too few to tighten alone, so it waits for the owner.",
        two(),
        signed(&tighten, &[&keys.partner]).encode(),
        "accept:waiting",
    ));
    vectors.push(vector(
        "group_tightening_partners_not_allowed",
        "Two partners, rule 1/2/0. A tightening change signed by both partners: they may not tighten without the owner, so it waits.",
        group(rule(1, 2, 0)),
        signed(&tighten, &[&keys.partner, &keys.partner2]).encode(),
        "accept:waiting",
    ));
    vectors.push(vector(
        "group_exit_at_once",
        "Two partners, rule 1/2/2. Exit signed by the owner and both partners: at once.",
        two(),
        signed(&exit, &[&keys.owner, &keys.partner, &keys.partner2]).encode(),
        "accept:immediate",
    ));

    let rule_change = |r: Value| payload(BundleType::Rule, Value::object([("rule", r)]));
    vectors.push(vector(
        "rule_stricter_owner_only",
        "Two partners, rule 1/2/2. A stricter rule (2/2/2), signed by the owner alone: tightening, at once.",
        two(),
        signed(&rule_change(rule(2, 2, 2)), &[&keys.owner]).encode(),
        "accept:immediate",
    ));
    vectors.push(vector(
        "rule_weaker_all_approve",
        "Two partners, rule 1/2/2. A weaker rule (1/1/2), signed by the owner and both partners: loosening, and a weaker rule never applies at once.",
        two(),
        signed(
            &rule_change(rule(1, 1, 2)),
            &[&keys.owner, &keys.partner, &keys.partner2],
        )
        .encode(),
        "accept:delayed",
    ));
    vectors.push(vector(
        "rule_weaker_owner_only",
        "Two partners, rule 1/2/2. Partners may no longer tighten alone (1/2/0), signed by the owner: weaker, so it waits for a partner.",
        two(),
        signed(&rule_change(rule(1, 2, 0)), &[&keys.owner]).encode(),
        "accept:waiting",
    ));
    vectors.push(vector(
        "rule_does_not_fit",
        "Two partners. A rule that needs three.",
        two(),
        signed(&rule_change(rule(3, 3, 0)), &[&keys.owner]).encode(),
        "not_permitted",
    ));
    vectors.push(vector(
        "rule_solo",
        "Solo mode has no partners, so no rule.",
        solo(),
        signed(&rule_change(rule(1, 0, 0)), &[&keys.owner]).encode(),
        "not_permitted",
    ));
    vectors.push(vector(
        "rule_malformed",
        "A rule that needs no partners to loosen.",
        two(),
        signed(&rule_change(rule(0, 0, 0)), &[&keys.owner]).encode(),
        "malformed",
    ));

    let remove_named = |key: &SigningKey| {
        payload(
            BundleType::PartnerRemove,
            Value::object([("public_key", Value::string(public_hex(key)))]),
        )
    };
    vectors.push(vector(
        "partner_remove_group_named",
        "Two partners. Removes one by key, signed by the owner and the other: delayed.",
        two(),
        signed(&remove_named(&keys.partner2), &[&keys.owner, &keys.partner]).encode(),
        "accept:delayed",
    ));
    vectors.push(vector(
        "partner_remove_group_unnamed",
        "Two partners. A removal that does not say which: refused.",
        two(),
        signed(
            &payload(BundleType::PartnerRemove, Value::object::<String>([])),
            &[&keys.owner, &keys.partner],
        )
        .encode(),
        "not_permitted",
    ));
    vectors.push(vector(
        "partner_remove_named_not_a_partner",
        "Two partners. Removes a key that is not a partner key.",
        two(),
        signed(&remove_named(&keys.stranger), &[&keys.owner, &keys.partner]).encode(),
        "not_permitted",
    ));
    vectors.push(vector(
        "phone_secret_partner_group",
        "Two partner keys. A partner phone password belongs to one partner, so it cannot be set.",
        two(),
        signed(
            &payload(
                BundleType::PhoneSecret,
                Hashed::with_salt(PHONE_SECRET_PASSWORD, &[0x5a; 16])
                    .unwrap()
                    .body(Role::Partner),
            ),
            &[&keys.partner],
        )
        .encode(),
        "not_permitted",
    ));

    // The most signatures an envelope may carry: 6 owners and 10 partners.
    let owners16: Vec<SigningKey> = (0..6).map(|i| test_key(&format!("owner-{i}"))).collect();
    let partners16: Vec<SigningKey> = (0..10).map(|i| test_key(&format!("partner-{i}"))).collect();
    let mut sixteen_device = solo();
    sixteen_device["owner_keys"] = json!(owners16.iter().map(public_hex).collect::<Vec<_>>());
    sixteen_device["partner_keys"] = json!(partners16.iter().map(public_hex).collect::<Vec<_>>());
    sixteen_device["rule"] = to_json(&rule(1, 10, 0));
    let all16: Vec<&SigningKey> = owners16.iter().chain(partners16.iter()).collect();
    vectors.push(vector(
        "group_sixteen_signatures",
        "Six owner keys and ten partners, rule 1/10/0. A loosening change signed by all sixteen: the most an envelope carries, and at once.",
        sixteen_device.clone(),
        signed(&loosen, &all16).encode(),
        "accept:immediate",
    ));
    // Envelope::encode refuses more than 16, so frame the seventeenth by hand.
    let sixteen = signed(&loosen, &all16);
    let mut too_many = sixteen.encode();
    too_many[8 + sixteen.payload.len()] = 17;
    let extra = signed(&loosen, &[&keys.owner]);
    too_many.extend_from_slice(&extra.signatures[0].key_id);
    too_many.extend_from_slice(&extra.signatures[0].signature);
    vectors.push(vector(
        "group_seventeen_signatures",
        "Seventeen signatures: more than an envelope may carry.",
        sixteen_device,
        too_many,
        "malformed",
    ));

    let bundles_json = json!({
        "vector_format": 1,
        "about": "Shared QuitLock bundle test vectors. Generated by desktop/core/tests/vectors.rs; do not edit by hand. See README.md in this directory.",
        "vectors": vectors,
    });
    (keys_json, bundles_json)
}

fn vectors_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../protocol/vectors")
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
            "config_truncated" | "config_bad_magic" | "group_seventeen_signatures" => {
                assert!(decoded.is_err(), "{name}")
            }
            "config_trailing_bytes" => assert_eq!(decoded.unwrap().1, [0x00], "{name}"),
            "update_valid"
            | "update_partner_mode_owner_only"
            | "update_while_pending"
            | "update_partner_only" => {
                assert_eq!(decoded.unwrap().1, b"not really an APK", "{name}")
            }
            _ => assert!(decoded.unwrap().1.is_empty(), "{name}"),
        }
    }
}
