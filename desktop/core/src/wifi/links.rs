//! The phones this computer may reach over Wi-Fi (docs/src/protocol/wifi.md):
//! for each, the key it is known by, this computer's own link key and
//! certificate, and where it was last. Kept as `wifi.json` in the key folder,
//! readable only by its owner. The link key lets a computer connect, as any
//! computer can with a cable; it cannot sign a change.

use std::net::SocketAddrV4;
use std::path::PathBuf;
use std::sync::Mutex;

use ed25519_dalek::SigningKey;

use super::linkcert;
use super::noise::Keypair;
use crate::Error;
use crate::bundle::{DEVICE_ID_LEN, key_id};
use crate::cjson::Value;
use crate::files::{now_ms, replace_private_file};
use crate::keystore::KeyStore;
use crate::phone::device_id_of;
use crate::session::Hello;

const FILE: &str = "wifi.json";

/// A phone this computer is set up to reach over Wi-Fi.
#[derive(Clone)]
pub struct Linked {
    pub device_id: [u8; DEVICE_ID_LEN],
    /// The phone's static key, as its hello gave it over a cable.
    pub phone_key: [u8; 32],
    /// This computer's link key for this phone alone, so two phones cannot
    /// tell that the same computer uses both.
    pub link: Keypair,
    pub cert: Vec<u8>,
    /// Where it was last reached.
    pub last: Option<SocketAddrV4>,
    /// The phone refused the certificate: Forget computers on Wi-Fi was
    /// used, or the key that signed it was removed.
    pub refused: bool,
}

/// The file of [`Linked`] phones.
#[derive(Debug, Clone)]
pub struct Links {
    path: PathBuf,
}

/// Whether the connected phone and this computer can meet over Wi-Fi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setup {
    /// The phone's app is older than the Wi-Fi link.
    Unsupported,
    /// Connecting over Wi-Fi is off in the phone's settings.
    Off,
    /// It is on, and this computer is not set up for it.
    NotLinked,
    /// It is on, and was set up here before, but the phone no longer takes it.
    Stale,
    Ready,
}

impl Links {
    /// Beside the keys in `store`.
    pub fn beside(store: &KeyStore) -> Links {
        Links {
            path: store.dir().join(FILE),
        }
    }

