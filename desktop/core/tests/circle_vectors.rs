//! Builds the shared vectors of the group messages (docs/src/protocol/
//! vectors.md, "Group server") and checks them against
//! `protocol/vectors/circle.json`. The server reads requests and writes
//! replies with this library; the phone does the opposite with
//! `android/circle`, whose tests read the same file.
//!
//! What a name, an address or a message must come out as is stated by hand.
//! After an intended change, regenerate with:
//!
//!     QUITLOCK_REGEN_VECTORS=1 cargo test -p quitlock-core --features circle --test circle_vectors
//!
//! Every key here is derived from a public label, as in vectors.rs. They
//! protect nothing and must never be used for anything real.

use std::path::PathBuf;

use ed25519_dalek::{Signer, SigningKey};
use quitlock_core::bundle::{self, Envelope};
use quitlock_core::circle::{
    self, Answer, Ask, Device, Item, ItemKind, Leader, Overview, Refusal, Reply, Request, Role,
    ServerAddress, SignedMessage, Step, Sync, names,
};
use quitlock_core::cjson::Value;
use quitlock_core::config::Config;
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};

const NOW_MS: u64 = 1_800_000_000_000;
const DEVICE_ID: [u8; 16] = [7; 16];
const SERVER: &str = "quitting.group.com";

fn key(name: &str) -> SigningKey {
    let seed: [u8; 32] = Sha256::digest(format!("quitlock test vector key: {name}")).into();
    SigningKey::from_bytes(&seed)
}

fn public(name: &str) -> [u8; 32] {
    key(name).verifying_key().to_bytes()
}

/// A leader's `key_add`, as one waits for a phone.
fn bundle() -> Vec<u8> {
    let leader = key("circle leader");
    let payload = circle::add_partner(DEVICE_ID, &public("circle leader"), NOW_MS).unwrap();
    let mut envelope = Envelope::new(payload);
    envelope.sign(&leader);
    envelope.encode()
}

fn device() -> Device {
    Device {
        maker: "samsung".into(),
        model: "SM-S938W".into(),
        system: "Android 17 (API 37)".into(),
        details: vec![("battery".into(), "80 %".into())],
    }
}

fn overview(config: Option<Value>, last_error: Option<&str>) -> Overview {
    Overview {
        app_version: "1.0.0".into(),
        build: "release".into(),
        device: device(),
        status: Value::object([("state", Value::string("armed"))]),
        config,
        last_error: last_error.map(String::from),
    }
}

fn texts(items: &[&str]) -> Value {
    Value::strings(items.iter().copied())
}

