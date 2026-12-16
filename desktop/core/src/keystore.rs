//! The directory of encrypted key files on this computer.

use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use ed25519_dalek::SigningKey;

use crate::bundle::key_id;
use crate::keyfile::{self, Header, KdfParams};

pub const EXTENSION: &str = "qlkey";

#[derive(Debug)]
pub enum Error {
    BadName(String),
    Exists(PathBuf),
    NotFound(String),
    NoHome,
    KeyFile(PathBuf, keyfile::Error),
    Io(PathBuf, std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BadName(name) => write!(
                f,
                "'{name}' is not a usable key name (use 1 to 32 of: a-z 0-9 _ -)"
            ),
            Error::Exists(path) => write!(
                f,
                "{} already exists; refusing to overwrite it",
                path.display()
            ),
            Error::NotFound(name) => write!(f, "no key named '{name}' (see `quitlock key list`)"),
            Error::NoHome => {
                f.write_str("cannot work out where to keep keys; set QUITLOCK_KEY_DIR")
            }
            Error::KeyFile(path, e) => write!(f, "{}: {e}", path.display()),
            Error::Io(path, e) => write!(f, "{}: {e}", path.display()),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub public_key: [u8; 32],
    pub key_id: [u8; 32],
}

/// Key files that could not be read, with why.
pub type Unreadable = Vec<(PathBuf, Error)>;

pub struct KeyStore {
    dir: PathBuf,
}

fn name_ok(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// Write a file that must not already exist, readable only by its owner.
/// A write that fails part-way removes what it wrote, so no half key file
/// is left under the key's name.
///
/// On Windows the file keeps the folder's permissions: the default key
/// folder is in the user's own profile (%APPDATA%), which other users
/// cannot read.
fn write_new(path: &Path, contents: &[u8]) -> Result<(), Error> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => Error::Exists(path.to_path_buf()),
        _ => Error::Io(path.to_path_buf(), e),
    })?;
    file.write_all(contents)
        .and_then(|()| file.sync_all())
        .map_err(|e| {
            drop(file);
            let _ = fs::remove_file(path);
            Error::Io(path.to_path_buf(), e)
        })
}

fn read_key_file(path: &Path) -> Result<(Vec<u8>, Header), Error> {
    let bytes = fs::read(path).map_err(|e| Error::Io(path.to_path_buf(), e))?;
    let header = Header::parse(&bytes).map_err(|e| Error::KeyFile(path.to_path_buf(), e))?;
    Ok((bytes, header))
}

impl KeyStore {
    pub fn at(dir: impl Into<PathBuf>) -> KeyStore {
        KeyStore { dir: dir.into() }
    }

