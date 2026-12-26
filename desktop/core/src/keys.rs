//! The owner's and partner's keys on this computer: choosing one, unlocking
//! it, making and restoring one. The programs ask for names, PINs and
//! passwords; these functions take them as given.

use ed25519_dalek::SigningKey;

use crate::inspect::{KnownKey, fingerprint};
use crate::keyfile::{self, KdfParams};
use crate::keystore::{self, Entry, KeyStore};
use crate::wifi::links::Links;
use crate::{Error, phrase};

/// How many times a mistyped PIN or password may be typed.
pub const TRIES: usize = 3;

/// A key picked and unlocked, ready to sign. Its secret half is wiped from
/// memory when this is dropped (ed25519-dalek zeroizes `SigningKey`).
pub struct Signer {
    pub entry: Entry,
    pub key: SigningKey,
}

/// Unlock the key `name` with its PIN or password. A Wi-Fi certificate it
/// signed that is about to run out is signed again while it is unlocked
/// (docs/src/protocol/wifi.md, "Link certificate").
pub fn unlock(store: &KeyStore, name: &str, secret: &[u8]) -> Result<SigningKey, keystore::Error> {
    let key = store.load(name, secret)?;
    let renewed = crate::files::now_ms().and_then(|now| Links::beside(store).renew(&key, now));
    if let Err(e) = renewed {
        tracing::warn!(error = %e, "could not look after the Wi-Fi certificates");
    }
    Ok(key)
}

/// Whether unlocking failed only because the PIN or password was wrong, so
/// it is worth asking again.
pub fn is_wrong_secret(error: &keystore::Error) -> bool {
    matches!(
        error,
        keystore::Error::KeyFile(_, keyfile::Error::WrongPassphrase)
    )
}

/// Refuse a key name that is taken or unusable, before asking for anything.
pub fn name_is_free(store: &KeyStore, name: &str) -> Result<(), Error> {
    KeyStore::check_name(name)?;
    if store.exists(name)? {
        return Err(
            format!("there is already a key named '{name}' (see `quitlock key list`)").into(),
        );
    }
    Ok(())
}

/// Make a new key `name`, locked under `secret`. Returns it, so the
/// program can show its recovery phrase ([`phrase::of`]).
pub fn create(store: &KeyStore, name: &str, secret: &[u8]) -> Result<(Entry, SigningKey), Error> {
    name_is_free(store, name)?;
    let key = keyfile::generate()?;
    let entry = store.save(name, &key, secret, KdfParams::DEFAULT)?;
    Ok((entry, key))
}

/// The key a recovery phrase stands for, checked before anything is saved.
pub fn from_phrase(words: &str) -> Result<SigningKey, Error> {
    Ok(phrase::key_from(words)?)
}

/// Store a key rebuilt from its recovery phrase as `name`, under `secret`.
pub fn restore(
    store: &KeyStore,
    name: &str,
    key: &SigningKey,
    secret: &[u8],
) -> Result<Entry, Error> {
    name_is_free(store, name)?;
    Ok(store.save(name, key, secret, KdfParams::DEFAULT)?)
}

/// A key on this computer with this public key, if there is one.
pub fn find(store: &KeyStore, public_key: &[u8; 32]) -> Result<Option<Entry>, Error> {
    Ok(store
        .list()?
        .into_iter()
        .find(|e| &e.public_key == public_key))
}

/// The keys on this computer, labelled for display.
pub fn local_keys(store: &KeyStore) -> Result<Vec<KnownKey>, Error> {
    Ok(store
        .list()?
        .into_iter()
        .map(|e| KnownKey {
            label: format!("your key '{}'", e.name),
            public_key: e.public_key,
        })
        .collect())
}

/// A public key given as 64 hex characters, or as the name of a key on this computer.
pub fn public_key_of(store: &KeyStore, text: &str) -> Result<[u8; 32], Error> {
    if let Some(key) = hex::decode(text).ok().and_then(|b| b.try_into().ok()) {
        return Ok(key);
    }
    store
        .list()?
        .into_iter()
        .find(|e| e.name == text)
        .map(|e| e.public_key)
        .ok_or_else(|| {
            format!(
                "'{text}' is neither a public key of 64 hex characters nor a key on this computer"
            )
            .into()
        })
}

