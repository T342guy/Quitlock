//! Tests for `inspect.rs`, kept apart so the module stays readable.

use super::*;
use crate::bundle::{BundleType, Payload};
use ed25519_dalek::SigningKey;

const NOW: u64 = 1_800_000_000_000;

fn bundle_of(body_type: BundleType, body: Value, key: &SigningKey) -> Vec<u8> {
    let payload = Payload {
        bundle_type: body_type,
        device_id: [0xab; 16],
        seq: NOW - 60_000,
        expires: NOW + 86_400_000,
        body,
    };
    let mut envelope = Envelope::new(payload.encode().unwrap());
    envelope.sign(key);
    envelope.encode()
}

fn exit_bundle(key: &SigningKey) -> Vec<u8> {
    bundle_of(BundleType::Exit, Value::object::<String>([]), key)
}

fn config_bundle(proposed: &Config, replaces: Option<&Config>) -> Vec<u8> {
    let mut body = vec![("config", proposed.to_value())];
    if let Some(current) = replaces {
        body.push(("replaces", current.to_value()));
    }
    bundle_of(
        BundleType::Config,
        Value::object(body),
        &SigningKey::from_bytes(&[7; 32]),
    )
}

#[test]
fn formats_times() {
    assert_eq!(format_time(0), "1970-01-01 00:00 UTC");
    assert_eq!(format_time(951_782_400_000), "2000-02-29 00:00 UTC");
    assert_eq!(format_time(NOW), "2027-01-15 08:00 UTC");
    assert_eq!(format_time(1_830_297_599_000), "2027-12-31 23:59 UTC");
}

#[test]
fn wraps_at_word_boundaries() {
    let mut out = String::new();
    wrap(&mut out, "  ", &"word ".repeat(40));
    assert!(
        out.lines()
            .all(|l| l.len() <= 78 && l.starts_with("  word"))
    );
    assert_eq!(out.split_whitespace().count(), 40);
}

#[test]
fn describes_action_and_signature_state() {
    let key = SigningKey::from_bytes(&[7; 32]);
    let bytes = exit_bundle(&key);

    let summary = summarise(&bytes, &[], NOW).unwrap();
    assert!(summary.needs_partner && !summary.expired);
    let unknown = summary.text;
    assert!(unknown.contains("Remove QuitLock from the phone"));
    assert!(unknown.contains("abababab"));
    assert!(unknown.contains("in 24 h"));
    assert!(unknown.contains("cannot check"));

    let known = [KnownKey {
        label: "owner".into(),
        public_key: key.verifying_key().to_bytes(),
    }];
    assert!(
        describe(&bytes, &known, NOW)
            .unwrap()
            .contains("valid (owner)")
    );

    // Flip a bit in the signature: reported as invalid, never as valid.
    let mut bad = bytes.clone();
    let last = bad.len() - 1;
    bad[last] ^= 1;
    let text = describe(&bad, &known, NOW).unwrap();
    assert!(text.contains("INVALID (owner)") && !text.contains(" valid ("));

    let late = summarise(&bytes, &known, NOW + 2 * 86_400_000).unwrap();
    assert!(late.expired && late.text.contains("EXPIRED"));
}

#[test]
fn a_config_that_names_what_it_replaces_shows_the_changes() {
    let current = Config::default_config();
    let mut looser = current.clone();
    looser.dns_host = "dns.example.org".into();
    looser.app_blocklist.insert("com.example.game".into());
    let summary = summarise(&config_bundle(&looser, Some(&current)), &[], NOW).unwrap();
    assert!(summary.needs_partner);
    assert!(summary.text.contains("2 changes"), "{}", summary.text);
    assert!(summary.text.contains("dns.example.org"));
    assert!(summary.text.contains("com.example.game"));
    assert!(summary.text.contains("long (24 hours)"));
    assert!(summary.text.contains("still has the config it replaces"));

    let mut tighter = current.clone();
    tighter.app_blocklist.insert("com.example.game".into());
    let summary = summarise(&config_bundle(&tighter, Some(&current)), &[], NOW).unwrap();
    assert!(!summary.needs_partner);
    assert!(summary.text.contains("1 change:") && summary.text.contains("applies at once"));

    let same = summarise(&config_bundle(&current, Some(&current)), &[], NOW).unwrap();
    assert!(same.text.contains("No changes"));
}

#[test]
fn a_config_without_replaces_is_shown_in_full_and_treated_as_loosening() {
    let mut config = Config::default_config();
    config.app_blocklist.insert("com.example.game".into());
    let summary = summarise(&config_bundle(&config, None), &[], NOW).unwrap();
    assert!(summary.needs_partner);
    assert!(
        summary
            .text
            .contains("does not say which config it replaces")
    );
    assert!(summary.text.contains("com.example.game"));
}

