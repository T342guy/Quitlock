//! Builds the shared Wi-Fi link vectors (docs/src/protocol/vectors.md,
//! "Wi-Fi link") and checks them against `protocol/vectors/wifi.json`.
//!
//! The handshake uses fixed ephemeral keys, which only a test may do. X25519,
//! ChaCha20-Poly1305 and Ed25519 are all deterministic then, so the file is
//! reproducible byte for byte. After an intended change, regenerate with:
//!
//!     QUITLOCK_REGEN_VECTORS=1 cargo test -p quitlock-core --test wifi_vectors
//!
//! Every key here is derived from a public label, as in vectors.rs. They
//! protect nothing and must never be used for anything real.

use std::path::PathBuf;

use ed25519_dalek::SigningKey;
use quitlock_core::bundle::DEVICE_ID_LEN;
use quitlock_core::wifi::linkcert::{self, Phone};
use quitlock_core::wifi::noise::{self, Keypair};
use quitlock_core::wifi::{PORT, probe};
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};

const NOW_MS: u64 = 1_800_000_000_000;
const MINUTE_MS: u64 = 60_000;
const DAY_MS: u64 = 24 * 60 * MINUTE_MS;
/// The device ID of vectors.rs.
const DEVICE_ID: [u8; DEVICE_ID_LEN] = [
    0x51, 0x4c, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
];
const OTHER_DEVICE_ID: [u8; DEVICE_ID_LEN] = [0xee; DEVICE_ID_LEN];

fn seed(label: &str) -> [u8; 32] {
    Sha256::digest(format!("quitlock test vector key: {label}")).into()
}

/// The Ed25519 test keys of vectors.rs, by the names in keys.json.
fn signing_key(name: &str) -> SigningKey {
    SigningKey::from_bytes(&seed(name))
}

fn x25519(label: &str) -> Keypair {
    Keypair::from_private(seed(label))
}

fn probe_vectors() -> Json {
    let nonce: [u8; probe::NONCE_LEN] = seed("wifi probe nonce")[..probe::NONCE_LEN]
        .try_into()
        .unwrap();
    let probe_bytes = probe::probe(&DEVICE_ID, &nonce);
    let reply = probe::answer(&DEVICE_ID, &probe_bytes, PORT).unwrap();
    assert_eq!(probe::read_reply(&DEVICE_ID, &nonce, &reply), Some(PORT));
    let other_probe = probe::probe(&OTHER_DEVICE_ID, &nonce);
    assert!(probe::answer(&DEVICE_ID, &other_probe, PORT).is_none());
    json!({
        "description": "A probe for the phone with device_id and its reply naming port; a probe for other_device_id, which the phone must not answer.",
        "device_id": hex::encode(DEVICE_ID),
        "other_device_id": hex::encode(OTHER_DEVICE_ID),
        "nonce": hex::encode(nonce),
        "port": PORT,
        "probe_hex": hex::encode(probe_bytes),
        "reply_hex": hex::encode(reply),
        "other_probe_hex": hex::encode(other_probe),
    })
}