/// Each request: its name, its body as sent, and what the server must read.
fn requests() -> Vec<(&'static str, Value, Ask)> {
    let config = Config::default_config().to_value();
    let full = overview(Some(config), Some("the server could not be reached"));
    let first = overview(None, None);
    let waiting = bundle();
    let history = [r#"{"i":0}"#, "two \"quoted\" \\ words, and Zoë 明子"];
    vec![
        (
            "join",
            Value::object([
                ("alias", Value::string("Sam")),
                ("device", device().to_value()),
            ]),
            Ask::Join {
                alias: "Sam".into(),
                device: device(),
            },
        ),
        (
            "sync",
            Value::object([
                (
                    "answers",
                    Value::Array(vec![Value::object([
                        ("code", Value::string("delayed")),
                        ("item", Value::string("a1")),
                        ("step", Value::string("accepted")),
                    ])]),
                ),
                ("history", texts(&history)),
                ("now", Value::Int(NOW_MS + 5)),
                ("overview", full.to_value()),
                ("waiting", Value::string(hex::encode(&waiting))),
            ]),
            Ask::Sync(Box::new(Sync {
                overview: full,
                history: history.map(String::from).into(),
                waiting: Some(waiting),
                answers: vec![Answer {
                    item: "a1".into(),
                    step: Step::Accepted,
                    code: "delayed".into(),
                }],
                now: NOW_MS + 5,
            })),
        ),
        (
            "sync",
            Value::object([
                ("answers", Value::Array(vec![])),
                ("history", Value::Array(vec![])),
                ("now", Value::Int(5)),
                ("overview", first.to_value()),
            ]),
            Ask::Sync(Box::new(Sync {
                overview: first,
                history: vec![],
                waiting: None,
                answers: vec![],
                now: 5,
            })),
        ),
        (
            "send_log",
            Value::object([("lines", texts(&["one", "two"]))]),
            Ask::SendLog(vec!["one".into(), "two".into()]),
        ),
        ("sign_in_code", Value::object::<String>([]), Ask::SignInCode),
        ("leave", Value::object::<String>([]), Ask::Leave),
    ]
}

fn payload(op: &str, body: Value, version: u64) -> Vec<u8> {
    Value::object([
        ("body", body),
        ("device_id", Value::string(hex::encode(DEVICE_ID))),
        ("op", Value::string(op)),
        ("seq", Value::Int(NOW_MS)),
        ("server", Value::string(SERVER)),
        ("v", Value::Int(version)),
    ])
    .encode()
    .unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

fn request_vectors() -> Vec<Json> {
    let link = key("circle link");
    requests()
        .into_iter()
        .map(|(op, body, ask)| {
            let payload = payload(op, body, 1);
            let message = circle::sign(&link, &payload);
            let decoded = SignedMessage::decode(&message).unwrap();
            assert!(decoded.verifies());
            let read = Request::parse(decoded.payload).unwrap();
            assert_eq!(read.ask.op(), op);
            let expected = Request {
                server: SERVER.into(),
                device_id: DEVICE_ID,
                seq: NOW_MS,
                ask,
            };
            assert_eq!(read, expected);
            json!({ "op": op, "payload": text(&payload), "message_hex": hex::encode(message) })
        })
        .collect()
}

/// Messages that must count for nothing.
fn refused_vectors() -> Vec<Json> {
    let link = key("circle link");
    let empty = || Value::object::<String>([]);
    let leave = payload("leave", empty(), 1);
    let good = circle::sign(&link, &leave);

    let mut other_key = good.clone();
    other_key[4..36].copy_from_slice(&public("circle leader"));
    let mut other_payload = good.clone();
    *other_payload.last_mut().unwrap() = b' ';
    // Signed as a bundle is: that signature must be worth nothing here.
    let mut as_bundle = good.clone();
    let signature = link.sign(&bundle::signed_message(&leave)).to_bytes();
    as_bundle[36..100].copy_from_slice(&signature);

    let cases = [
        ("signed by another key", other_key),
        ("a changed payload", other_payload),
        ("a signature over a bundle", as_bundle),
        ("no payload", good[..100].to_vec()),
        ("another magic", [b"QLB1", &good[4..]].concat()),
        (
            "a later version",
            circle::sign(&link, &payload("leave", empty(), 2)),
        ),
        (
            "an unknown request",
            circle::sign(&link, &payload("arm", empty(), 1)),
        ),
        ("not canonical JSON", circle::sign(&link, b"{ }")),
    ];
    cases
        .into_iter()
        .map(|(name, message)| {
            let read = SignedMessage::decode(&message)
                .filter(SignedMessage::verifies)
                .and_then(|message| Request::parse(message.payload));
            assert_eq!(read, None, "{name}");
            json!({ "name": name, "message_hex": hex::encode(message) })
        })
        .collect()
}

fn reply_vectors() -> Vec<Json> {
    let leader = Leader {
        id: "p1".into(),
        nickname: "Dana".into(),
        title: "Youth pastor".into(),
        role: Role::Leader,
        public_key: Some(public("circle leader")),
    };
    let without_key = Leader {
        id: "p2".into(),
        nickname: "Zoë".into(),
        title: "Admin".into(),
        role: Role::Admin,
        public_key: None,
    };
    let item = |id: &str, kind, from: Option<&str>, bundle, note: &str| Item {
        id: id.into(),
        kind,
        from: from.map(String::from),
        bundle,
        note: note.into(),
    };
    let synced = Reply::Synced {
        group: "Tuesday group".into(),
        alias: "Sam".into(),
        leaders: vec![leader, without_key],
        items: vec![
            item("i1", ItemKind::AddLeader, Some("p1"), Some(bundle()), ""),
            item(
                "i2",
                ItemKind::Suggestion,
                None,
                Some(bundle()),
                "as we said",
            ),
            item("i3", ItemKind::LogRequest, Some("p2"), None, "please"),
        ],
        signatures: Some(bundle()),
        history_from: 12,
    };
    let nothing_new = Reply::Synced {
        group: "Tuesday group".into(),
        alias: "Sam".into(),
        leaders: vec![],
        items: vec![],
        signatures: None,
        history_from: 0,
    };
    let code = Reply::SignInCode {
        alias: "Sam".into(),
        code: "ABCD-1234".into(),
        expires: NOW_MS,
    };
    let asked = Reply::Asked {
        group: "Tuesday group".into(),
    };
    Refusal::ALL
        .into_iter()
        .map(Reply::Refused)
        .chain([asked, synced, nothing_new, code, Reply::Done])
        .map(|reply| json!(text(&reply.encode().unwrap())))
        .collect()
}

/// What a typed name becomes, stated by hand: None is refused.
fn name_vectors() -> Json {
    let long = "x".repeat(33);
    let longer = "x".repeat(41);
    let nicknames: Vec<(&str, Option<&str>)> = vec![
        ("Dana", Some("Dana")),
        ("  Dana \n Lee ", Some("Dana Lee")),
        ("\u{a0}Dana\u{2003}", Some("Dana")),
        ("Zoe\u{308}", Some("Zoë")),
        ("明子", Some("明子")),
        ("7", Some("7")),
        ("😀 Sam", Some("😀 Sam")),
        (&long[..32], Some(&long[..32])),
        (&long, None),
        ("", None),
        ("   ", None),
        ("...", None),
        ("😀", None),
        ("Dana\u{202e}nimda", None),
        ("Da\u{200b}na", None),
        ("Da\u{e000}na", None),
        ("Da\u{7}na", None),
        ("Da\u{2028}na", None),
    ];
    let titles = vec![("Youth pastor", Some("Youth pastor")), (&longer, None)];
    let keys = vec![
        ("Dana", "dana"),
        ("Dana Lee", "danalee"),
        ("\u{ff24}ana", "dana"),
        ("ÉLODIE", "élodie"),
        ("ΝΙΚΟΣ", "νικος"),
    ];
    let full = vec![
        (
            "Dana",
            "Youth pastor",
            Role::Leader,
            "Dana · Youth pastor (Leader)",
        ),
        ("Dana", "leader", Role::Leader, "Dana · Leader"),
        ("Dana", "Admin", Role::Leader, "Dana · Admin (Leader)"),
        ("Sam", "Member", Role::Member, "Sam · Member"),
    ];
    for (typed, expected) in &nicknames {
        assert_eq!(names::nickname(typed).as_deref(), *expected, "{typed:?}");
    }
    for (typed, expected) in &titles {
        assert_eq!(names::title(typed).as_deref(), *expected, "{typed:?}");
    }
    for (name, expected) in &keys {
        assert_eq!(names::key(name), *expected);
    }
    for (nickname, title, role, expected) in &full {
        assert_eq!(names::full(nickname, title, *role), *expected);
    }
    let pairs = |cases: Vec<(&str, Option<&str>)>| -> Vec<Json> {
        let pair = |(typed, becomes)| json!({ "typed": typed, "becomes": becomes });
        cases.into_iter().map(pair).collect()
    };
    json!({
        "nicknames": pairs(nicknames),
        "titles": pairs(titles),
        "keys": keys.iter().map(|(name, key)| json!({ "name": name, "key": key })).collect::<Vec<_>>(),
        "full": full
            .iter()
            .map(|(nickname, title, role, full)| {
                json!({ "nickname": nickname, "title": title, "role": role.as_str(), "full": full })
            })
            .collect::<Vec<_>>(),
    })
}

fn address_vectors() -> Vec<Json> {
    let plain = Some(("https://quitting.group.com", SERVER));
    let cases = [
        (SERVER, plain),
        (" https://Quitting.Group.com/ ", plain),
        ("HTTPS://quitting.group.com:443", plain),
        (
            "quitting.group.com:8443",
            Some(("https://quitting.group.com:8443", "quitting.group.com:8443")),
        ),
        (
            "http://localhost:8080",
            Some(("http://localhost:8080", "localhost:8080")),
        ),
        (
            "http://127.0.0.1:80",
            Some(("http://127.0.0.1", "127.0.0.1")),
        ),
        (
            "https://[2001:db8::1]:8443",
            Some(("https://[2001:db8::1]:8443", "[2001:db8::1]:8443")),
        ),
        ("", None),
        ("http://quitting.group.com", None),
        ("ftp://quitting.group.com", None),
        ("https://quitting.group.com/path", None),
        ("https://quitting.group.com?x=1", None),
        ("https://quitting.group.com#x", None),
        ("https://user@quitting.group.com", None),
        ("two words.com", None),
        ("quitting_group.com", None),
    ];
    cases
        .into_iter()
        .map(|(typed, expected)| {
            let read = ServerAddress::parse(typed);
            let read = read.as_ref().map(|it| (it.url.as_str(), it.name.as_str()));
            assert_eq!(read, expected, "{typed:?}");
            match expected {
                Some((url, name)) => json!({ "typed": typed, "url": url, "name": name }),
                None => json!({ "typed": typed, "url": null, "name": null }),
            }
        })
        .collect()
}

fn bundle_vectors() -> Json {
    let current = Config::default_config();
    let mut proposed = current.clone();
    proposed.app_blocklist.insert("com.example.bad".into());
    let (current, proposed) = (current.to_value(), proposed.to_value());
    let leader = public("circle leader");
    let add = circle::add_partner(DEVICE_ID, &leader, NOW_MS).unwrap();
    let change = circle::change_config(DEVICE_ID, &current, &proposed, NOW_MS).unwrap();
    // What the server makes is what the phone reads.
    for payload in [&add, &change] {
        let read = bundle::parse_payload(payload).unwrap();
        assert_eq!((read.device_id, read.seq), (DEVICE_ID, NOW_MS));
        assert_eq!(read.expires, NOW_MS + circle::LIFETIME_MS);
    }
    json!({
        "device_id": hex::encode(DEVICE_ID),
        "now_ms": NOW_MS,
        "leader_key": hex::encode(leader),
        "add_partner": text(&add),
        "current": text(&current.encode().unwrap()),
        "proposed": text(&proposed.encode().unwrap()),
        "change_config": text(&change),
    })
}

fn build() -> Json {
    json!({
        "vector_format": 1,
        "link_seed_label": "quitlock test vector key: circle link",
        "link_key": hex::encode(public("circle link")),
        "join_code": quitlock_core::inspect::fingerprint(&public("circle link")),
        "requests": request_vectors(),
        "refused": refused_vectors(),
        "replies": reply_vectors(),
        "names": name_vectors(),
        "addresses": address_vectors(),
        "bundles": bundle_vectors(),
    })
}

#[test]
fn circle_vectors_on_disk_match_generator() {
    let expected = build();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../protocol/vectors/circle.json");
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
        "circle.json is out of date; see the comment at the top of this test"
    );
}
