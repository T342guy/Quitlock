//! Keys on this computer: asking for a PIN or password, unlocking, and
//! making, restoring and showing a key with its recovery phrase
//! (docs/src/guide/keys.md).

use quitlock_core::inspect::fingerprint;
use quitlock_core::keys::{self, Signer, TRIES};
use quitlock_core::keystore::KeyStore;
use quitlock_core::phrase::{self, Unlock};
use zeroize::Zeroizing;

use crate::ui::{self, Paint, paint};
use crate::{AnyError, pick_key};

/// Ask for the PIN or password that unlocks a key file, without echo.
/// `QUITLOCK_PASSPHRASE` replaces the prompt, for scripts and tests.
fn passphrase(confirm: bool) -> Result<Zeroizing<String>, AnyError> {
    if let Ok(value) = std::env::var("QUITLOCK_PASSPHRASE") {
        return Ok(Zeroizing::new(value));
    }
    let first = Zeroizing::new(ui::secret("PIN or password: ")?);
    if confirm {
        let second = Zeroizing::new(ui::secret("Again: ")?);
        if *first != *second {
            return Err("the two differ".into());
        }
    }
    Ok(first)
}

/// Ask for a new PIN or password for a key file, checked against the rules
/// (docs/src/design/authorisation.md): a PIN of at least 8 digits, with a warning, or a
/// password of at least 10 characters. A typo is asked again.
fn new_secret() -> Result<Zeroizing<String>, AnyError> {
    let check = |secret: &str| -> Result<(), AnyError> {
        if phrase::check_new(secret)? == Unlock::Pin {
            ui::warn(phrase::PIN_WARNING);
        }
        Ok(())
    };
    if let Ok(value) = std::env::var("QUITLOCK_PASSPHRASE") {
        check(&value)?;
        return Ok(Zeroizing::new(value));
    }
    for attempt in 1..=TRIES {
        let last = attempt == TRIES;
        let first = Zeroizing::new(ui::secret("New PIN or password: ")?);
        if let Err(e) = check(&first) {
            if last {
                return Err(e);
            }
            ui::warn(format!("{e}; try again"));
            continue;
        }
        let second = Zeroizing::new(ui::secret("Again: ")?);
        if *first == *second {
            return Ok(first);
        }
        if last {
            break;
        }
        ui::warn("the two differ; try again");
    }
    Err("the two differ; nothing was saved".into())
}

/// Unlock the key `name`, asking for its PIN or password; a wrong one is asked again.
pub(crate) fn unlock(store: &KeyStore, name: &str) -> Result<ed25519_dalek::SigningKey, AnyError> {
    Ok(unlock_with_secret(store, name)?.0)
}

/// [unlock], keeping the PIN or password that worked, for the phone secret.
pub(crate) fn unlock_with_secret(
    store: &KeyStore,
    name: &str,
) -> Result<(ed25519_dalek::SigningKey, Zeroizing<String>), AnyError> {
    let scripted = std::env::var("QUITLOCK_PASSPHRASE").is_ok();
    let mut attempt = 0;
    loop {
        attempt += 1;
        let secret = passphrase(false)?;
        match ui::spin("Unlocking the key", || {
            keys::unlock(store, name, secret.as_bytes())
        }) {
            Err(e) if keys::is_wrong_secret(&e) && !scripted && attempt < TRIES => {
                ui::warn("wrong PIN or password; try again")
            }
            other => return Ok((other?, secret)),
        }
    }
}

/// Pick the key to sign with and unlock it, before connecting: over adb an
/// armed phone allows USB debugging for 5 minutes, and a mistyped PIN or
/// password should not cost that time.
pub(crate) fn unlocked(store: &KeyStore, name: Option<&str>) -> Result<Signer, AnyError> {
    let entry = pick_key(store, name)?;
    println!(
        "Signing with your key '{}'.",
        paint(Paint::Bold, &entry.name)
    );
    let key = unlock(store, &entry.name)?;
    Ok(Signer { entry, key })
}

/// Make a key called `name`: a new PIN or password, then the recovery phrase.
pub(crate) fn create_key(
    store: &KeyStore,
    name: &str,
) -> Result<quitlock_core::keystore::Entry, AnyError> {
    keys::name_is_free(store, name)?;
    println!(
        "Choose a PIN or password for the key '{}'. A password of at least 10 characters",
        paint(Paint::Bold, name)
    );
    println!("is best; a PIN needs at least 8 digits.");
    let secret = new_secret()?;
    let (entry, key) = ui::spin("Locking the key under your PIN or password", || {
        keys::create(store, name, secret.as_bytes())
    })?;
    ui::ok(format!(
        "Created key '{}' in {}",
        entry.name,
        store.dir().display()
    ));
    ui::field("Public key", hex::encode(entry.public_key));
    ui::field("Fingerprint", fingerprint(&entry.public_key));
    show_phrase(&key, true)?;
    Ok(entry)
}

