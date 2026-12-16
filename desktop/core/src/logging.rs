//! Logs for bug reports, shared by both programs (docs/src/dev/debugging.md,
//! "Desktop programs"). The library logs with `tracing`; this sets up where
//! the lines go. The programs pass the writer, so the library itself never
//! touches the terminal.
//!
//! What may be logged: transports, operations, result codes, sizes, times,
//! versions and key fingerprints. Never a key, PIN, password, recovery
//! phrase, signature, bundle payload, the config's lists, a token, or names
//! a person chose (key names, file paths under their home folder): a log is
//! meant to be attached to a public issue.

use tracing::Level;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// The variable that turns logging on and names the level.
pub const ENV: &str = "QUITLOCK_LOG";

/// The level `QUITLOCK_LOG` asks for: `error`, `warn`, `info`, `debug` or
/// `trace` (or 1 to 5). Unset or empty means no logging. Any other value
/// still means the person wants logs, so it gives `debug`.
pub fn level_from_env() -> Option<Level> {
    let value = std::env::var(ENV).ok()?;
    level_named(&value)
}

fn level_named(value: &str) -> Option<Level> {
    let value = value.trim();
    if value.is_empty() || value.eq_ignore_ascii_case("off") || value == "0" {
        return None;
    }
    Some(value.parse().unwrap_or(Level::DEBUG))
}

/// Send QuitLock's log lines at `level` and above to `writer`, for the rest
/// of the program. Only QuitLock's own crates are logged: the window and
/// D-Bus libraries also use `tracing`, and would bury our lines.
/// Doing it twice is harmless: the second call changes nothing.
pub fn init<W>(level: Level, writer: W)
where
    W: for<'w> MakeWriter<'w> + Send + Sync + 'static,
{
    let lines = tracing_subscriber::fmt::layer()
        .with_writer(writer)
        .with_ansi(false)
        .with_target(true);
    // "quitlock" matches quitlock_core, quitlock_gui and the CLI by prefix.
    let ours = Targets::new().with_target("quitlock", level);
    let _ = tracing_subscriber::registry()
        .with(lines)
        .with(ours)
        .try_init();
}

/// Like [`init`], to `file`, and also to `also` when given: the desktop
/// app keeps a file, since on Windows it has no terminal to log to.
pub fn init_with_file<W>(level: Level, file: std::fs::File, also: Option<W>)
where
    W: for<'w> MakeWriter<'w> + Send + Sync + 'static,
{
    use tracing_subscriber::fmt::writer::{BoxMakeWriter, MakeWriterExt};
    let file = std::sync::Arc::new(file);
    match also {
        Some(also) => init(level, BoxMakeWriter::new(file.and(also))),
        None => init(level, BoxMakeWriter::new(file)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_read_from_their_names() {
        assert_eq!(level_named("warn"), Some(Level::WARN));
        assert_eq!(level_named(" TRACE "), Some(Level::TRACE));
        assert_eq!(level_named("2"), Some(Level::WARN));
    }

    #[test]
    fn unset_and_off_mean_no_logs() {
        assert_eq!(level_named(""), None);
        assert_eq!(level_named("off"), None);
        assert_eq!(level_named("0"), None);
    }

    #[test]
    fn anything_else_means_debug() {
        assert_eq!(level_named("yes"), Some(Level::DEBUG));
    }

    thread_local! {
        static LINES: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// Writes log lines to a buffer of the thread that logged them. Tests
    /// run in parallel; a logger of their own per test misses lines that
    /// tracing has already decided nobody listens to, so the whole test
    /// program shares one, set up with [`init`] itself.
    struct ThisThread;

    impl std::io::Write for ThisThread {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            LINES.with(|lines| lines.borrow_mut().extend_from_slice(data));
            Ok(data.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// Run `work` and return what it logged on this thread, at every level.
    fn logged_by<T>(work: impl FnOnce() -> T) -> (T, String) {
        static SET_UP: std::sync::Once = std::sync::Once::new();
        SET_UP.call_once(|| init(Level::TRACE, || ThisThread));
        LINES.with(|lines| lines.borrow_mut().clear());
        let result = work();
        let log = LINES.with(|lines| String::from_utf8_lossy(&lines.borrow()).into_owned());
        (result, log)
    }

    /// Making, unlocking and signing with a key logs, at the most detailed
    /// level, none of the PIN, the recovery phrase, the secret key or the
    /// signature.
    #[test]
    fn secrets_never_reach_the_log() {
        use crate::bundle::{BundleType, Envelope};
        use crate::cjson::Value;
        use crate::keyfile::KdfParams;
        use crate::keystore::KeyStore;

        let pin = "pin-735194";
        let dir = tempfile::tempdir().unwrap();
        let store = KeyStore::at(dir.path());
        let fast = KdfParams {
            memory_kib: 64,
            iterations: 1,
            parallelism: 1,
        };
        let key = crate::keyfile::generate().unwrap();
        let phrase = crate::phrase::of(&key);
        let (sealed, log) = logged_by(|| {
            store.save("owner", &key, pin.as_bytes(), fast).unwrap();
            assert!(store.load("owner", b"wrong-pin-1").is_err());
            let unlocked = crate::keys::unlock(&store, "owner", pin.as_bytes()).unwrap();
            let body = Value::object::<&str>([]);
            crate::phone::seal([7; 16], Some(&unlocked), BundleType::Exit, body, false).unwrap()
        });
        let (envelope, _) = Envelope::decode(&sealed.bytes).unwrap();

        assert!(
            log.contains("key unlocked") && log.contains("bundle sealed"),
            "{log}"
        );
        assert!(!log.contains(pin), "{log}");
        assert!(!log.contains("wrong-pin-1"), "{log}");
        assert!(!log.contains(phrase.as_str()), "{log}");
        let first_words: Vec<&str> = phrase.split_whitespace().take(3).collect();
        assert!(!log.contains(&first_words.join(" ")), "{log}");
        assert!(
            !log.to_lowercase().contains(&hex::encode(key.to_bytes())),
            "{log}"
        );
        for signature in &envelope.signatures {
            let hex = hex::encode(signature.signature);
            assert!(!log.to_lowercase().contains(&hex), "{log}");
        }
    }
}
