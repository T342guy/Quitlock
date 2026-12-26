//! Files on this computer: bundles, configs, invites, the time for their names.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::Config;
use crate::{Error, inspect};

/// Write `bytes` to a new file at `path`; an existing file is an error, never replaced.
/// A write that fails part-way removes what it wrote.
pub fn write_new(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    std::io::Write::write_all(&mut file, bytes)
        .and_then(|()| file.sync_all())
        .map_err(|e| {
            drop(file);
            let _ = std::fs::remove_file(path);
            format!("{}: {e}", path.display()).into()
        })
}

/// Replace `path` with `bytes` all at once: a crash leaves the old file or the new one.
pub fn replace_file(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    replace(path, bytes, false)
}

/// The same for a file only its owner may read, in a folder made for that if
/// it is not there. On Windows it keeps the folder's permissions, as key
/// files do ([`crate::keystore`]).
pub fn replace_private_file(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    if let Some(dir) = path.parent().filter(|dir| !dir.exists()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
                .map_err(|e| format!("{}: {e}", dir.display()))?;
        }
    }
    replace(path, bytes, true)
}

fn replace(path: &Path, bytes: &[u8], private: bool) -> Result<(), Error> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".partial");
    let temp = PathBuf::from(temp);
    // A .partial left by an earlier run that was cut short is only ever ours.
    let _ = std::fs::remove_file(&temp);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    options
        .open(&temp)
        .and_then(|mut file| {
            std::io::Write::write_all(&mut file, bytes)?;
            // Windows can flush only a handle open for writing.
            file.sync_all()
        })
        .map_err(|e| {
            let _ = std::fs::remove_file(&temp);
            format!("{}: {e}", temp.display())
        })?;
    std::fs::rename(&temp, path).map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        let hint = if cfg!(windows) && e.kind() == std::io::ErrorKind::PermissionDenied {
            " (is it open in another program? Close it and try again)"
        } else {
            ""
        };
        format!("{}: {e}{hint}", path.display()).into()
    })
}

/// A config file, read and checked.
pub fn read_config(file: &Path) -> Result<Config, Error> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(Config::from_toml(&text).map_err(|e| format!("{}: {e}", file.display()))?)
}

/// A whole file, with its name in any error.
pub fn read(file: &Path) -> Result<Vec<u8>, Error> {
    std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()).into())
}

/// QuitLock's folder in the user's configuration directory: `quitlock`
/// under `%APPDATA%` on Windows, `$XDG_CONFIG_HOME` or `~/.config` elsewhere.
/// The keys are in its `keys` folder unless `QUITLOCK_KEY_DIR` says otherwise.
pub fn config_dir() -> Option<PathBuf> {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(windows) {
        var("APPDATA")
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|home| home.join(".config")))
    };
    base.map(|b| b.join("quitlock"))
}

/// Milliseconds since 1970, UTC.
pub fn now_ms() -> Result<u64, Error> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64)
}

/// `20261115-1432`, for file names (UTC).
pub fn compact_time(unix_ms: u64) -> String {
    inspect::format_time(unix_ms)
        .trim_end_matches(" UTC")
        .replace(['-', ':'], "")
        .replace(' ', "-")
}

/// A file in the system's temporary folder, removed when dropped.
pub struct TempFile(PathBuf);

impl TempFile {
    /// A new file holding `bytes`, named `quitlock-<random><suffix>`.
    pub fn new(bytes: &[u8], suffix: &str) -> Result<TempFile, Error> {
        let mut name = [0u8; 8];
        getrandom::fill(&mut name).map_err(|_| "could not get random bytes")?;
        let path = std::env::temp_dir().join(format!("quitlock-{}{suffix}", hex::encode(name)));
        write_new(&path, bytes)?;
        Ok(TempFile(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_time_is_safe_in_file_names() {
        let t = compact_time(1_763_217_120_000);
        assert!(t.chars().all(|c| c.is_ascii_digit() || c == '-'), "{t}");
    }

    #[test]
    fn write_new_never_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x");
        write_new(&path, b"one").unwrap();
        assert!(write_new(&path, b"two").is_err());
        replace_file(&path, b"three").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"three");
    }
}