/// Rebuild a key from its recovery phrase and store it as `name`.
pub(crate) fn restore_key(
    store: &KeyStore,
    name: &str,
) -> Result<quitlock_core::keystore::Entry, AnyError> {
    keys::name_is_free(store, name)?;
    let words = match std::env::var("QUITLOCK_PHRASE") {
        Ok(words) => Zeroizing::new(words),
        Err(_) => Zeroizing::new(ui::secret(
            "Recovery phrase (24 words; not shown as you type): ",
        )?),
    };
    let key = keys::from_phrase(&words)?;
    let public_key = key.verifying_key().to_bytes();
    ui::ok(format!(
        "The words check out: key with fingerprint {}.",
        paint(Paint::Bold, fingerprint(&public_key))
    ));
    if let Some(same) = keys::find(store, &public_key)? {
        ui::warn(format!(
            "this computer already has this key, as '{}'",
            same.name
        ));
    }
    println!("Choose a PIN or password for it on this computer.");
    let secret = new_secret()?;
    let entry = ui::spin("Locking the key under your PIN or password", || {
        keys::restore(store, name, &key, secret.as_bytes())
    })?;
    ui::ok(format!(
        "Restored key '{}' in {}",
        entry.name,
        store.dir().display()
    ));
    ui::field("Public key", hex::encode(entry.public_key));
    Ok(entry)
}

/// Show a key's recovery phrase, numbered. On a terminal, when `first` is
/// set, wait until the user says it is written down.
pub(crate) fn show_phrase(key: &ed25519_dalek::SigningKey, first: bool) -> Result<(), AnyError> {
    let words = phrase::of(key);
    println!();
    ui::heading("Recovery phrase");
    println!("  These 24 words are the key itself. With them, `quitlock key restore` rebuilds it");
    println!("  on any computer, even if this one or its PIN or password is lost. Anyone who has");
    println!("  them can sign as you: write them on paper or keep them in a password manager,");
    println!("  never in a photo or a chat.");
    println!();
    let list: Vec<&str> = words.split(' ').collect();
    for row in list.chunks(6).enumerate() {
        let (r, chunk) = row;
        let line: Vec<String> = chunk
            .iter()
            .enumerate()
            .map(|(i, w)| format!("{:>2} {:<9}", r * 6 + i + 1, w))
            .collect();
        println!("  {}", paint(Paint::Bold, line.join(" ").trim_end()));
    }
    println!();
    if first {
        ui::press_enter(
            "Press Enter once you have written them down. They are not shown again unless you ask.",
        )?;
        if ui::interactive() && std::env::var_os("QUITLOCK_PASSPHRASE").is_none() {
            check_phrase_copy(&list)?;
        }
    }
    Ok(())
}

/// Clear the screen and ask for three of the words, so a phrase that was
/// not written down (or written down wrongly) is caught now, not when it is
/// needed. Typing `skip` skips the check.
fn check_phrase_copy(words: &[&str]) -> Result<(), AnyError> {
    loop {
        // Clear the screen and the scrollback, so the words are read from
        // paper. Through crossterm, which works on every Windows console,
        // whether colours are on or not.
        {
            use ratatui::crossterm::{
                cursor::MoveTo,
                execute,
                terminal::{Clear, ClearType},
            };
            let mut out = std::io::stdout();
            execute!(
                out,
                Clear(ClearType::Purge),
                Clear(ClearType::All),
                MoveTo(0, 0)
            )?;
        }
        println!("Check your copy: type the words at these positions from what you wrote down.");
        println!("{}", paint(Paint::Dim, "(Type skip to skip this check.)"));
        let positions = keys::check_positions(words.len())?;
        let mut right = true;
        for p in positions {
            let answer = ui::ask(&format!("  Word {}:", p + 1))?;
            if answer.eq_ignore_ascii_case("skip") {
                ui::warn(
                    "skipped the check. Make sure the phrase you wrote down is right: `quitlock key phrase <name>` shows it again.",
                );
                return Ok(());
            }
            right &= keys::word_matches(words, p, &answer);
        }
        if right {
            ui::ok("Your copy of the recovery phrase checks out.");
            return Ok(());
        }
        ui::warn("that does not match. Here are the words again; check your copy.");
        println!();
        for row in words.chunks(6).enumerate() {
            let (r, chunk) = row;
            let line: Vec<String> = chunk
                .iter()
                .enumerate()
                .map(|(i, w)| format!("{:>2} {:<9}", r * 6 + i + 1, w))
                .collect();
            println!("  {}", paint(Paint::Bold, line.join(" ").trim_end()));
        }
        println!();
        ui::press_enter("Press Enter when your copy is right.")?;
    }
}
