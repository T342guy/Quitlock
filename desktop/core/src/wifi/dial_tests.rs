//! Connecting over Wi-Fi from end to end, to a phone on the loopback
//! ([`crate::fake_phone::on_wifi`]): the real handshake and certificates,
//! through the same `link::connect` as the programs use.

use std::net::SocketAddrV4;

use ed25519_dalek::SigningKey;

use super::*;
use crate::fake_phone::{self, WifiPhone, on_wifi};
use crate::files::now_ms;
use crate::keystore::KeyStore;
use crate::link::{self, Link, Reach, Transport, Via};
use crate::session::{FrameType, Hello};
use crate::wifi::linkcert;
use crate::wifi::noise::Keypair;

const ID: [u8; 16] = [0xab; 16];

/// A computer set up for a phone, and that phone.
struct Pair {
    _dir: tempfile::TempDir,
    links: Links,
    owner: SigningKey,
    phone_key: Keypair,
}

impl Pair {
    fn new() -> Pair {
        let dir = tempfile::tempdir().unwrap();
        let pair = Pair {
            links: Links::beside(&KeyStore::at(dir.path())),
            _dir: dir,
            owner: SigningKey::from_bytes(&[5; 32]),
            phone_key: Keypair::generate().unwrap(),
        };
        pair.set_up();
        pair
    }

    fn set_up(&self) {
        let hello = Hello {
            device_id: hex::encode(ID),
            wifi_key: Some(self.phone_key.public),
            ..fake_phone::parsed_hello()
        };
        self.links.set_up(&hello, &self.owner).unwrap();
    }

    fn phone(&self) -> WifiPhone {
        WifiPhone {
            key: self.phone_key.clone(),
            device_id: ID,
            enrolled: vec![self.owner.verifying_key().to_bytes()],
            now_ms: now_ms().unwrap(),
            forget_ms: None,
        }
    }

    fn reach(&self, address: Option<SocketAddrV4>) -> Reach {
        Reach {
            transport: Transport::Wifi,
            links: Some(self.links.clone()),
            address,
            no_search: true,
            ..Reach::default()
        }
    }
}

fn hello() -> (FrameType, String) {
    (FrameType::Hello, fake_phone::hello(&hex::encode(ID)))
}

fn connect(reach: &Reach) -> (Result<Link, String>, Vec<Waiting>) {
    let mut told = Vec::new();
    let link = link::connect(reach, &mut |w| told.push(w), &|| false);
    (link, told)
}

#[test]
fn a_computer_set_up_connects_and_remembers_where() {
    let pair = Pair::new();
    let status = (
        FrameType::Response,
        r#"{"mode":"solo","state":"unarmed"}"#.into(),
    );
    let (address, phone) = on_wifi(pair.phone(), vec![vec![hello(), status], vec![hello()]]);
    let mut link = connect(&pair.reach(Some(address))).0.unwrap();
    assert_eq!(link.via, Via::Wifi);
    assert_eq!(link.session.hello.device_id, hex::encode(ID));
    let status = link.session.request("status").unwrap();
    assert!(status.get("state").is_some());
    link.finish();

    // No address this time: it is where it was.
    connect(&pair.reach(None)).0.unwrap().finish();
    let sent = phone.join().unwrap();
    assert_eq!(sent[0].len(), 1, "one request, before the goodbye");
}

#[test]
fn an_app_goes_over_in_many_messages() {
    let pair = Pair::new();
    let ok = (
        FrameType::Result,
        r#"{"code":"ok","effect":"immediate"}"#.into(),
    );
    let (address, phone) = on_wifi(pair.phone(), vec![vec![hello(), ok]]);
    let mut link = connect(&pair.reach(Some(address))).0.unwrap();
    let apk: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
    let result = link.session.send_bundle(b"bundle", Some(&apk)).unwrap();
    assert!(result.accepted());
    link.finish();
    let sent = phone.join().unwrap().remove(0);
    let data = FrameType::ApkData as u8;
    let got: Vec<u8> = sent
        .iter()
        .filter(|(kind, _)| *kind == data)
        .flat_map(|(_, body)| body.iter().copied())
        .collect();
    assert!(got == apk, "{} bytes arrived", got.len());
}

