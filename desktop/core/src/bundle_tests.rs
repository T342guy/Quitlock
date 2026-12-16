//! Tests for `bundle.rs`, kept apart so the module stays readable.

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