/// A full handshake with fixed keys, the certificate in message 3, then two
/// transport messages each way. The phone's side must reproduce message 2
/// and the phone's transport messages, and decrypt the rest.
fn handshake_vector() -> Json {
    let computer = x25519("wifi computer static");
    let computer_e = x25519("wifi computer ephemeral");
    let phone = x25519("wifi phone static");
    let phone_e = x25519("wifi phone ephemeral");
    let prologue = noise::prologue(&DEVICE_ID);
    let cert = linkcert::issue(&signing_key("owner"), &DEVICE_ID, &computer.public, NOW_MS);

    let params: snow::params::NoiseParams = noise::PATTERN.parse().unwrap();
    let mut initiator = snow::Builder::new(params.clone())
        .local_private_key(&computer.private)
        .unwrap()
        .fixed_ephemeral_key_for_testing_only(&computer_e.private)
        .prologue(&prologue)
        .unwrap()
        .build_initiator()
        .unwrap();
    let mut responder = snow::Builder::new(params)
        .local_private_key(&phone.private)
        .unwrap()
        .fixed_ephemeral_key_for_testing_only(&phone_e.private)
        .prologue(&prologue)
        .unwrap()
        .build_responder()
        .unwrap();

    let mut buf = vec![0u8; 65535];
    let mut scratch = vec![0u8; 65535];
    let mut messages = Vec::new();
    let n = initiator.write_message(&[], &mut buf).unwrap();
    messages.push(buf[..n].to_vec());
    responder.read_message(&buf[..n], &mut scratch).unwrap();
    let n = responder.write_message(&[], &mut buf).unwrap();
    messages.push(buf[..n].to_vec());
    initiator.read_message(&buf[..n], &mut scratch).unwrap();
    assert_eq!(initiator.get_remote_static().unwrap(), phone.public);
    let n = initiator.write_message(&cert, &mut buf).unwrap();
    messages.push(buf[..n].to_vec());
    let got = responder.read_message(&buf[..n], &mut scratch).unwrap();
    assert_eq!(&scratch[..got], cert.as_slice());
    assert_eq!(responder.get_remote_static().unwrap(), computer.public);
    let hash = hex::encode(initiator.get_handshake_hash());
    assert_eq!(hash, hex::encode(responder.get_handshake_hash()));

    let mut initiator = initiator.into_transport_mode().unwrap();
    let mut responder = responder.into_transport_mode().unwrap();
    let mut transport = Vec::new();
    for (from, text) in [
        ("computer", "a frame from the computer"),
        ("phone", "a frame from the phone"),
        ("computer", "the computer's second message"),
        ("phone", "the phone's second message"),
    ] {
        let (sender, receiver) = if from == "computer" {
            (&mut initiator, &mut responder)
        } else {
            (&mut responder, &mut initiator)
        };
        let n = sender.write_message(text.as_bytes(), &mut buf).unwrap();
        let got = receiver.read_message(&buf[..n], &mut scratch).unwrap();
        assert_eq!(&scratch[..got], text.as_bytes());
        transport.push(json!({
            "from": from,
            "plaintext_hex": hex::encode(text),
            "message_hex": hex::encode(&buf[..n]),
        }));
    }

    json!({
        "description": "Noise_XX_25519_ChaChaPoly_SHA256 with fixed keys. Messages are as they travel inside the 2-byte length prefix.",
        "device_id": hex::encode(DEVICE_ID),
        "prologue_hex": hex::encode(&prologue),
        "computer_static_private": hex::encode(computer.private),
        "computer_static_public": hex::encode(computer.public),
        "computer_ephemeral_private": hex::encode(computer_e.private),
        "phone_static_private": hex::encode(phone.private),
        "phone_static_public": hex::encode(phone.public),
        "phone_ephemeral_private": hex::encode(phone_e.private),
        "messages_hex": messages.iter().map(hex::encode).collect::<Vec<_>>(),
        "payload_3_hex": hex::encode(&cert),
        "handshake_hash": hash,
        "transport": transport,
    })
}