#[test]
fn partner_and_key_bundles() {
    let owner = SigningKey::from_bytes(&[7; 32]);
    let partner = SigningKey::from_bytes(&[8; 32]).verifying_key().to_bytes();
    let body = |role: &str| {
        Value::object([
            ("public_key", Value::string(hex::encode(partner))),
            ("role", Value::string(role)),
        ])
    };
    let known = [KnownKey {
        label: "your key 'pat'".into(),
        public_key: partner,
    }];
    let add = summarise(
        &bundle_of(BundleType::KeyAdd, body("partner"), &owner),
        &known,
        NOW,
    )
    .unwrap();
    assert!(add.needs_partner);
    assert!(add.text.contains("Enrol a partner") && add.text.contains("(your key 'pat')"));
    assert!(add.text.contains(&fingerprint(&partner)));
    let remove = summarise(
        &bundle_of(
            BundleType::PartnerRemove,
            Value::object::<String>([]),
            &owner,
        ),
        &known,
        NOW,
    )
    .unwrap();
    assert!(remove.needs_partner && remove.text.contains("Remove the partner"));
    let old_remove = summarise(
        &bundle_of(BundleType::KeyRemove, body("partner"), &owner),
        &known,
        NOW,
    )
    .unwrap();
    assert!(old_remove.text.contains("partner remove"));
    let secret = summarise(
        &bundle_of(
            BundleType::PhoneSecret,
            crate::phone_secret::Hashed::with_salt("1234567890", &[1; 16])
                .unwrap()
                .body(Role::Partner),
            &owner,
        ),
        &[],
        NOW,
    )
    .unwrap();
    assert!(!secret.needs_partner && secret.text.contains("partner's phone PIN too"));
    let add_owner = summarise(
        &bundle_of(BundleType::KeyAdd, body("owner"), &owner),
        &[],
        NOW,
    )
    .unwrap();
    assert!(add_owner.needs_partner && add_owner.text.contains("Add another owner key"));
}

#[test]
fn an_update_checks_the_attached_apk() {
    let apk = b"not really an apk".to_vec();
    let hash: [u8; 32] = sha2::Sha256::digest(&apk).into();
    let body = Value::object([
        ("apk_sha256", Value::string(hex::encode(hash))),
        ("apk_size", Value::Int(apk.len() as u64)),
    ]);
    let bundle = bundle_of(BundleType::Update, body, &SigningKey::from_bytes(&[7; 32]));

    let bare = summarise(&bundle, &[], NOW).unwrap();
    assert_eq!(bare.apk_matches, None);
    assert!(bare.text.contains("not attached"));

    let good = summarise(&[bundle.as_slice(), &apk].concat(), &[], NOW).unwrap();
    assert_eq!(good.apk_matches, Some(true));
    // Matches the hash, but is no APK: the signer cannot be read.
    assert!(good.text.contains("signer cannot be read"));

    let other = summarise(
        &[bundle.as_slice(), b"something else entirely"].concat(),
        &[],
        NOW,
    )
    .unwrap();
    assert_eq!(other.apk_matches, Some(false));
    assert!(other.text.contains("not the one that was signed"));
}

#[test]
fn fingerprints_are_four_groups_of_the_key_id() {
    let key = SigningKey::from_bytes(&[7; 32]).verifying_key().to_bytes();
    let print = fingerprint(&key);
    assert_eq!(print.len(), 19);
    assert_eq!(
        print.replace(' ', ""),
        hex::encode_upper(&bundle::key_id(&key)[..8])
    );
}

#[test]
fn refuses_what_the_phone_would_not_parse() {
    assert!(describe(b"junk", &[], NOW).is_err());
    let mut envelope = Envelope::new(b"{ \"v\":1}".to_vec());
    envelope.sign(&SigningKey::from_bytes(&[7; 32]));
    assert!(describe(&envelope.encode(), &[], NOW).is_err());
}

#[test]
fn describes_every_shared_vector_that_parses() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../protocol/vectors/bundles.json"
    );
    let vectors: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for v in vectors["vectors"].as_array().unwrap() {
        let name = v["name"].as_str().unwrap();
        let bytes = hex::decode(v["bundle_hex"].as_str().unwrap()).unwrap();
        let result = describe(&bytes, &[], NOW);
        // Whatever the phone calls malformed or unsupported, inspect must refuse too.
        let unparseable = matches!(
            (name, v["expect"]["code"].as_str()),
            (
                "config_truncated"
                    | "config_bad_magic"
                    | "config_non_canonical_payload"
                    | "config_replaces_not_an_object"
                    | "enrol_rule_without_partners"
                    | "enrol_rule_does_not_fit"
                    | "enrol_duplicate_partner_key"
                    | "rule_malformed"
                    | "phone_secret_weak_parameters"
                    | "group_seventeen_signatures",
                _
            ) | (_, Some("unsupported_version" | "unsupported_type"))
        );
        assert_eq!(result.is_err(), unparseable, "{name}: {result:?}");
    }
}