#[test]
fn a_phone_that_forgot_this_computer_says_so_once() {
    let pair = Pair::new();
    let phone = WifiPhone {
        forget_ms: Some(now_ms().unwrap() + 1000),
        ..pair.phone()
    };
    let (address, handle) = on_wifi(phone, vec![vec![]]);
    let why = connect(&pair.reach(Some(address))).0.err().unwrap();
    assert!(why.contains("no longer accepts this computer"), "{why}");
    handle.join().unwrap();
    assert!(pair.links.find(&ID).unwrap().unwrap().refused);
    // It is left alone from then on, and the reason is still told.
    let why = connect(&pair.reach(None)).0.err().unwrap();
    assert!(why.contains("set up Wi-Fi again"), "{why}");
    // Set up again, it is tried again.
    pair.set_up();
    let (address, handle) = on_wifi(pair.phone(), vec![vec![hello()]]);
    connect(&pair.reach(Some(address))).0.unwrap().finish();
    handle.join().unwrap();
}

#[test]
fn an_expired_certificate_is_not_taken() {
    let pair = Pair::new();
    let phone = WifiPhone {
        now_ms: now_ms().unwrap() + linkcert::LIFETIME_MS + 1,
        ..pair.phone()
    };
    let (address, handle) = on_wifi(phone, vec![vec![]]);
    assert!(connect(&pair.reach(Some(address))).0.is_err());
    handle.join().unwrap();
}

/// Whoever answers for the phone's ID without its key learns nothing.
#[test]
fn another_key_ends_it_before_the_certificate_is_sent() {
    let pair = Pair::new();
    let phone = WifiPhone {
        key: Keypair::generate().unwrap(),
        ..pair.phone()
    };
    let (address, handle) = on_wifi(phone, vec![vec![hello()]]);
    let why = connect(&pair.reach(Some(address))).0.err().unwrap();
    assert!(why.contains("another key"), "{why}");
    assert!(handle.join().unwrap()[0].is_empty());
    assert!(!pair.links.find(&ID).unwrap().unwrap().refused);
}

#[test]
fn another_phone_at_the_address_is_not_ours() {
    let pair = Pair::new();
    let phone = WifiPhone {
        device_id: [1; 16],
        ..pair.phone()
    };
    let (address, handle) = on_wifi(phone, vec![vec![hello()]]);
    let why = connect(&pair.reach(Some(address))).0.err().unwrap();
    assert!(why.contains("no phone set up on this computer"), "{why}");
    handle.join().unwrap();
}

#[test]
fn a_locked_phone_is_waited_for() {
    let pair = Pair::new();
    let locked = (FrameType::Bye, r#"{"reason":"locked"}"#.to_string());
    let (address, handle) = on_wifi(pair.phone(), vec![vec![locked], vec![hello()]]);
    let (link, told) = connect(&pair.reach(Some(address)));
    link.unwrap().finish();
    assert_eq!(told, [Waiting::Unlock]);
    handle.join().unwrap();
}

#[test]
fn a_computer_never_set_up_is_told_how() {
    let dir = tempfile::tempdir().unwrap();
    let reach = Reach {
        transport: Transport::Wifi,
        links: Some(Links::beside(&KeyStore::at(dir.path()))),
        ..Reach::default()
    };
    let why = connect(&reach).0.err().unwrap();
    assert!(why.contains("quitlock wifi link"), "{why}");
}

/// Nothing secret, and nothing that tells phones or networks apart, goes
/// into a log a person may share.
#[test]
fn the_log_names_no_address_phone_or_key() {
    use std::io::Write;
    use std::sync::{Arc, Mutex};
    #[derive(Clone, Default)]
    struct Kept(Arc<Mutex<Vec<u8>>>);
    impl Write for Kept {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let kept = Kept::default();
    let to = kept.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || to.clone())
        .finish();
    let pair = Pair::new();
    let (address, phone) = on_wifi(pair.phone(), vec![vec![hello()]]);
    tracing::subscriber::with_default(subscriber, || {
        connect(&pair.reach(Some(address))).0.unwrap().finish();
    });
    phone.join().unwrap();
    let log = String::from_utf8(kept.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("connected"), "{log}");
    let linked = pair.links.find(&ID).unwrap().unwrap();
    for secret in [
        address.to_string(),
        hex::encode(ID),
        hex::encode(linked.link.private),
        hex::encode(linked.phone_key),
        hex::encode(&linked.cert),
    ] {
        assert!(!log.contains(&secret), "{log}");
    }
}