    /// Every phone set up here, the one reached last first.
    pub fn all(&self) -> Result<Vec<Linked>, Error> {
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("{}: {e}", self.path.display()).into()),
        };
        parse(&bytes).ok_or_else(|| {
            format!(
                "{} could not be read, so Wi-Fi is not used. Delete it, connect with a cable and set Wi-Fi up again.",
                self.path.display()
            )
            .into()
        })
    }

    pub fn find(&self, device_id: &[u8; DEVICE_ID_LEN]) -> Result<Option<Linked>, Error> {
        Ok(self.all()?.into_iter().find(|l| &l.device_id == device_id))
    }

    /// Set this computer up for the connected phone, with a certificate
    /// signed by `key`, which the caller has checked is enrolled on it.
    /// Nothing is sent to the phone: it checks the certificate when they meet.
    pub fn set_up(&self, hello: &Hello, key: &SigningKey) -> Result<(), Error> {
        let phone_key = hello.wifi_key.ok_or(
            "the QuitLock app on this phone is older than Wi-Fi connections. Update it first.",
        )?;
        let device_id = device_id_of(hello)?;
        let link = Keypair::generate()?;
        let cert = linkcert::issue(key, &device_id, &link.public, now_ms()?);
        self.change(true, |phones| {
            // Set up again, it is still most likely where it was.
            let last = phones.iter().find(|l| l.device_id == device_id);
            let last = last.and_then(|l| l.last);
            phones.retain(|l| l.device_id != device_id);
            phones.insert(
                0,
                Linked {
                    device_id,
                    phone_key,
                    link,
                    cert,
                    last,
                    refused: false,
                },
            );
        })?;
        tracing::info!("this computer is set up for the phone over Wi-Fi");
        Ok(())
    }

    /// Forget a phone. False when it was not known.
    pub fn forget(&self, device_id: &[u8; DEVICE_ID_LEN]) -> Result<bool, Error> {
        let known = self.find(device_id)?.is_some();
        self.change(false, |phones| phones.retain(|l| &l.device_id != device_id))?;
        Ok(known)
    }

    /// Over a cable the phone in hand says what its key is, so take that for
    /// one set up here: its key changes when its app loses its storage.
    pub(crate) fn learn(&self, hello: &Hello) -> Result<(), Error> {
        let (Some(phone_key), Ok(device_id)) = (hello.wifi_key, device_id_of(hello)) else {
            return Ok(());
        };
        self.change(false, |phones| {
            for l in phones.iter_mut().filter(|l| l.device_id == device_id) {
                l.phone_key = phone_key;
            }
        })
    }

    /// The phone answered at `address`: try there first next time.
    pub(crate) fn reached(
        &self,
        device_id: &[u8; DEVICE_ID_LEN],
        address: SocketAddrV4,
    ) -> Result<(), Error> {
        self.change(false, |phones| {
            if let Some(i) = phones.iter().position(|l| &l.device_id == device_id) {
                let mut phone = phones.remove(i);
                phone.last = Some(address);
                phone.refused = false;
                phones.insert(0, phone);
            }
        })
    }

    pub(crate) fn mark_refused(&self, device_id: &[u8; DEVICE_ID_LEN]) -> Result<(), Error> {
        self.change(false, |phones| {
            for l in phones.iter_mut().filter(|l| &l.device_id == device_id) {
                l.refused = true;
            }
        })
    }

    /// Make the certificates `key` signed again when they are about to run
    /// out. Called whenever a key is unlocked, so it asks for nothing.
    pub(crate) fn renew(&self, key: &SigningKey, now_ms: u64) -> Result<(), Error> {
        let signer = key_id(&key.verifying_key().to_bytes());
        self.change(false, |phones| {
            for l in phones.iter_mut().filter(|l| !l.refused) {
                let ours = linkcert::decode(&l.cert).is_some_and(|(c, _, _)| c.key_id == signer);
                if ours && linkcert::needs_renewal(&l.cert, now_ms) {
                    l.cert = linkcert::issue(key, &l.device_id, &l.link.public, now_ms);
                    tracing::info!("renewed this computer's Wi-Fi certificate");
                }
            }
        })
    }

    /// Whether the connected phone, with `wifi` in its settings and the keys
    /// `enrolled` (owners and partners), would take this computer over Wi-Fi.
    pub fn setup(&self, hello: &Hello, wifi: bool, enrolled: &[[u8; 32]], now_ms: u64) -> Setup {
        let (Some(phone_key), Ok(device_id)) = (hello.wifi_key, device_id_of(hello)) else {
            return Setup::Unsupported;
        };
        if !wifi {
            return Setup::Off;
        }
        let linked = match self.find(&device_id) {
            Ok(Some(linked)) => linked,
            Ok(None) | Err(_) => return Setup::NotLinked,
        };
        let phone = linkcert::Phone {
            device_id,
            enrolled,
            now_ms,
            forget_ms: None,
        };
        let good = !linked.refused
            && linked.phone_key == phone_key
            && linkcert::check(&linked.cert, &linked.link.public, &phone).is_ok();
        if good { Setup::Ready } else { Setup::Stale }
    }

    /// Read, change and save the list. With `replace`, a file that cannot be
    /// read is started again. Saves nothing when nothing changed.
    fn change(&self, replace: bool, edit: impl FnOnce(&mut Vec<Linked>)) -> Result<(), Error> {
        // Two threads of one program; two programs at once could still lose
        // one's change, which costs setting Wi-Fi up again at worst.
        static LOCK: Mutex<()> = Mutex::new(());
        let _one_at_a_time = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut phones = match self.all() {
            Err(_) if replace => Vec::new(),
            other => other?,
        };
        let before = encode(&phones)?;
        edit(&mut phones);
        let after = encode(&phones)?;
        if before == after && !replace {
            return Ok(());
        }
        replace_private_file(&self.path, &after)
    }
}

