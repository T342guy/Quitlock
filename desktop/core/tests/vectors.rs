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
use quitlock_core::bundle::{key_id, BundleType, Envelope, Payload, DEVICE_ID_LEN};
use quitlock_core::cjson::Value;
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
    config_with_tier(blocklist, "long")
}

fn config_with_tier(blocklist: &[&str], tier: &str) -> Value {
    Value::object([
        ("schema", Value::Int(1)),
        (
            "dns",
            Value::object([(
                "provider_host",
                Value::string("family-filter-dns.cleanbrowsing.org"),
            )]),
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
        "awaiting_re_enrolment": false,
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
            "partner_key".into(),
            Value::string(public_hex(&keys.partner)),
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
        "Solo mode. An update bundle followed directly by its APK bytes, as in a file. The APK checks (step 10) need the platform and are not covered by these vectors.",
        solo(),
        [signed(&update, &[&keys.owner]).encode().as_slice(), apk].concat(),
        "accept:delayed",
    ));
    vectors.push(vector(
        "update_partner_mode_owner_only",
        "Partner mode. An update signed by the owner alone, followed by its APK: it waits for the partner.",
        partnered(),
        [signed(&update, &[&keys.owner]).encode().as_slice(), apk].concat(),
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
        "Partner mode. Tries to enrol another partner while one is enrolled.",
        partnered(),
        signed(
            &payload(BundleType::KeyAdd, key_body(&keys.stranger, "partner")),
            &[&keys.owner, &keys.partner],
        )
        .encode(),
        "not_permitted",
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
    let allow = |role: &str| {
        payload(
            BundleType::PhoneSecretAllow,
            Value::object([("role", Value::string(role))]),
        )
    };
    vectors.push(vector(
        "phone_secret_allow_owner",
        "Solo mode. The owner's key lets a new owner phone PIN be set: immediate.",
        solo(),
        signed(&allow("owner"), &[&keys.owner]).encode(),
        "accept:immediate",
    ));
    vectors.push(vector(
        "phone_secret_allow_partner",
        "Partner mode. The partner's key lets a new partner phone PIN be set: immediate.",
        partnered(),
        signed(&allow("partner"), &[&keys.partner]).encode(),
        "accept:immediate",
    ));
    vectors.push(vector(
        "phone_secret_allow_partner_by_owner",
        "Partner mode. The owner's key cannot stand in for the partner: it waits for the partner's own approval.",
        partnered(),
        signed(&allow("partner"), &[&keys.owner]).encode(),
        "accept:waiting",
    ));
    vectors.push(vector(
        "phone_secret_allow_partner_solo",
        "Solo mode: there is no partner whose phone PIN could be replaced.",
        solo(),
        signed(&allow("partner"), &[&keys.owner]).encode(),
        "not_permitted",
    ));

    // --- waiting changes (protocol 5.1) ------------------------------------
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
            "config_truncated" | "config_bad_magic" => assert!(decoded.is_err(), "{name}"),
            "config_trailing_bytes" => assert_eq!(decoded.unwrap().1, [0x00], "{name}"),
            "update_valid" | "update_partner_mode_owner_only" => {
                assert_eq!(decoded.unwrap().1, b"not really an APK", "{name}")
            }
            _ => assert!(decoded.unwrap().1.is_empty(), "{name}"),
        }
    }
}