/// Link certificates, each with the phone's verdict. The phone knows the
/// owner and partner keys; `remote_static` is the key the handshake proved.
fn link_vectors() -> Json {
    let owner = signing_key("owner");
    let partner = signing_key("partner");
    let stranger = signing_key("stranger");
    let link = x25519("wifi computer static").public;
    let other_link = x25519("wifi another computer").public;
    let enrolled = [
        owner.verifying_key().to_bytes(),
        partner.verifying_key().to_bytes(),
    ];
    let forget_ms = NOW_MS - 30 * DAY_MS;
    let phone = Phone {
        device_id: DEVICE_ID,
        enrolled: &enrolled,
        now_ms: NOW_MS,
        forget_ms: Some(forget_ms),
    };

    let fresh = |key: &SigningKey| linkcert::issue(key, &DEVICE_ID, &link, NOW_MS - DAY_MS);
    let mut bad_signature = fresh(&owner);
    let last = bad_signature.len() - 1;
    bad_signature[last] ^= 0x01;
    let mut trailing = fresh(&owner);
    trailing.push(0);
    let mut unsorted = fresh(&owner);
    // "device_id" becomes "devicf_id": a key the certificate must not have.
    let at = unsorted.windows(9).position(|w| w == b"device_id").unwrap();
    unsorted[at + 5] = b'f';

    let cases: Vec<(&str, &str, Vec<u8>, [u8; 32])> = vec![
        (
            "owner",
            "Signed by the owner key, issued a day ago.",
            fresh(&owner),
            link,
        ),
        ("partner", "Signed by a partner key.", fresh(&partner), link),
        (
            "at_the_skew",
            "Issued exactly five minutes ahead of the phone's clock.",
            linkcert::sign(
                &owner,
                &DEVICE_ID,
                &link,
                NOW_MS + 5 * MINUTE_MS,
                NOW_MS + 300 * DAY_MS,
            ),
            link,
        ),
        (
            "max_lifetime",
            "Valid for exactly 400 days.",
            linkcert::sign(
                &owner,
                &DEVICE_ID,
                &link,
                NOW_MS - DAY_MS,
                NOW_MS + 399 * DAY_MS,
            ),
            link,
        ),
        (
            "issued_at_forget",
            "Issued exactly when computers were last forgotten.",
            linkcert::sign(
                &owner,
                &DEVICE_ID,
                &link,
                forget_ms,
                forget_ms + 365 * DAY_MS,
            ),
            link,
        ),
        (
            "malformed_trailing",
            "A byte after the signature.",
            trailing,
            link,
        ),
        (
            "malformed_key",
            "A payload key the certificate must not have.",
            unsorted,
            link,
        ),
        (
            "malformed_short",
            "Cut short.",
            fresh(&owner)[..40].to_vec(),
            link,
        ),
        (
            "wrong_device",
            "Made for another phone.",
            linkcert::issue(&owner, &OTHER_DEVICE_ID, &link, NOW_MS - DAY_MS),
            link,
        ),
        (
            "key_mismatch",
            "The handshake proved another computer's key.",
            fresh(&owner),
            other_link,
        ),
        (
            "unknown_key",
            "Signed by a key the phone does not know.",
            fresh(&stranger),
            link,
        ),
        (
            "bad_signature",
            "The signature's last byte changed.",
            bad_signature,
            link,
        ),
        (
            "not_yet",
            "Issued more than five minutes ahead of the phone's clock.",
            linkcert::sign(
                &owner,
                &DEVICE_ID,
                &link,
                NOW_MS + 5 * MINUTE_MS + 1,
                NOW_MS + 300 * DAY_MS,
            ),
            link,
        ),
        (
            "expired",
            "Expired at exactly the phone's time.",
            linkcert::sign(&owner, &DEVICE_ID, &link, NOW_MS - 365 * DAY_MS, NOW_MS),
            link,
        ),
        (
            "too_long",
            "Valid for 400 days and a millisecond.",
            linkcert::sign(
                &owner,
                &DEVICE_ID,
                &link,
                NOW_MS - DAY_MS,
                NOW_MS + 399 * DAY_MS + 1,
            ),
            link,
        ),
        (
            "forgotten",
            "Issued a millisecond before computers were last forgotten.",
            linkcert::sign(
                &owner,
                &DEVICE_ID,
                &link,
                forget_ms - 1,
                forget_ms + 365 * DAY_MS,
            ),
            link,
        ),
    ];
    let cases: Vec<Json> = cases
        .into_iter()
        .map(|(name, description, cert, remote)| {
            let expect = match linkcert::check(&cert, &remote, &phone) {
                Ok(_) => "ok",
                Err(problem) => problem.code(),
            };
            json!({
                "name": name,
                "description": description,
                "cert_hex": hex::encode(&cert),
                "remote_static": hex::encode(remote),
                "expect": expect,
            })
        })
        .collect();
    json!({
        "description": "Link certificates and the phone's verdict: ok, or the code of the first check that fails.",
        "device_id": hex::encode(DEVICE_ID),
        "now_ms": NOW_MS,
        "forget_ms": forget_ms,
        "owner_keys": [hex::encode(owner.verifying_key().to_bytes())],
        "partner_keys": [hex::encode(partner.verifying_key().to_bytes())],
        "cases": cases,
    })
}

fn build() -> Json {
    json!({
        "vector_format": 1,
        "about": "Shared QuitLock Wi-Fi link test vectors. Generated by desktop/core/tests/wifi_vectors.rs; do not edit by hand. See README.md in this directory.",
        "probe": probe_vectors(),
        "handshake": handshake_vector(),
        "link": link_vectors(),
    })
}

#[test]
fn wifi_vectors_on_disk_match_generator() {
    let expected = build();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../protocol/vectors/wifi.json");
    if std::env::var_os("QUITLOCK_REGEN_VECTORS").is_some() {
        std::fs::write(
            &path,
            serde_json::to_string_pretty(&expected).unwrap() + "\n",
        )
        .unwrap();
        return;
    }
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let on_disk: Json = serde_json::from_str(&text).unwrap();
    assert_eq!(
        on_disk, expected,
        "wifi.json is out of date; see the comment at the top of this test"
    );
}

#[test]
fn every_check_has_a_case_that_fails_it() {
    let link = build()["link"].clone();
    let mut codes: Vec<&str> = link["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["expect"].as_str().unwrap())
        .collect();
    codes.sort_unstable();
    codes.dedup();
    for code in [
        "ok",
        "malformed",
        "wrong_device",
        "key_mismatch",
        "unknown_key",
        "bad_signature",
        "not_yet",
        "expired",
        "too_long",
        "forgotten",
    ] {
        assert!(codes.contains(&code), "no case expects {code}");
    }
}