fn encode(phones: &[Linked]) -> Result<Vec<u8>, Error> {
    let phones = phones.iter().map(|l| {
        let mut fields = vec![
            ("cert", Value::string(hex::encode(&l.cert))),
            ("device_id", Value::string(hex::encode(l.device_id))),
            ("link_key", Value::string(hex::encode(l.link.private))),
            ("phone_key", Value::string(hex::encode(l.phone_key))),
            ("refused", Value::Bool(l.refused)),
        ];
        if let Some(last) = l.last {
            fields.push(("last", Value::string(last.to_string())));
        }
        Value::object(fields)
    });
    let file = Value::object([
        ("phones", Value::Array(phones.collect())),
        ("v", Value::Int(1)),
    ]);
    Ok(file.encode().map_err(|e| e.to_string())?)
}

fn parse(bytes: &[u8]) -> Option<Vec<Linked>> {
    let file = Value::parse(bytes).ok()?;
    if file.get("v") != Some(&Value::Int(1)) {
        return None;
    }
    let Some(Value::Array(phones)) = file.get("phones") else {
        return None;
    };
    phones.iter().map(parse_one).collect()
}

fn parse_one(value: &Value) -> Option<Linked> {
    let text = |name: &str| match value.get(name) {
        Some(Value::String(s)) => Some(s.as_str()),
        _ => None,
    };
    let key = |name: &str| -> Option<[u8; 32]> {
        let mut out = [0; 32];
        hex::decode_to_slice(text(name)?, &mut out).ok()?;
        Some(out)
    };
    let mut device_id = [0; DEVICE_ID_LEN];
    hex::decode_to_slice(text("device_id")?, &mut device_id).ok()?;
    Some(Linked {
        device_id,
        phone_key: key("phone_key")?,
        link: Keypair::from_private(key("link_key")?),
        cert: hex::decode(text("cert")?).ok()?,
        last: text("last").and_then(|a| a.parse().ok()),
        refused: value.get("refused") == Some(&Value::Bool(true)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY_MS: u64 = 24 * 60 * 60 * 1000;

    fn hello(wifi_key: Option<[u8; 32]>) -> Hello {
        Hello {
            device_id: "ab".repeat(16),
            wifi_key,
            ..crate::fake_phone::parsed_hello()
        }
    }

    fn links() -> (tempfile::TempDir, Links, SigningKey, [[u8; 32]; 1]) {
        let dir = tempfile::tempdir().unwrap();
        let links = Links::beside(&KeyStore::at(dir.path().join("keys")));
        let key = SigningKey::from_bytes(&[5; 32]);
        let enrolled = [key.verifying_key().to_bytes()];
        (dir, links, key, enrolled)
    }

    #[test]
    fn a_phone_set_up_is_remembered_until_forgotten() {
        let (_dir, links, key, enrolled) = links();
        let hello = hello(Some([9; 32]));
        let now = now_ms().unwrap();
        let state = |wifi| links.setup(&hello, wifi, &enrolled, now);
        assert_eq!(state(true), Setup::NotLinked);
        assert!(!links.forget(&[0xab; 16]).unwrap());

        links.set_up(&hello, &key).unwrap();
        assert_eq!(state(true), Setup::Ready);
        assert_eq!(state(false), Setup::Off);
        let saved = links.find(&[0xab; 16]).unwrap().unwrap();
        assert_eq!((saved.phone_key, saved.last), ([9; 32], None));

        let at = "192.168.1.20:45617".parse().unwrap();
        links.reached(&[0xab; 16], at).unwrap();
        assert_eq!(links.all().unwrap()[0].last, Some(at));
        links.set_up(&hello, &key).unwrap();
        assert_eq!(links.all().unwrap()[0].last, Some(at), "still tried first");

        assert!(links.forget(&[0xab; 16]).unwrap());
        assert_eq!(state(true), Setup::NotLinked);
    }

    #[test]
    fn a_link_the_phone_would_refuse_is_stale() {
        let (_dir, links, key, enrolled) = links();
        let now = now_ms().unwrap();
        let phone = hello(Some([9; 32]));
        links.set_up(&phone, &key).unwrap();
        assert_eq!(links.setup(&phone, true, &[], now), Setup::Stale);
        let later = now + linkcert::LIFETIME_MS + 60_000;
        assert_eq!(links.setup(&phone, true, &enrolled, later), Setup::Stale);
        // Its key changed; a cable connection learns the new one.
        let changed = hello(Some([8; 32]));
        assert_eq!(links.setup(&changed, true, &enrolled, now), Setup::Stale);
        links.learn(&changed).unwrap();
        assert_eq!(links.setup(&changed, true, &enrolled, now), Setup::Ready);

        links.mark_refused(&[0xab; 16]).unwrap();
        assert_eq!(links.setup(&changed, true, &enrolled, now), Setup::Stale);
        links.set_up(&changed, &key).unwrap();
        assert_eq!(links.setup(&changed, true, &enrolled, now), Setup::Ready);
    }

    #[test]
    fn an_older_app_cannot_be_set_up() {
        let (_dir, links, key, enrolled) = links();
        assert!(links.set_up(&hello(None), &key).is_err());
        assert_eq!(
            links.setup(&hello(None), true, &enrolled, 1),
            Setup::Unsupported
        );
    }

    #[test]
    fn a_certificate_is_renewed_in_its_last_month_by_its_own_key() {
        let (_dir, links, key, _) = links();
        links.set_up(&hello(Some([9; 32])), &key).unwrap();
        let cert = || links.all().unwrap()[0].cert.clone();
        let first = cert();
        let now = now_ms().unwrap();
        links.renew(&key, now + 300 * DAY_MS).unwrap();
        assert_eq!(cert(), first, "too early");
        let last_month = now + 340 * DAY_MS;
        links
            .renew(&SigningKey::from_bytes(&[6; 32]), last_month)
            .unwrap();
        assert_eq!(cert(), first, "another person's key");
        links.renew(&key, last_month).unwrap();
        assert_ne!(cert(), first);
        assert!(!linkcert::needs_renewal(&cert(), last_month));
    }

    #[test]
    fn unlocking_the_key_renews_it() {
        let (dir, links, _, _) = links();
        let store = KeyStore::at(dir.path().join("keys"));
        let cheap = crate::keyfile::KdfParams {
            memory_kib: 8,
            iterations: 1,
            parallelism: 1,
        };
        store.create("owner", b"a long pass phrase", cheap).unwrap();
        let key = store.load("owner", b"a long pass phrase").unwrap();
        links.set_up(&hello(Some([9; 32])), &key).unwrap();
        // As if made long ago.
        let old = links.all().unwrap().remove(0);
        let stale = linkcert::sign(&key, &old.device_id, &old.link.public, 1, 2);
        links.change(false, |p| p[0].cert = stale.clone()).unwrap();

        crate::keys::unlock(&store, "owner", b"a long pass phrase").unwrap();
        assert_ne!(links.all().unwrap()[0].cert, stale);
    }

    #[test]
    fn a_damaged_file_is_reported_and_can_be_set_up_again() {
        let (_dir, links, key, _) = links();
        let hello = hello(Some([9; 32]));
        links.set_up(&hello, &key).unwrap();
        std::fs::write(&links.path, b"{").unwrap();
        assert!(links.all().is_err());
        assert!(links.learn(&hello).is_err(), "never replaced by itself");
        links.set_up(&hello, &key).unwrap();
        assert_eq!(links.all().unwrap().len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn only_its_owner_can_read_the_file() {
        use std::os::unix::fs::PermissionsExt;
        let (_dir, links, key, _) = links();
        links.set_up(&hello(Some([9; 32])), &key).unwrap();
        let mode = std::fs::metadata(&links.path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