    /// `QUITLOCK_KEY_DIR` if set; otherwise `quitlock/keys` under the user's
    /// configuration directory.
    pub fn default_dir() -> Result<PathBuf, Error> {
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        if let Some(dir) = var("QUITLOCK_KEY_DIR") {
            return Ok(dir);
        }
        crate::files::config_dir()
            .map(|dir| dir.join("keys"))
            .ok_or(Error::NoHome)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Refuse a name no key file could have, before anything is asked for.
    pub fn check_name(name: &str) -> Result<(), Error> {
        if name_ok(name) {
            Ok(())
        } else {
            Err(Error::BadName(name.to_string()))
        }
    }

    fn path(&self, name: &str) -> Result<PathBuf, Error> {
        Self::check_name(name)?;
        Ok(self.dir.join(format!("{name}.{EXTENSION}")))
    }

    fn ensure_dir(&self) -> Result<(), Error> {
        fs::create_dir_all(&self.dir).map_err(|e| Error::Io(self.dir.clone(), e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&self.dir, fs::Permissions::from_mode(0o700))
                .map_err(|e| Error::Io(self.dir.clone(), e))?;
        }
        Ok(())
    }

    /// Every readable key file, sorted by name. Needs no passphrase. A
    /// file that cannot be read as a key is passed over, so one damaged file
    /// does not hide the others; [`KeyStore::unreadable`] names them.
    pub fn list(&self) -> Result<Vec<Entry>, Error> {
        self.scan().map(|(entries, _)| entries)
    }

    /// Key files that could not be read, with why, sorted by path.
    pub fn unreadable(&self) -> Result<Unreadable, Error> {
        self.scan().map(|(_, bad)| bad)
    }

    /// Whether a key file of this name is there, readable or not.
    pub fn exists(&self, name: &str) -> Result<bool, Error> {
        Ok(self.path(name)?.exists())
    }

    fn scan(&self) -> Result<(Vec<Entry>, Unreadable), Error> {
        let reader = match fs::read_dir(&self.dir) {
            Ok(reader) => reader,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok((Vec::new(), Vec::new()));
            }
            Err(e) => return Err(Error::Io(self.dir.clone(), e)),
        };
        let mut entries = Vec::new();
        let mut bad = Vec::new();
        for item in reader {
            let path = item.map_err(|e| Error::Io(self.dir.clone(), e))?.path();
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            if path.extension().and_then(|e| e.to_str()) != Some(EXTENSION) || !name_ok(name) {
                continue;
            }
            match read_key_file(&path) {
                Ok((_, header)) => entries.push(Entry {
                    name: name.to_string(),
                    public_key: header.public_key,
                    key_id: key_id(&header.public_key),
                }),
                Err(e) => bad.push((path, e)),
            }
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        bad.sort_by(|a, b| a.0.cmp(&b.0));
        Ok((entries, bad))
    }

    /// Generate a key and store it encrypted. The plaintext key is never written.
    pub fn create(&self, name: &str, passphrase: &[u8], kdf: KdfParams) -> Result<Entry, Error> {
        let path = self.path(name)?;
        let key = keyfile::generate().map_err(|e| Error::KeyFile(path.clone(), e))?;
        self.save(name, &key, passphrase, kdf)
    }

    /// Store `key` encrypted under `name`, which must not exist yet: a new
    /// key, or one rebuilt from its recovery phrase.
    pub fn save(
        &self,
        name: &str,
        key: &SigningKey,
        passphrase: &[u8],
        kdf: KdfParams,
    ) -> Result<Entry, Error> {
        let path = self.path(name)?;
        let file =
            keyfile::seal(key, passphrase, kdf).map_err(|e| Error::KeyFile(path.clone(), e))?;
        self.ensure_dir()?;
        write_new(&path, &file)?;
        let public_key = key.verifying_key().to_bytes();
        tracing::info!(
            key = %crate::inspect::fingerprint(&public_key),
            memory_kib = kdf.memory_kib,
            "key saved"
        );
        Ok(Entry {
            name: name.to_string(),
            public_key,
            key_id: key_id(&public_key),
        })
    }

    /// Decrypt a stored key for signing.
    pub fn load(&self, name: &str, passphrase: &[u8]) -> Result<SigningKey, Error> {
        let path = self.path(name)?;
        if !path.exists() {
            return Err(Error::NotFound(name.to_string()));
        }
        let (bytes, header) = read_key_file(&path)?;
        let started = std::time::Instant::now();
        let opened = keyfile::open(&bytes, passphrase);
        let key = crate::inspect::fingerprint(&header.public_key);
        let ms = started.elapsed().as_millis() as u64;
        match &opened {
            Ok(_) => tracing::info!(%key, ms, "key unlocked"),
            Err(e) => tracing::warn!(%key, ms, error = %e, "key not unlocked"),
        }
        opened.map_err(|e| Error::KeyFile(path, e))
    }

    /// Copy the encrypted key file out, for backup or another computer.
    pub fn export(&self, name: &str, to: &Path) -> Result<(), Error> {
        let path = self.path(name)?;
        if !path.exists() {
            return Err(Error::NotFound(name.to_string()));
        }
        let (bytes, _) = read_key_file(&path)?;
        write_new(to, &bytes)
    }

    /// Copy an encrypted key file in. It stays encrypted under its own passphrase.
    pub fn import(&self, name: &str, from: &Path) -> Result<Entry, Error> {
        let path = self.path(name)?;
        let (bytes, header) = read_key_file(from)?;
        self.ensure_dir()?;
        write_new(&path, &bytes)?;
        tracing::info!(key = %crate::inspect::fingerprint(&header.public_key), "key imported");
        Ok(Entry {
            name: name.to_string(),
            public_key: header.public_key,
            key_id: key_id(&header.public_key),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAST: KdfParams = KdfParams {
        memory_kib: 64,
        iterations: 1,
        parallelism: 1,
    };

    #[test]
    fn create_list_load() {
        let dir = tempfile::tempdir().unwrap();
        let store = KeyStore::at(dir.path().join("keys"));
        assert!(store.list().unwrap().is_empty());

        let made = store.create("owner", b"pw", FAST).unwrap();
        store.create("backup-2", b"pw2", FAST).unwrap();
        let listed = store.list().unwrap();
        assert_eq!(
            listed.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
            ["backup-2", "owner"]
        );
        assert_eq!(listed[1], made);

        let key = store.load("owner", b"pw").unwrap();
        assert_eq!(key.verifying_key().to_bytes(), made.public_key);
        assert!(matches!(
            store.load("owner", b"nope"),
            Err(Error::KeyFile(_, keyfile::Error::WrongPassphrase))
        ));
        assert!(matches!(
            store.load("ghost", b"pw"),
            Err(Error::NotFound(_))
        ));
    }

    #[test]
    fn never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let store = KeyStore::at(dir.path());
        store.create("owner", b"pw", FAST).unwrap();
        assert!(matches!(
            store.create("owner", b"pw", FAST),
            Err(Error::Exists(_))
        ));

        let out = dir.path().join("backup.bin");
        store.export("owner", &out).unwrap();
        assert!(matches!(store.export("owner", &out), Err(Error::Exists(_))));
        assert!(matches!(store.import("owner", &out), Err(Error::Exists(_))));
    }

    #[test]
    fn export_then_import_keeps_the_key_and_its_passphrase() {
        let dir = tempfile::tempdir().unwrap();
        let first = KeyStore::at(dir.path().join("a"));
        let second = KeyStore::at(dir.path().join("b"));
        let made = first.create("owner", b"pw", FAST).unwrap();

        let out = dir.path().join("owner.qlkey");
        first.export("owner", &out).unwrap();
        // What leaves the store is the encrypted file, byte for byte.
        assert_eq!(
            fs::read(&out).unwrap(),
            fs::read(dir.path().join("a/owner.qlkey")).unwrap()
        );

        let imported = second.import("restored", &out).unwrap();
        assert_eq!(imported.key_id, made.key_id);
        assert!(second.load("restored", b"pw").is_ok());
    }

    #[test]
    fn rejects_bad_names_and_non_key_files() {
        let dir = tempfile::tempdir().unwrap();
        let store = KeyStore::at(dir.path());
        for name in ["", "Owner", "a/b", "..", "a b", &"x".repeat(33)] {
            assert!(
                matches!(store.create(name, b"pw", FAST), Err(Error::BadName(_))),
                "{name}"
            );
        }
        let junk = dir.path().join("junk.txt");
        fs::write(&junk, b"hello").unwrap();
        assert!(matches!(
            store.import("junk", &junk),
            Err(Error::KeyFile(..))
        ));
        // Files that are not key files are ignored by list.
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn a_damaged_key_file_does_not_hide_the_others() {
        let dir = tempfile::tempdir().unwrap();
        let store = KeyStore::at(dir.path());
        store.create("owner", b"pw", FAST).unwrap();
        // As a write cut short, or a file from a newer version, would leave it.
        fs::write(dir.path().join("broken.qlkey"), b"QLK").unwrap();
        let listed = store.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "owner");
        let bad = store.unreadable().unwrap();
        assert_eq!(bad.len(), 1);
        assert!(bad[0].0.ends_with("broken.qlkey"));
        // Its name stays taken: create never overwrites.
        assert!(store.exists("broken").unwrap());
        assert!(matches!(
            store.create("broken", b"pw", FAST),
            Err(Error::Exists(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn key_files_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let store = KeyStore::at(dir.path().join("keys"));
        store.create("owner", b"pw", FAST).unwrap();
        let mode = |p: PathBuf| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(dir.path().join("keys/owner.qlkey")), 0o600);
        assert_eq!(mode(dir.path().join("keys")), 0o700);
    }
}