/// Which key to use, as far as the library can tell.
pub enum Pick {
    /// The one named, or the only one there is.
    One(Entry),
    /// More than one, none named: the program asks which.
    Several(Vec<Entry>),
}

/// The key named, or the only one there is; [`Pick::Several`] when the
/// person has to choose.
pub fn pick(store: &KeyStore, name: Option<&str>) -> Result<Pick, Error> {
    let mut keys = store.list()?;
    match name {
        Some(name) => keys
            .into_iter()
            .find(|e| e.name == name)
            .map(Pick::One)
            .ok_or_else(|| format!("no key named '{name}' (see `quitlock key list`)").into()),
        None if keys.len() == 1 => Ok(Pick::One(keys.remove(0))),
        None if keys.is_empty() => Err(
            "there are no keys on this computer. Create one with `quitlock key new <name>`, or run `quitlock setup`"
                .into(),
        ),
        None => Ok(Pick::Several(keys)),
    }
}

/// The error for [`Pick::Several`] where nobody can be asked.
pub fn several_error(keys: &[Entry]) -> Error {
    format!(
        "there is more than one key on this computer ({}); say which with --key <name>",
        keys.iter()
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    )
    .into()
}

/// A key as a person sees it: its name and fingerprint.
pub fn label(entry: &Entry) -> String {
    format!("{:<16} {}", entry.name, fingerprint(&entry.public_key))
}

/// Three different word positions (0-based, in order) for checking a
/// written-down recovery phrase of `count` words.
pub fn check_positions(count: usize) -> Result<Vec<usize>, Error> {
    if count < 3 {
        return Err("a recovery phrase has at least three words".into());
    }
    let mut random = [0u8; 3];
    getrandom::fill(&mut random).map_err(|_| "could not get random bytes")?;
    let mut positions: Vec<usize> = Vec::new();
    for byte in random {
        let mut p = byte as usize % count;
        while positions.contains(&p) {
            p = (p + 1) % count;
        }
        positions.push(p);
    }
    positions.sort_unstable();
    Ok(positions)
}

/// Whether `answer` is the word at `position` of `words` (case ignored).
pub fn word_matches(words: &[&str], position: usize, answer: &str) -> bool {
    words
        .get(position)
        .is_some_and(|w| answer.trim().eq_ignore_ascii_case(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAST: KdfParams = KdfParams {
        memory_kib: 64,
        iterations: 1,
        parallelism: 1,
    };

    fn store() -> (tempfile::TempDir, KeyStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = KeyStore::at(dir.path());
        (dir, store)
    }

    #[test]
    fn picking_a_key() {
        let (_dir, store) = store();
        assert!(pick(&store, None).is_err());
        let fast = FAST;
        let a = keyfile::generate().unwrap();
        store.save("a", &a, b"secret-one", fast).unwrap();
        assert!(matches!(pick(&store, None).unwrap(), Pick::One(e) if e.name == "a"));
        store
            .save("b", &keyfile::generate().unwrap(), b"secret-two", fast)
            .unwrap();
        match pick(&store, None).unwrap() {
            Pick::Several(keys) => {
                assert_eq!(keys.len(), 2);
                assert!(several_error(&keys).to_string().contains("a, b"));
            }
            Pick::One(_) => panic!("two keys, none named"),
        }
        assert!(matches!(pick(&store, Some("b")).unwrap(), Pick::One(e) if e.name == "b"));
        assert!(pick(&store, Some("c")).is_err());
        assert!(name_is_free(&store, "a").is_err());
        assert!(name_is_free(&store, "c").is_ok());
    }

    #[test]
    fn a_wrong_secret_is_told_apart() {
        let (_dir, store) = store();
        store
            .save("a", &keyfile::generate().unwrap(), b"secret-one", FAST)
            .unwrap();
        let wrong = unlock(&store, "a", b"nope").unwrap_err();
        assert!(is_wrong_secret(&wrong));
        assert!(unlock(&store, "a", b"secret-one").is_ok());
    }

    #[test]
    fn phrase_check_positions_differ() {
        for _ in 0..50 {
            let p = check_positions(24).unwrap();
            assert_eq!(p.len(), 3);
            assert!(p[0] < p[1] && p[1] < p[2] && p[2] < 24);
        }
        assert!(word_matches(&["apple", "pear"], 1, " PEAR "));
        assert!(!word_matches(&["apple"], 3, "apple"));
    }
}
