use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::{Parser, Subcommand};
use quitlock_core::bundle::{self, Body, BundleType, Envelope, Payload};
use quitlock_core::cjson::Value;
use quitlock_core::eventlog::{self, Chain, Tone};
use quitlock_core::inspect::{self, fingerprint, KnownKey};
use quitlock_core::keyfile::{self, KdfParams};
use quitlock_core::keystore::KeyStore;
use quitlock_core::link::{self, Link, Reach, Transport};
use quitlock_core::phrase::{self, Unlock};
use quitlock_core::session::BundleResult;
use sha2::Digest;
use ui::{paint, Paint};
use zeroize::Zeroizing;

mod partner;
mod prompt;
mod provision;
mod setup;
mod tui;
mod ui;

#[derive(Parser)]
#[command(
    name = "quitlock",
    version,
    about = "Set up a QuitLock phone and authorise changes to it over USB.",
    long_about = "Set up a QuitLock phone and authorise changes to it over USB.\n\n\
        Commands that reach the phone need it plugged in and unlocked; nothing needs\n\
        a tap. On an armed phone with no USB accessory (Windows, --transport adb), tap\n\
        Allow USB debugging in QuitLock first. `quitlock dash` shows the phone\n\
        interactively.\n\n\
        Colour is used on a terminal; set NO_COLOR=1 to turn it off.",
    after_help = "New here? `quitlock setup` walks you through setting up a phone."
)]
struct Cli {
    /// Directory holding encrypted key files [env: QUITLOCK_KEY_DIR]
    #[arg(long, global = true, value_name = "DIR")]
    key_dir: Option<PathBuf>,

    /// Path to the adb program (default: found on PATH)
    #[arg(long, global = true, value_name = "PATH")]
    adb: Option<PathBuf>,

    /// How to reach the phone: auto uses the USB accessory on Linux, and adb
    #[arg(long, global = true, value_enum, default_value_t = TransportArg::Auto)]
    transport: TransportArg,

    /// Do not ask "Send it?" before a loosening change; for scripts
    #[arg(long, short = 'y', global = true)]
    yes: bool,

    #[command(subcommand)]
    command: Command,
}

/// `--transport`: [`Transport`] with the help text clap shows.
#[derive(Clone, Copy, clap::ValueEnum)]
enum TransportArg {
    /// adb when the phone has it on; otherwise the USB accessory (Linux).
    Auto,
    /// Only the USB accessory: no adb needed, and adb stays off on an armed phone. Linux only.
    Usb,
    /// Only adb. On an armed phone, tap Allow USB debugging on it first.
    Adb,
}

impl From<TransportArg> for Transport {
    fn from(arg: TransportArg) -> Self {
        match arg {
            TransportArg::Auto => Transport::Auto,
            TransportArg::Usb => Transport::Usb,
            TransportArg::Adb => Transport::Adb,
        }
    }
}

#[derive(Subcommand)]
enum Command {
    /// Set up a phone step by step: your key, the phone, the app and a first config
    ///
    /// Asks a question at each step and explains what it is about to do.
    /// Nothing is enforced until you tap Arm on the phone.
    Setup {
        /// Only show, and offer to install, the udev rule Linux needs for the USB accessory
        #[arg(long)]
        udev: bool,
    },
    /// Manage the signing keys kept on this computer
    #[command(subcommand)]
    Key(KeyCommand),
    /// Get a phone ready: check it, install QuitLock, make it device owner, enrol your key
    ///
    /// With --check, only reads the phone and lists what stops setup. Without
    /// it, helps clear those things (asking before removing anything),
    /// installs the APK, makes QuitLock the device owner and enrols your key.
    /// Nothing is enforced until you arm QuitLock on the phone.
    Provision {
        /// Only check the phone; change nothing
        #[arg(long, conflicts_with_all = ["apk", "github", "tag", "repo", "key", "partner", "config"])]
        check: bool,
        #[command(flatten)]
        source: ApkSourceArgs,
        /// Name of your owner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// Partner's public key, 64 hex characters. Turns on partner mode.
        #[arg(long, value_name = "HEX")]
        partner: Option<String>,
        /// Settings to enrol with, a config file (default: the recommended settings).
        /// On a phone your key is already enrolled on, they are sent as a config change.
        #[arg(long, value_name = "FILE")]
        config: Option<PathBuf>,
    },
    /// Show the phone's state, mode, countdown and self-check result
    Status,
    /// Interactive view of the phone: status, countdown, history and config
    ///
    /// Read-only: nothing is signed or sent. Stays connected while it runs
    /// and refreshes every few seconds; q quits.
    Dash,
    /// Enrol your key on a new phone, or pair a new key with one that asks for it
    ///
    /// A new phone (device owner, not armed, no keys) gets your key and the
    /// settings from --config, or the recommended ones. A phone where "Pair a
    /// new key" was tapped gets your key in place of all its keys, and keeps
    /// its config. A phone your key is already enrolled on gets the settings
    /// from --config as a config change.
    Enrol {
        /// Name of your owner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// Partner's public key, 64 hex characters. Turns on partner mode.
        #[arg(long, value_name = "HEX")]
        partner: Option<String>,
        /// Settings to enrol with, a config file (default: the recommended settings)
        #[arg(long, value_name = "FILE")]
        config: Option<PathBuf>,
        /// Write the signed bundle to a file instead of sending it (new phones only)
        #[arg(long, value_name = "PATH", visible_alias = "out")]
        to_file: Option<PathBuf>,
    },
    /// Change the phone's settings, or create and check config files
    #[command(subcommand)]
    Config(ConfigCommand),
    /// Remove QuitLock from the phone, after the phone's delay
    #[command(subcommand)]
    Exit(ExitCommand),
    /// The phone's history of changes
    #[command(subcommand)]
    Log(LogCommand),
    /// Add a partner, approve as one, or remove one
    #[command(subcommand)]
    Partner(PartnerCommand),
    /// Replace a forgotten phone PIN or password, signed with a key of that person
    #[command(subcommand)]
    PhoneSecret(PhoneSecretCommand),
    /// Send an already signed bundle to the phone
    Send {
        /// Bundle file
        bundle: PathBuf,
    },
    /// Show what a bundle would change, in plain words
    Inspect {
        /// Bundle file
        bundle: PathBuf,
    },
    /// Sign and send a new version of the QuitLock app
    ///
    /// Give an APK file, or --github to download the latest release. While
    /// the phone is armed, an update waits out the phone's delay like any
    /// loosening change and can be cancelled on the phone until then. The
    /// phone installs only an APK signed like the app it already has.
    #[command(group = clap::ArgGroup::new("from").required(true).args(["apk", "github"]))]
    Update {
        #[command(flatten)]
        source: ApkSourceArgs,
        /// Name of your owner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// Write the signed bundle, with the APK after it, to a file instead of sending it
        #[arg(long, value_name = "PATH", visible_alias = "out")]
        to_file: Option<PathBuf>,
        /// Send it unsigned, to approve on the phone with your phone PIN or password
        #[arg(long, conflicts_with = "key")]
        draft: bool,
    },
}

impl Command {
    /// Commands that can write a bundle to a file instead of sending it.
    fn writes_files(&self) -> bool {
        match self {
            Command::Enrol { .. }
            | Command::Update { .. }
            | Command::Exit(_)
            | Command::PhoneSecret(_)
            | Command::Config(ConfigCommand::Push { .. }) => true,
            Command::Key(k) => matches!(k, KeyCommand::Add { .. } | KeyCommand::Remove { .. }),
            Command::Partner(p) => matches!(p, PartnerCommand::Remove { .. }),
            _ => false,
        }
    }
}

/// Where an APK comes from: a file, or a GitHub release.
#[derive(clap::Args)]
struct ApkSourceArgs {
    /// The QuitLock APK file
    apk: Option<PathBuf>,
    /// Download the APK from the project's GitHub releases instead. For a
    /// private repository, set GH_TOKEN or GITHUB_TOKEN.
    #[arg(long, conflicts_with = "apk")]
    github: bool,
    /// With --github: this release tag instead of the latest release
    #[arg(long, value_name = "TAG")]
    tag: Option<String>,
    /// With --github: the repository, as owner/name [default: the QuitLock repository]
    #[arg(long, value_name = "OWNER/NAME")]
    repo: Option<String>,
}

impl ApkSourceArgs {
    /// Catch flags that make no sense together, before anything is done.
    fn check(&self) -> Result<(), AnyError> {
        // clap's `requires` does not work against a boolean flag, so check here.
        if !self.github && (self.tag.is_some() || self.repo.is_some()) {
            return Err("--tag and --repo go with --github".into());
        }
        Ok(())
    }

    /// Read the file or download the release.
    fn resolve(&self) -> Result<ApkSource, AnyError> {
        match (&self.apk, self.github) {
            (Some(path), _) => Ok(ApkSource {
                apk: std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?,
                label: format!("file {}", path.display()),
            }),
            (None, true) => fetch_from_github(
                self.repo
                    .as_deref()
                    .unwrap_or(quitlock_core::github::DEFAULT_REPO),
                self.tag.as_deref(),
            ),
            (None, false) => Err("give the QuitLock APK to install, or --github".into()),
        }
    }
}

#[derive(Subcommand)]
enum ConfigCommand {
    /// Write a config file with the default settings, to edit
    ///
    /// Domain lists apply inside Chrome only. An allowlist entry cannot
    /// unblock a domain that the DNS provider blocks.
    Init {
        /// File to write; must not exist
        #[arg(default_value = "quitlock.toml")]
        file: PathBuf,
    },
    /// Check a config file and show what it says
    Validate {
        /// Config file to check
        #[arg(default_value = "quitlock.toml")]
        file: PathBuf,
    },
    /// Change the phone's settings in your text editor
    ///
    /// Fetches the config the phone has and opens it in $VISUAL or $EDITOR
    /// (otherwise nano or vi, or Notepad on Windows). When you save and
    /// close, it shows what changed and sends it, as `config push` does.
    /// Nothing is sent if nothing changed.
    Edit {
        /// Name of your owner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// Send it unsigned, to approve on the phone with your phone PIN or password
        #[arg(long, conflicts_with = "key")]
        draft: bool,
    },
    /// Fetch the config the phone is using
    ///
    /// The phone is the source of truth; this recovers the config on a
    /// computer that has no copy of it.
    Pull {
        /// File to write (an existing one is replaced after asking). Printed if omitted.
        file: Option<PathBuf>,
    },
    /// Show what would change, sign it, and send it to the phone
    ///
    /// A change that only tightens applies at once. Anything else waits out
    /// the phone's delay and can be cancelled on the phone until then.
    /// Domain lists apply inside Chrome only; an allowlist entry cannot
    /// unblock a domain the DNS provider blocks.
    Push {
        /// Config file to send (see `quitlock config init` or `config pull`)
        file: PathBuf,
        /// Name of your owner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// Write the signed bundle to a file instead of sending it
        #[arg(long, value_name = "PATH", visible_alias = "out")]
        to_file: Option<PathBuf>,
        /// Send it unsigned, to approve on the phone with your phone PIN or password
        #[arg(long, conflicts_with = "key")]
        draft: bool,
    },
}

#[derive(Subcommand)]
enum ExitCommand {
    /// Sign and send an exit: after the phone's delay, QuitLock undoes all of
    /// its settings and stops being the device owner
    ///
    /// It can be cancelled on the phone until then. Lost your key? On the
    /// phone, tap "Pair a new key", run `quitlock enrol` with a new key,
    /// then this.
    Request {
        /// Name of your owner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// Write the signed bundle to a file instead of sending it
        #[arg(long, value_name = "PATH", visible_alias = "out")]
        to_file: Option<PathBuf>,
        /// Send it unsigned, to approve on the phone with your phone PIN or password
        #[arg(long, conflicts_with = "key")]
        draft: bool,
    },
}

#[derive(Subcommand)]
enum PartnerCommand {
    /// Owner: write an invite file for a partner who is not with the phone
    ///
    /// The partner runs `quitlock partner join <invite>` on it and sends you
    /// the reply, which you enrol with `quitlock partner accept`.
    Invite {
        /// Name of your owner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// File to write; must not exist [default: quitlock-invite-<time>.json]
        #[arg(long, value_name = "PATH")]
        out: Option<PathBuf>,
    },
    /// Partner: make your key and join, in person over USB or from an invite
    ///
    /// In person: the owner taps Add a partner on the phone, then "With your
    /// partner's computer, in person". Plug the phone into this computer,
    /// unlock it, and run this. The owner confirms on the phone that it
    /// shows the same fingerprint as this computer.
    ///
    /// Remotely: give the invite file the owner sent. This writes a reply file
    /// to send back.
    Join {
        /// The invite file from the owner (leave out when with the phone)
        invite: Option<PathBuf>,
        /// Name of your partner key; made if there is no key by that name
        #[arg(long, value_name = "NAME", default_value = "partner")]
        key: String,
        /// With an invite: the reply file to write [default: quitlock-partner-reply-<time>.qlb]
        #[arg(long, value_name = "PATH", requires = "invite")]
        out: Option<PathBuf>,
    },
    /// Owner: enrol a remote partner from the reply they sent
    Accept {
        /// The reply file from `quitlock partner join <invite>`
        reply: PathBuf,
        /// Name of your owner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
    },
    /// Partner, with the phone: approve the change waiting on it
    ///
    /// Plug the phone into this computer and unlock it. This shows
    /// the waiting change exactly, asks you to confirm, and sends your
    /// signature to the phone.
    Review {
        /// Name of your partner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
    },
    /// Partner, remotely: show what a bundle from the owner does and, if you approve, add your signature
    ///
    /// The owner sends you a bundle file; this shows exactly what it changes,
    /// asks you to confirm, and adds your signature to the file. Send the
    /// file back; the owner runs `quitlock send`. The phone still waits out
    /// its delay, and the change can be cancelled on the phone until then.
    Sign {
        /// Bundle file from the owner
        bundle: PathBuf,
        /// Name of your partner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// Write the signed bundle here instead of over the original file; must not exist
        #[arg(long, value_name = "PATH")]
        out: Option<PathBuf>,
    },
    /// Owner: remove the partner, back to solo mode
    ///
    /// Needs the partner's approval as well as yours, and waits out the
    /// phone's delay. It can be cancelled on the phone until then.
    Remove {
        /// Name of your owner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// Also write the signed bundle to this file
        #[arg(long, value_name = "PATH", visible_alias = "out")]
        to_file: Option<PathBuf>,
        /// Send it unsigned, to approve on the phone with your phone PIN or password
        #[arg(long, conflicts_with = "key")]
        draft: bool,
    },
}

#[derive(Subcommand)]
enum PhoneSecretCommand {
    /// Clear a forgotten phone PIN or password, so a new one can be set on the phone
    ///
    /// Signed by a key of that person: the owner's by default, or with
    /// --partner the partner's. For the next 10 minutes a new PIN or password
    /// can be set on the phone, so do this only while you are with the phone.
    Allow {
        /// For the partner's phone PIN or password, signed with the partner key
        #[arg(long)]
        partner: bool,
        /// Name of the key to sign with (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// Write the signed bundle to a file instead of sending it
        #[arg(long, value_name = "PATH", visible_alias = "out")]
        to_file: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum LogCommand {
    /// Fetch the phone's event log, check its hash chain and show it
    ///
    /// The log records changes to QuitLock (sessions, bundles, countdowns,
    /// configs, keys, self-check problems, suspended apps), never browsing
    /// or app use.
    Pull {
        /// Also save the raw log (one JSON entry per line) to this file; must not exist
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
        /// Show only the newest N entries [default: all]
        #[arg(long, value_name = "N")]
        last: Option<usize>,
    },
    /// Check the hash chain of a log saved with `log pull --out` and show it
    Verify {
        /// A log saved with `quitlock log pull --out`
        file: PathBuf,
    },
}

#[derive(Subcommand)]
enum KeyCommand {
    /// Create a new key, locked by a PIN or a password, and show its recovery phrase
    New {
        /// Name for the key, for example "owner"
        name: String,
    },
    /// Rebuild a key from its recovery phrase, under a new PIN or password
    Restore {
        /// Name to store it under
        name: String,
    },
    /// Show a key's recovery phrase again
    Phrase {
        /// Name of the key
        name: String,
    },
    /// List keys with their public keys and fingerprints
    List,
    /// Copy a key's encrypted file out, for backup or another computer
    Export {
        /// Name of the key
        name: String,
        /// File to write; must not exist
        file: PathBuf,
    },
    /// Copy an encrypted key file in. It keeps its PIN or password.
    Import {
        /// Name to store it under
        name: String,
        /// The encrypted key file, from `quitlock key export`
        file: PathBuf,
    },
    /// Enrol another owner key on the phone
    ///
    /// The new key can sign anything your key can, so this counts as
    /// loosening: it waits out the phone's delay, and in partner mode needs
    /// the partner's approval too. To add a partner, see `quitlock partner`.
    Add {
        /// The new owner key: a public key in hex, or the name of a key on this computer
        #[arg(long, value_name = "HEX|NAME", required_unless_present = "partner")]
        owner: Option<String>,
        /// No longer here: see `quitlock partner invite` and `quitlock partner join`
        #[arg(long, value_name = "HEX", hide = true)]
        partner: Option<String>,
        /// Name of your owner key to sign with (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// Write the signed bundle to a file instead of sending it
        #[arg(long, value_name = "PATH", visible_alias = "out")]
        to_file: Option<PathBuf>,
        /// Send it unsigned, to approve on the phone with your phone PIN or password
        #[arg(long, conflicts_with = "key")]
        draft: bool,
    },
    /// Remove an owner key from the phone
    ///
    /// Waits out the phone's delay; the last owner key cannot be removed. To
    /// remove the partner, use `quitlock partner remove`.
    Remove {
        /// The owner key to remove: a public key in hex, or the name of a key on this computer
        #[arg(long, value_name = "HEX|NAME", required_unless_present = "partner")]
        owner: Option<String>,
        /// No longer here: see `quitlock partner remove`
        #[arg(long, hide = true)]
        partner: bool,
        /// Name of your owner key to sign with (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// Write the signed bundle to a file instead of sending it
        #[arg(long, value_name = "PATH", visible_alias = "out")]
        to_file: Option<PathBuf>,
        /// Send it unsigned, to approve on the phone with your phone PIN or password
        #[arg(long, conflicts_with = "key")]
        draft: bool,
    },
}

type AnyError = Box<dyn std::error::Error>;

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

/// How many times a mistyped PIN or password may be typed.
const TRIES: usize = 3;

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
fn unlock(store: &KeyStore, name: &str) -> Result<ed25519_dalek::SigningKey, AnyError> {
    let scripted = std::env::var("QUITLOCK_PASSPHRASE").is_ok();
    let mut attempt = 0;
    loop {
        attempt += 1;
        let secret = passphrase(false)?;
        match ui::spin("Unlocking the key", || store.load(name, secret.as_bytes())) {
            Err(quitlock_core::keystore::Error::KeyFile(_, keyfile::Error::WrongPassphrase))
                if !scripted && attempt < TRIES =>
            {
                ui::warn("wrong PIN or password; try again")
            }
            other => return Ok(other?),
        }
    }
}

/// A key picked and unlocked, ready to sign.
struct Signer {
    entry: quitlock_core::keystore::Entry,
    key: ed25519_dalek::SigningKey,
}

/// Pick the key to sign with and unlock it, before any session is opened:
/// the phone ends a session after a few minutes, and a mistyped PIN or
/// password should not cost one.
fn unlocked(store: &KeyStore, name: Option<&str>) -> Result<Signer, AnyError> {
    let entry = pick_key(store, name)?;
    println!(
        "Signing with your key '{}'.",
        paint(Paint::Bold, &entry.name)
    );
    let key = unlock(store, &entry.name)?;
    Ok(Signer { entry, key })
}

/// Refuse a key name that is taken or unusable, before asking for anything.
fn name_is_free(store: &KeyStore, name: &str) -> Result<(), AnyError> {
    KeyStore::check_name(name)?;
    if store.list()?.iter().any(|e| e.name == name) {
        return Err(
            format!("there is already a key named '{name}' (see `quitlock key list`)").into(),
        );
    }
    Ok(())
}

/// Make a key called `name`: a new PIN or password, then the recovery phrase.
fn create_key(store: &KeyStore, name: &str) -> Result<quitlock_core::keystore::Entry, AnyError> {
    name_is_free(store, name)?;
    println!(
        "Choose a PIN or password for the key '{}'. A password of at least 10 characters",
        paint(Paint::Bold, name)
    );
    println!("is best; a PIN needs at least 8 digits.");
    let secret = new_secret()?;
    let key = keyfile::generate()?;
    let entry = ui::spin("Locking the key under your PIN or password", || {
        store.save(name, &key, secret.as_bytes(), KdfParams::DEFAULT)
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
fn restore_key(store: &KeyStore, name: &str) -> Result<quitlock_core::keystore::Entry, AnyError> {
    name_is_free(store, name)?;
    let words = match std::env::var("QUITLOCK_PHRASE") {
        Ok(words) => Zeroizing::new(words),
        Err(_) => Zeroizing::new(ui::secret(
            "Recovery phrase (24 words; not shown as you type): ",
        )?),
    };
    let key = phrase::key_from(&words)?;
    let public_key = key.verifying_key().to_bytes();
    ui::ok(format!(
        "The words check out: key with fingerprint {}.",
        paint(Paint::Bold, fingerprint(&public_key))
    ));
    if let Some(same) = store
        .list()?
        .into_iter()
        .find(|e| e.public_key == public_key)
    {
        ui::warn(format!(
            "this computer already has this key, as '{}'",
            same.name
        ));
    }
    println!("Choose a PIN or password for it on this computer.");
    let secret = new_secret()?;
    let entry = ui::spin("Locking the key under your PIN or password", || {
        store.save(name, &key, secret.as_bytes(), KdfParams::DEFAULT)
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
fn show_phrase(key: &ed25519_dalek::SigningKey, first: bool) -> Result<(), AnyError> {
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
    let mut random = [0u8; 3];
    loop {
        // Clear the screen and the scrollback, so the words are read from paper.
        print!("\x1b[H\x1b[2J\x1b[3J");
        println!("Check your copy: type the words at these positions from what you wrote down.");
        println!("{}", paint(Paint::Dim, "(Type skip to skip this check.)"));
        getrandom::fill(&mut random).map_err(|_| "could not get random bytes")?;
        let mut positions: Vec<usize> = Vec::new();
        for byte in random {
            let mut p = byte as usize % words.len();
            while positions.contains(&p) {
                p = (p + 1) % words.len();
            }
            positions.push(p);
        }
        positions.sort_unstable();
        let mut right = true;
        for p in positions {
            let answer = ui::ask(&format!("  Word {}:", p + 1))?;
            if answer.eq_ignore_ascii_case("skip") {
                ui::warn("skipped the check. Make sure the phrase you wrote down is right: `quitlock key phrase <name>` shows it again.");
                return Ok(());
            }
            right &= answer.eq_ignore_ascii_case(words[p]);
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

/// Which kind of phone lock a role has set (`pin`, `password`, `screen_lock`),
/// from a status answer. Only the kind: the phone never sends the PIN or
/// password itself, so this is safe to print.
fn phone_lock_kind(status: &Value, role: &str) -> Option<String> {
    match status.get("phone_secrets")?.get(role)? {
        Value::String(kind) => Some(kind.clone()),
        _ => None,
    }
}

const DAY_MS: u64 = 24 * 60 * 60 * 1000;
/// How long a bundle waiting for the partner's signature stays valid. The
/// partner needs time to answer; an approval cannot outlive this.
const PARTNER_DAYS: u64 = 7;

fn now_ms() -> Result<u64, AnyError> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64)
}

/// `20261115-1432`, for file names (UTC).
fn compact_time(unix_ms: u64) -> String {
    inspect::format_time(unix_ms)
        .trim_end_matches(" UTC")
        .replace(['-', ':'], "")
        .replace(' ', "-")
}

/// Reach the app. It answers at once, or the error says what to do.
fn connect(reach: &Reach) -> Result<Link, AnyError> {
    let link = link::connect(reach, &mut |w| ui::waiting(w.instruction()), &|| false)?;
    match link.session.hello.build.as_str() {
        "dev" => {
            ui::warn("this phone runs a DEV build of QuitLock. It can be removed instantly and is");
            eprintln!("         not for real use. Install the release build for that.");
        }
        "tester" => {
            ui::warn(
                "this phone runs a TESTER build of QuitLock. It works like a release, but its",
            );
            eprintln!(
                "         tester code removes it at once. Install the release build for real use."
            );
        }
        _ => {}
    }
    Ok(link)
}

/// Run `body` with the link, and always close it afterwards.
fn with_link<T>(
    link: Link,
    body: impl FnOnce(&mut Link) -> Result<T, AnyError>,
) -> Result<T, AnyError> {
    let mut link = link;
    let result = body(&mut link);
    link.finish();
    result
}

fn explain(code: &str) -> &'static str {
    match code {
        "malformed" => "the phone could not read it as a QuitLock bundle",
        "unsupported_version" | "unsupported_type" => "it was made for a different version of QuitLock",
        "missing_signature" => "it carries no signature",
        "unknown_key" => "it is signed by a key this phone does not have enrolled",
        "bad_signature" => "a signature on it is not valid",
        "wrong_device" => "it was made for a different phone",
        "expired" => "it has expired; create it again",
        "stale_sequence" => {
            "it is not newer than the last change this phone accepted: something else was sent after it was made. Make it again (and, in partner mode, have it approved again)"
        }
        "sequence_in_future" => "its date is more than a day ahead of the phone's clock; check this computer's clock",
        "wrong_state" => "the phone is not in a state where this is possible",
        "not_permitted" => {
            "this is not allowed in the phone's current mode (a re-pair while armed cannot loosen the config)"
        }
        "insufficient_signatures" => {
            "it lacks a signature it must carry: a partner key being added signs itself, and an enrolment is signed by an owner key it lists"
        }
        "approval_pending" => {
            "another change is already waiting on the phone for approval. Approve it or cancel it on the phone first"
        }
        "config_changed" => {
            "the phone's config has changed since this bundle was made; make it again (and, in partner mode, have it approved again)"
        }
        "invalid_config" => "the config in it is not valid",
        "pending_action_exists" => "another change is already counting down on the phone; cancel it or wait",
        "apk_mismatch" => "the APK does not match the signed update; it was damaged on the way",
        "apk_rejected" => {
            "the phone will not install this APK: it is signed by someone else, is a different app, or is an older version"
        }
        _ => "the phone gave a reason this tool does not know; update the tool",
    }
}

fn report(result: &BundleResult) -> Result<(), AnyError> {
    if !result.accepted() {
        return Err(format!(
            "the phone refused the bundle ({}): {}",
            result.code,
            explain(&result.code)
        )
        .into());
    }
    match (result.effect.as_deref(), result.deadline_ms) {
        (Some("delayed"), Some(deadline)) => {
            ui::ok(format!(
                "Accepted. It takes effect after the phone's delay, at about {}.",
                paint(Paint::Bold, inspect::format_time(deadline))
            ));
            println!("  It can be cancelled on the phone until then.");
        }
        (Some("delayed"), None) => ui::ok("Accepted. It takes effect after the phone's delay."),
        (Some("waiting"), _) => ui::ok(format!(
            "Received. It waits on the phone for approval by {}.",
            paint(Paint::Bold, roles(&result.needs))
        )),
        _ => ui::ok("Accepted and applied."),
    }
    Ok(())
}

/// `["owner","partner"]` as "the owner and the partner".
fn roles(list: &[String]) -> String {
    let names: Vec<&str> = list
        .iter()
        .map(|r| {
            if r == "partner" {
                "the partner"
            } else {
                "the owner"
            }
        })
        .collect();
    match names.as_slice() {
        [] => "nobody".to_string(),
        [one] => one.to_string(),
        many => many.join(" and "),
    }
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), AnyError> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, bytes))
        .map_err(|e| format!("{}: {e}", path.display()).into())
}

/// The config the phone reports. Unsigned, like everything read over a session.
fn pull_config(link: &mut Link) -> Result<quitlock_core::config::Config, AnyError> {
    Ok(pull_config_raw(link)?.1)
}

/// The config the phone reports, also exactly as sent: a config bundle names
/// it in `replaces`, and the phone compares that by value.
fn pull_config_raw(link: &mut Link) -> Result<(Value, quitlock_core::config::Config), AnyError> {
    let answer = link.session.request("config")?;
    let Some(config) = answer.get("config") else {
        return Err("this phone has no config yet; enrol it first with `quitlock enrol`".into());
    };
    let parsed = quitlock_core::config::Config::from_value(config)
        .map_err(|e| format!("the phone reported a config this tool cannot read: {e}"))?;
    Ok((config.clone(), parsed))
}

/// The keys the phone has enrolled, from its status: owner keys and the partner key.
/// Enrolled owner keys and, in partner mode, the partner key.
type EnrolledKeys = (Vec<[u8; 32]>, Option<[u8; 32]>);

fn enrolled_keys(link: &mut Link) -> Result<EnrolledKeys, AnyError> {
    let status = link.session.request("status")?;
    let key = |value: &Value| -> Option<[u8; 32]> {
        match value {
            Value::String(text) => hex::decode(text).ok()?.try_into().ok(),
            _ => None,
        }
    };
    let Some(Value::Array(owners)) = status.get("owner_keys") else {
        return Err(
            "the phone does not report its keys; update QuitLock on the phone first".into(),
        );
    };
    let owners = owners
        .iter()
        .map(|v| key(v).ok_or("the phone reported a malformed key"))
        .collect::<Result<Vec<_>, _>>()?;
    let partner = match status.get("partner_key") {
        None => None,
        Some(v) => Some(key(v).ok_or("the phone reported a malformed partner key")?),
    };
    Ok((owners, partner))
}

/// The keys on this computer, labelled for display.
fn local_keys(store: &KeyStore) -> Result<Vec<KnownKey>, AnyError> {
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
fn public_key_of(store: &KeyStore, text: &str) -> Result<[u8; 32], AnyError> {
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

/// The key to sign with, unlocked, or none for a draft.
fn signer(store: &KeyStore, name: Option<&str>, draft: bool) -> Result<Option<Signer>, AnyError> {
    if draft {
        Ok(None)
    } else {
        unlocked(store, name).map(Some)
    }
}

/// The key to use: the one named, the only one there is, or, on a terminal, the one chosen.
fn pick_key(
    store: &KeyStore,
    name: Option<&str>,
) -> Result<quitlock_core::keystore::Entry, AnyError> {
    let mut keys = store.list()?;
    match name {
        Some(name) => keys
            .into_iter()
            .find(|e| e.name == name)
            .ok_or_else(|| format!("no key named '{name}' (see `quitlock key list`)").into()),
        None if keys.len() == 1 => Ok(keys.remove(0)),
        None if keys.is_empty() => Err(
            "there are no keys on this computer. Create one with `quitlock key new <name>`, or run `quitlock setup`"
                .into(),
        ),
        None if ui::interactive() => {
            let labels: Vec<String> = keys
                .iter()
                .map(|e| format!("{:<16} {}", e.name, fingerprint(&e.public_key)))
                .collect();
            let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
            let i = ui::choose("Which of your keys?", &labels, None)?;
            Ok(keys.remove(i))
        }
        None => Err(format!(
            "there is more than one key on this computer ({}); say which with --key <name>",
            keys.iter().map(|e| e.name.as_str()).collect::<Vec<_>>().join(", ")
        )
        .into()),
    }
}

fn device_id_of(link: &Link) -> Result<[u8; bundle::DEVICE_ID_LEN], AnyError> {
    let mut device_id = [0u8; bundle::DEVICE_ID_LEN];
    hex::decode_to_slice(&link.session.hello.device_id, &mut device_id)
        .map_err(|_| "the phone reported a malformed device ID")?;
    Ok(device_id)
}

/// What a command signs.
struct Outgoing<'a> {
    bundle_type: BundleType,
    body: Value,
    /// For an update: the APK, sent after the bundle.
    apk: Option<&'a [u8]>,
    /// The phone is in partner mode and this action needs the partner's
    /// approval: it waits on the phone, and a file is also written for a
    /// partner who approves remotely.
    needs_partner: bool,
    /// Loosening: ask "Send it?" first (unless --yes, or no one is there to answer).
    ask_first: bool,
}

/// Set by --yes.
static ASSUME_YES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A last "are you sure" before a loosening change. Ok(false): the user said no.
fn go_ahead() -> Result<bool, AnyError> {
    if ASSUME_YES.load(std::sync::atomic::Ordering::Relaxed) || !ui::interactive() {
        return Ok(true);
    }
    Ok(ui::yes_no("Send it?", false)?)
}

/// Sign `outgoing` for the connected phone with `signer` (or, for a draft,
/// with nothing), then send it. With `to_file` and no partner needed, only
/// write the file, for importing on the phone. When the partner must
/// approve, it is sent and also written to a file (docs/src/guide/partner.md).
fn sign_and_deliver(
    link: &mut Link,
    signer: Option<&Signer>,
    outgoing: Outgoing,
    to_file: Option<&Path>,
) -> Result<Option<BundleResult>, AnyError> {
    let Outgoing {
        bundle_type,
        body,
        apk,
        needs_partner,
        ask_first,
    } = outgoing;
    let draft = signer.is_none();
    let status = link.session.request("status")?;
    if draft && phone_lock_kind(&status, "owner").is_none() {
        return Err("a draft is approved on the phone with your phone PIN or password, and this phone has none. Set one on the phone under People, or sign with your key instead (leave out --draft).".into());
    }
    if ask_first && !go_ahead()? {
        return Err("stopped; nothing was sent".into());
    }
    let created = now_ms()?;
    let lasts_long = needs_partner || draft;
    let payload = Payload {
        bundle_type,
        device_id: device_id_of(link)?,
        seq: created,
        expires: created
            + if lasts_long {
                PARTNER_DAYS * DAY_MS
            } else {
                DAY_MS
            },
        body,
    };
    let mut envelope = Envelope::new(payload.encode()?);
    match signer {
        Some(signer) => envelope.sign(&signer.key),
        None => println!("Sending it as a draft, with no signature, to approve on the phone."),
    }
    let bytes = envelope.encode();
    let with_apk = || match apk {
        Some(apk) => [bytes.as_slice(), apk].concat(),
        None => bytes.clone(),
    };

    if let (Some(path), false) = (to_file, needs_partner) {
        write_new(path, &with_apk())?;
        ui::ok(format!(
            "Wrote the bundle to {}. It expires in {}.",
            path.display(),
            if lasts_long { "7 days" } else { "24 hours" }
        ));
        println!("  Copy it to the phone and use Import bundle from file in QuitLock.");
        return Ok(None);
    }
    // For a partner who approves remotely.
    let file = match (needs_partner && !draft, to_file) {
        (false, _) => None,
        (true, Some(path)) => Some(path.to_path_buf()),
        (true, None) => Some(PathBuf::from(format!(
            "quitlock-{}-{}.qlb",
            bundle_type.as_str().replace('_', "-"),
            compact_time(created)
        ))),
    };
    if let Some(path) = &file {
        write_new(path, &with_apk())?;
    }
    if let Some(apk) = apk {
        ui::waiting(format!("Sending {} bytes...", apk.len()));
    }
    let result = link.session.send_bundle(&bytes, apk)?;
    if let (Some(path), false) = (&file, result.accepted()) {
        ui::info(format!(
            "The file {} is still good: once the phone takes it, your partner can approve it.",
            path.display()
        ));
    }
    report(&result)?;
    if result.effect.as_deref() == Some("waiting") {
        how_to_approve(&status, &result.needs, file.as_deref());
    }
    Ok(Some(result))
}

/// Say how each missing approval can be given (docs/src/design/authorisation.md).
fn how_to_approve(status: &Value, needs: &[String], file: Option<&Path>) {
    println!();
    ui::heading("Approving it");
    if needs.iter().any(|r| r == "owner") {
        println!(
            "  You: on the phone, open QuitLock and, under Waiting for approval, tap Approve as"
        );
        println!("  the owner and type your phone PIN or password.");
    }
    if needs.iter().any(|r| r == "partner") {
        println!("  Your partner, in one of these ways:");
        if phone_lock_kind(status, "partner").is_some() {
            println!("  • On the phone: they tap Approve as the partner and type their phone PIN or password.");
        }
        if status.get("partner_key").is_some() {
            println!("  • In person: plug the phone into their computer, unlock it, and they run");
            println!("      quitlock partner review");
            if let Some(path) = file {
                let file = path.display();
                println!("  • Remotely: send them {file}. It holds no secrets. They run");
                println!("      quitlock partner sign {file}");
                println!("    and send it back; then you run  quitlock send {file}");
            }
        }
    }
    println!(
        "  {}",
        paint(Paint::Dim, format!("It expires in {PARTNER_DAYS} days. Until it is approved nothing changes, and it can be\n  cancelled on the phone."))
    );
}

/// Where an update's APK came from, for display.
struct ApkSource {
    apk: Vec<u8>,
    label: String,
}

fn fetch_from_github(repo: &str, tag: Option<&str>) -> Result<ApkSource, AnyError> {
    use quitlock_core::github::{checksum_for, Client};
    let token = std::env::var("GH_TOKEN")
        .ok()
        .or_else(|| std::env::var("GITHUB_TOKEN").ok());
    let client = Client::new(repo, token)?;
    ui::waiting(format!(
        "Asking GitHub for {} of {repo}...",
        tag.map_or("the latest release".to_string(), |t| format!("release {t}"))
    ));
    let release = client.release(tag)?;
    if release.prerelease {
        ui::warn(format!("{} is marked as a pre-release.", release.tag));
    }
    ui::waiting(format!(
        "Downloading {} ({} bytes)...",
        release.apk.name, release.apk.size
    ));
    let sums = client.download(&release.sums)?;
    let apk = client.download(&release.apk)?;
    let listed =
        checksum_for(&String::from_utf8_lossy(&sums), &release.apk.name).ok_or_else(|| {
            format!(
                "SHA256SUMS in release {} does not list {}",
                release.tag, release.apk.name
            )
        })?;
    let got: [u8; 32] = sha2::Sha256::digest(&apk).into();
    if got != listed {
        return Err(format!(
            "the downloaded {} does not match SHA256SUMS; it was damaged on the way. Try again.",
            release.apk.name
        )
        .into());
    }
    ui::ok(format!(
        "{} matches the release's SHA256SUMS.",
        release.apk.name
    ));
    Ok(ApkSource {
        apk,
        label: format!(
            "GitHub release {} of {repo}{}, file {}",
            release.tag,
            if release.published_at.is_empty() {
                String::new()
            } else {
                format!(" (published {})", release.published_at)
            },
            release.apk.name
        ),
    })
}

fn text_of<'a>(value: &'a Value, key: &str) -> &'a str {
    match value.get(key) {
        Some(Value::String(s)) => s,
        _ => "(not reported)",
    }
}

fn status(link: &mut Link, store: &KeyStore) -> Result<(), AnyError> {
    let status = link.session.request("status")?;
    let hello = link.session.hello.clone();
    let state = text_of(&status, "state");
    println!();
    println!("  {}", ui::state(state));
    println!();
    let mode = text_of(&status, "mode");
    ui::field(
        "Mode",
        match mode {
            "partner" => format!(
                "partner {}",
                paint(Paint::Dim, "(loosening needs both of you)")
            ),
            "none" => "no keys yet".to_string(),
            other => other.to_string(),
        },
    );
    if mode != "none" {
        if let Ok((owners, partner)) = enrolled_keys(link) {
            let local = local_keys(store)?;
            let whose = |k: &[u8; 32]| match local.iter().find(|l| &l.public_key == k) {
                Some(l) => format!("{} {}", short_id(k), paint(Paint::Green, &l.label)),
                None => short_id(k),
            };
            for (i, key) in owners.iter().enumerate() {
                ui::field(if i == 0 { "Owner keys" } else { "" }, whose(key));
            }
            if let Some(key) = partner {
                ui::field("Partner key", whose(&key));
            }
        }
        let lock_name = |kind: Option<String>| match kind.as_deref() {
            None => paint(Paint::Dim, "none"),
            Some("pin") => "PIN".to_string(),
            Some("password") => "password".to_string(),
            Some("screen_lock") => "the phone's screen lock".to_string(),
            Some(other) => other.to_string(),
        };
        let owner_lock = lock_name(phone_lock_kind(&status, "owner"));
        ui::field(
            "Phone PINs",
            if mode == "partner" {
                format!(
                    "owner: {owner_lock}; partner: {}",
                    lock_name(phone_lock_kind(&status, "partner"))
                )
            } else {
                format!("owner: {owner_lock}")
            },
        );
    }
    if status.get("dns_host").is_some() {
        ui::field("Delay", text_of(&status, "delay_tier").replace('_', " "));
        ui::field("DNS filter", text_of(&status, "dns_host"));
    } else {
        ui::field(
            "Settings",
            paint(
                Paint::Yellow,
                "none on the phone yet; run `quitlock setup` (or `quitlock enrol --config <file>`)",
            ),
        );
    }
    ui::field(
        "Device ID",
        if hello.device_id.is_empty() {
            "(not enrolled)"
        } else {
            &hello.device_id
        },
    );
    ui::field(
        "App",
        format!("{} ({} build)", hello.app_version, hello.build),
    );
    let check = match status.get("self_check") {
        _ if state != "armed" => paint(Paint::Dim, "nothing is enforced (not armed)"),
        Some(Value::Array(problems)) if problems.is_empty() => {
            paint(Paint::Green, "✓ all policies in place")
        }
        Some(Value::Array(problems)) => {
            let mut text = paint(Paint::Red, "⚠ problems found");
            for problem in problems {
                if let Value::String(p) = problem {
                    text.push_str(&format!("\n                - {p}"));
                }
            }
            text
        }
        _ => "(not reported)".to_string(),
    };
    ui::field("Self-check", check);
    match status.get("pending") {
        None => ui::field("Pending", paint(Paint::Dim, "nothing")),
        Some(pending) => {
            let when = match pending.get("deadline") {
                Some(Value::Int(deadline)) => inspect::format_time(*deadline),
                _ => "(not reported)".to_string(),
            };
            let left = match pending.get("remaining_ms") {
                Some(Value::Int(ms)) => format!(" ({} left)", eventlog::duration(*ms)),
                _ => String::new(),
            };
            ui::field(
                "Pending",
                paint(
                    Paint::Magenta,
                    eventlog::pending_kind(text_of(pending, "kind")),
                ),
            );
            ui::field("", format!("takes effect at about {when}{left}"));
            ui::field(
                "",
                paint(Paint::Dim, "It can be cancelled on the phone until then."),
            );
        }
    }
    if let Some(waiting) = status.get("waiting") {
        let what = match text_of(waiting, "type") {
            "config" => "a config change",
            "update" => "an app update",
            "key_add" => "a new key",
            "key_remove" => "removing an owner key",
            "partner_remove" => "removing the partner",
            "phone_secret_allow" => "a phone PIN or password reset",
            "exit" => "removing QuitLock",
            other => other,
        };
        ui::field("Waiting", paint(Paint::Magenta, what));
        ui::field(
            "",
            format!(
                "approved by {}; still needs {}",
                roles(&quitlock_core::session::strings(waiting, "approved")),
                roles(&quitlock_core::session::strings(waiting, "needs"))
            ),
        );
        if let Some(Value::Int(expires)) = waiting.get("expires") {
            ui::field(
                "",
                format!("expires at about {}", inspect::format_time(*expires)),
            );
        }
    }
    if hello.pairing {
        println!();
        ui::info("The phone is waiting to pair a new key: run `quitlock enrol`.");
    }
    if hello.partner_ready {
        println!();
        ui::info("The phone is waiting for a partner key: the partner runs `quitlock partner join` with the phone plugged into their computer.");
    }
    println!();
    Ok(())
}

fn enrol(
    reach: &Reach,
    store: &KeyStore,
    key: Option<&str>,
    partner: Option<&str>,
    to_file: Option<PathBuf>,
    config: Option<quitlock_core::config::Config>,
) -> Result<(), AnyError> {
    let owner = pick_key(store, key)?;
    let partner_key = match partner {
        None => None,
        Some(hex_text) => {
            let bytes: [u8; 32] = hex::decode(hex_text)
                .ok()
                .and_then(|b| b.try_into().ok())
                .ok_or("--partner must be a public key of 64 hex characters")?;
            if bytes == owner.public_key {
                return Err("the partner key must be a different key from the owner key".into());
            }
            Some(bytes)
        }
    };
    // Settings given on purpose may also go to a phone that is already
    // enrolled, as a config change; the recommended ones never replace those.
    let chosen = config.is_some();
    let config = config.unwrap_or_else(quitlock_core::config::Config::default_config);
    println!(
        "Enrolling with your key '{}'.",
        paint(Paint::Bold, &owner.name)
    );
    let signing_key = unlock(store, &owner.name)?;

    let make = |device_id: [u8; bundle::DEVICE_ID_LEN],
                config: &quitlock_core::config::Config|
     -> Result<Vec<u8>, AnyError> {
        let mut body = vec![
            ("device_id", Value::string(hex::encode(device_id))),
            (
                "owner_keys",
                Value::strings([hex::encode(owner.public_key)]),
            ),
            ("config", config.to_value()),
        ];
        if let Some(partner_key) = partner_key {
            body.push(("partner_key", Value::string(hex::encode(partner_key))));
        }
        let created = now_ms()?;
        let payload = Payload {
            bundle_type: BundleType::Enrol,
            device_id,
            seq: created,
            expires: created + DAY_MS,
            body: Value::object(body),
        };
        let mut envelope = Envelope::new(payload.encode()?);
        envelope.sign(&signing_key);
        Ok(envelope.encode())
    };
    let explain = |re_pair: bool, armed: bool| {
        if re_pair {
            ui::heading("Pair a new key");
            println!(
                "Your key '{}' replaces every key on the phone. The phone keeps its config.",
                paint(Paint::Bold, &owner.name)
            );
        } else {
            ui::heading("Enrol");
            println!(
                "This enrols your key '{}' as the owner key, with this config:",
                paint(Paint::Bold, &owner.name)
            );
            show_config(&config);
        }
        match partner_key {
            Some(_) => println!(
                "It also enrols a partner key: loosening changes will then need both signatures."
            ),
            None => println!("Solo mode: no partner key."),
        }
        if armed {
            println!("The phone stays armed; protection does not change.");
        } else {
            println!("Nothing is enforced until you arm QuitLock on the phone.");
        }
    };

    if let Some(path) = to_file {
        explain(false, false);
        let mut device_id = [0u8; bundle::DEVICE_ID_LEN];
        getrandom::fill(&mut device_id).map_err(|_| "could not get random bytes")?;
        write_new(&path, &make(device_id, &config)?)?;
        ui::ok(format!("Wrote the signed bundle to {}.", path.display()));
        println!("  Copy it to the phone and use Import bundle from file in QuitLock. It expires in 24 hours.");
        return Ok(());
    }

    let (armed, re_pair) = with_link(connect(reach)?, |link| {
        let hello = link.session.hello.clone();
        if hello.state == "not_owner" {
            return Err("QuitLock is installed on the phone but is not the device owner yet. Finish setting it up with `quitlock provision` (or `quitlock setup`).".into());
        }
        if hello.mode != "none" && !hello.pairing {
            let (owners, _) = enrolled_keys(link)?;
            if !owners.contains(&owner.public_key) {
                return Err(format!("this phone already has keys enrolled, and your key '{}' is not one of them. To replace them (for example, a lost key), tap \"Pair a new key\" on the phone first.", owner.name).into());
            }
            if !chosen {
                return Err("your key is already enrolled on this phone. To change its settings, use `quitlock config push <file>` (or `quitlock enrol --config <file>`).".into());
            }
            ui::info(format!(
                "Your key '{}' is already enrolled on this phone, so the settings go as a config change.",
                owner.name
            ));
            let signer = Signer {
                entry: owner.clone(),
                key: signing_key.clone(),
            };
            push_config(link, Some(&signer), &config, None)?;
            return Ok((hello.state == "armed", false));
        }
        let re_pair = hello.pairing;
        let armed = hello.state == "armed";
        // A re-pair keeps the phone's config: while armed, a different one that
        // loosens would be refused, since the new keys must not skip the delay.
        let config = if re_pair {
            pull_config(link)?
        } else {
            config.clone()
        };
        let mut device_id = [0u8; bundle::DEVICE_ID_LEN];
        if hello.device_id.is_empty() {
            getrandom::fill(&mut device_id).map_err(|_| "could not get random bytes")?;
        } else {
            hex::decode_to_slice(&hello.device_id, &mut device_id)
                .map_err(|_| "the phone reported a malformed device ID")?;
        }
        explain(re_pair, armed);
        report(&link.session.send_bundle(&make(device_id, &config)?, None)?)?;
        // Read the settings back: proof that the phone has what was chosen.
        confirm_config(link, &config)?;
        Ok((armed, re_pair))
    })?;
    if !armed && !re_pair {
        ui::info("Next: on the phone, open QuitLock and tap Arm when you are ready.");
    }
    Ok(())
}

/// Check from this computer that the DNS filter host answers DNS over TLS,
/// and say so. The phone checks only when it switches to the host: when
/// arming, which then fails, or on an armed phone, which then has no DNS.
/// False when it did not answer.
pub(crate) fn check_dns_host(host: &str) -> bool {
    match ui::spin(&format!("Checking the DNS filter {host}"), || {
        quitlock_core::dnscheck::check(host)
    }) {
        Ok(()) => {
            ui::ok(format!("The DNS filter {host} answers."));
            true
        }
        Err(why) => {
            ui::warn(format!("the DNS filter {host} does not answer: {why}."));
            eprintln!(
                "         The phone would refuse to arm with it, and an armed phone would have no"
            );
            eprintln!(
                "         working internet. Check the name. (If this computer blocks port 853, the"
            );
            eprintln!("         phone may still reach it.)");
            false
        }
    }
}

/// A config file, read and checked.
fn read_config(file: &Path) -> Result<quitlock_core::config::Config, AnyError> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(quitlock_core::config::Config::from_toml(&text)
        .map_err(|e| format!("{}: {e}", file.display()))?)
}

fn config_validate(file: &Path) -> Result<(), AnyError> {
    let config = read_config(file)?;
    ui::ok(format!("{} is a valid config.", file.display()));
    show_config(&config);
    ui::warn_needed(&config);
    check_dns_host(&config.dns_host);
    Ok(())
}

/// A config in a few lines.
fn config_rows(config: &quitlock_core::config::Config) -> Vec<String> {
    let mut rows = Vec::new();
    rows.push(ui::row("DNS filter", &config.dns_host));
    rows.push(ui::row("Delay", config.delay_text()));
    rows.push(ui::row("Installs", config.policy_name()));
    rows.push(ui::row(
        "App lists",
        format!(
            "{} blocked, {} allowed, {} allowed browsers, {} trusted installers",
            config.app_blocklist.len(),
            config.app_allowlist.len(),
            config.browser_allowlist.len(),
            config.trusted_installers.len()
        ),
    ));
    let flag = |on: bool| {
        if on {
            paint(Paint::Green, "on")
        } else {
            paint(Paint::Yellow, "OFF")
        }
    };
    rows.push(ui::row(
        "Chrome",
        format!(
            "SafeSearch {}, incognito blocking {}, {} blocked URLs, {} allowed URLs",
            flag(config.force_safesearch),
            flag(config.disable_incognito),
            config.url_blocklist.len(),
            config.url_allowlist.len()
        ),
    ));
    rows
}

fn show_config(config: &quitlock_core::config::Config) {
    for row in config_rows(config) {
        println!("  {row}");
    }
    println!(
        "{}",
        paint(
            Paint::Dim,
            "Domain lists apply inside Chrome only, and an allowlist entry cannot unblock a\ndomain that the DNS provider blocks."
        )
    );
}

fn config_push(
    reach: &Reach,
    store: &KeyStore,
    file: &Path,
    key: Option<&str>,
    to_file: Option<PathBuf>,
    draft: bool,
) -> Result<(), AnyError> {
    let proposed = read_config(file)?;
    ui::warn_needed(&proposed);
    let owner = signer(store, key, draft)?;

    // The diff needs the phone's current config, so a session comes first.
    with_link(connect(reach)?, |link| {
        push_config(link, owner.as_ref(), &proposed, to_file.as_deref())?;
        Ok(())
    })
}

/// `quitlock config edit`: pull, edit in the user's editor, push.
fn config_edit(
    reach: &Reach,
    store: &KeyStore,
    key: Option<&str>,
    draft: bool,
) -> Result<(), AnyError> {
    if !ui::interactive() {
        return Err("`quitlock config edit` opens an editor, so it needs a terminal. Use `config pull` and `config push` instead.".into());
    }
    let owner = signer(store, key, draft)?;
    let current = with_link(connect(reach)?, pull_config)?;
    if !current.unknown_keys.is_empty() {
        return Err(format!(
            "the phone's config has settings this tool does not know ({}); editing it here would drop them. Update the CLI.",
            current.unknown_keys.join(", ")
        )
        .into());
    }

    let mut nonce = [0u8; 4];
    getrandom::fill(&mut nonce)?;
    let path = std::env::temp_dir().join(format!("quitlock-config-{}.toml", hex::encode(nonce)));
    write_new(&path, current.to_toml().as_bytes())?;
    let kept = |path: &Path| -> AnyError {
        format!(
            "not sent. Your edit is kept in {}; send it with `quitlock config push {}`",
            path.display(),
            path.display()
        )
        .into()
    };
    let proposed = loop {
        open_editor(&path)?;
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        match quitlock_core::config::Config::from_toml(&text) {
            Ok(config) => break config,
            Err(e) => {
                ui::error(format!("that is not a valid config: {e}"));
                if !ui::yes_no("Edit it again?", true)? {
                    return Err(kept(&path));
                }
            }
        }
    };
    if proposed == current {
        let _ = std::fs::remove_file(&path);
        ui::ok("Nothing changed, so nothing was sent.");
        return Ok(());
    }
    ui::warn_needed(&proposed);
    match with_link(connect(reach)?, |link| {
        push_config(link, owner.as_ref(), &proposed, None)
    }) {
        Ok(()) => {
            let _ = std::fs::remove_file(&path);
            Ok(())
        }
        Err(e) => {
            ui::error(e.to_string());
            Err(kept(&path))
        }
    }
}

/// Open `path` in the user's editor and wait for it to close.
fn open_editor(path: &Path) -> Result<(), AnyError> {
    use std::process::Command;
    let chosen = ["VISUAL", "EDITOR"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|v| !v.trim().is_empty());
    let mut tries: Vec<Command> = Vec::new();
    match chosen {
        // It may carry arguments ("code --wait"), so it goes through the shell.
        Some(editor) if cfg!(windows) => {
            let mut c = Command::new("cmd");
            c.arg("/C").arg(format!("{editor} \"{}\"", path.display()));
            tries.push(c);
        }
        Some(editor) => {
            let mut c = Command::new("sh");
            c.arg("-c")
                .arg(format!("{editor} \"$1\""))
                .arg("sh")
                .arg(path);
            tries.push(c);
        }
        None if cfg!(windows) => {
            let mut c = Command::new("notepad");
            c.arg(path);
            tries.push(c);
        }
        None => {
            for program in ["nano", "vi"] {
                let mut c = Command::new(program);
                c.arg(path);
                tries.push(c);
            }
        }
    }
    for mut command in tries {
        match command.status() {
            Ok(status) if status.success() => return Ok(()),
            Ok(status) => {
                return Err(format!("the editor stopped with {status}; nothing was sent").into())
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("could not start an editor: {e}").into()),
        }
    }
    Err("no editor found. Set EDITOR (for example `export EDITOR=nano`) and run this again.".into())
}

/// Show what changes from the phone's config to `proposed`, then sign and
/// send it. When it applies at once, read it back to confirm it.
fn push_config(
    link: &mut Link,
    owner: Option<&Signer>,
    proposed: &quitlock_core::config::Config,
    to_file: Option<&Path>,
) -> Result<(), AnyError> {
    let (current_raw, current) = pull_config_raw(link)?;
    let hello = link.session.hello.clone();
    let changes = quitlock_core::config::diff(&current, proposed);
    if changes.is_empty() {
        ui::ok("The phone already has exactly these settings. Nothing to send.");
        return Ok(());
    }
    let tightening = changes.iter().all(|c| c.tightening);
    ui::heading("Changes to the phone's config");
    for change in &changes {
        println!("  {}  {}", ui::change_tag(change.tightening), change.text);
    }
    let armed = hello.state == "armed";
    // Unarmed, arming will switch to the host; armed, a new host is switched to at once.
    if (!armed || proposed.dns_host != current.dns_host) && !check_dns_host(&proposed.dns_host) {
        let send = ui::interactive() && ui::yes_no("Send it anyway?", false)?;
        if !send {
            return Err("not sent: fix the DNS filter host first".into());
        }
    }
    if !armed {
        ui::info(
            "The phone is not armed, so nothing is enforced yet and this applies as soon as the phone accepts it.",
        );
    } else if tightening {
        ui::info("Every change tightens, so this applies at once.");
    } else {
        ui::info(format!(
            "At least one change loosens, so the whole change waits out the phone's delay: {}.",
            paint(Paint::Yellow, current.delay_text())
        ));
        println!("  It can be cancelled on the phone until then.");
    }
    // Naming the config it replaces lets a partner see exactly this diff,
    // and the phone refuses the bundle once its config has moved on.
    let result = sign_and_deliver(
        link,
        owner,
        Outgoing {
            bundle_type: BundleType::Config,
            body: Value::object([("config", proposed.to_value()), ("replaces", current_raw)]),
            apk: None,
            needs_partner: !tightening && hello.mode == "partner",
            ask_first: armed && !tightening,
        },
        to_file,
    )?;
    if let Some(result) = result {
        if !matches!(result.effect.as_deref(), Some("delayed" | "waiting")) {
            confirm_config(link, proposed)?;
        }
    }
    Ok(())
}

/// Read the phone's settings back and check they are `expected`.
fn confirm_config(
    link: &mut Link,
    expected: &quitlock_core::config::Config,
) -> Result<(), AnyError> {
    let on_phone = pull_config(link)?;
    if &on_phone != expected {
        return Err("the phone accepted the settings, but reports different ones when asked. Run `quitlock config pull` to see what it has.".into());
    }
    ui::ok("Checked: the phone reports exactly these settings.");
    Ok(())
}

fn exit_request(
    reach: &Reach,
    store: &KeyStore,
    key: Option<&str>,
    to_file: Option<PathBuf>,
    draft: bool,
) -> Result<(), AnyError> {
    let owner = signer(store, key, draft)?;
    with_link(connect(reach)?, |link| {
        let hello = link.session.hello.clone();
        if hello.state == "not_owner" || hello.mode == "none" {
            return Err("this phone has no keys enrolled; there is nothing to sign an exit for. If it is not armed, use Remove now on the phone.".into());
        }
        ui::heading("Exit");
        println!("QuitLock will undo all of its settings and stop being the device owner.");
        if hello.state == "armed" {
            let current = pull_config(link)?;
            ui::info(format!(
                "The phone is armed, so this waits out its delay: {}.",
                paint(Paint::Yellow, current.delay_text())
            ));
            println!(
                "  It can be cancelled on the phone until then, and protection stays on meanwhile."
            );
        } else {
            ui::info("The phone is not armed, so this happens at once.");
        }
        sign_and_deliver(
            link,
            owner.as_ref(),
            Outgoing {
                bundle_type: BundleType::Exit,
                body: Value::object::<String>([]),
                apk: None,
                needs_partner: hello.mode == "partner",
                ask_first: true,
            },
            to_file.as_deref(),
        )?;
        Ok(())
    })
}

/// What a key change does to the phone, for `key add`, `key remove` and `partner remove`.
enum KeyChange {
    AddOwner(String),
    RemoveOwner(String),
    RemovePartner,
}

fn key_change(
    reach: &Reach,
    store: &KeyStore,
    change: KeyChange,
    key: Option<&str>,
    to_file: Option<PathBuf>,
    draft: bool,
) -> Result<(), AnyError> {
    let owner = signer(store, key, draft)?;
    let given = match &change {
        KeyChange::AddOwner(text) | KeyChange::RemoveOwner(text) => {
            Some(public_key_of(store, text)?)
        }
        KeyChange::RemovePartner => None,
    };
    let local = local_keys(store)?;
    let whose = |k: &[u8; 32]| {
        let id = short_id(k);
        match local.iter().find(|l| &l.public_key == k) {
            Some(l) => format!("{id} ({})", l.label),
            None => id,
        }
    };

    with_link(connect(reach)?, |link| {
        let hello = link.session.hello.clone();
        if hello.state == "not_owner" || hello.mode == "none" {
            return Err(
                "this phone has no keys enrolled yet; enrol it first with `quitlock enrol`".into(),
            );
        }
        let (owners, partner) = enrolled_keys(link)?;
        let armed = hello.state == "armed";
        let partnered = hello.mode == "partner";
        let enrolled = |k: &[u8; 32]| owners.contains(k) || partner.as_ref() == Some(k);
        let mut delay = || -> Result<String, AnyError> { Ok(pull_config(link)?.delay_text()) };

        let (bundle_type, body) = match change {
            KeyChange::AddOwner(_) => {
                let key = given.expect("parsed above");
                if enrolled(&key) {
                    return Err("that key is already enrolled on the phone".into());
                }
                ui::heading("Add an owner key");
                ui::field("New key", whose(&key));
                println!("The new key can sign anything your key can.");
                if armed {
                    ui::info(format!(
                        "That counts as loosening, so it waits out the phone's delay: {}.",
                        paint(Paint::Yellow, delay()?)
                    ));
                }
                (BundleType::KeyAdd, key_body(&key, "owner"))
            }
            KeyChange::RemoveOwner(_) => {
                let key = given.expect("parsed above");
                if !owners.contains(&key) {
                    return Err("that key is not an owner key on this phone".into());
                }
                if owners.len() == 1 {
                    return Err("that is the phone's only owner key, which cannot be removed. To move to a new key, tap \"Pair a new key\" on the phone.".into());
                }
                ui::heading("Remove an owner key");
                ui::field("Key", whose(&key));
                println!("That key will no longer be able to sign anything for this phone.");
                if armed {
                    ui::info(format!(
                        "It waits out the phone's delay: {}.",
                        paint(Paint::Yellow, delay()?)
                    ));
                    println!("  It can be cancelled on the phone until then.");
                }
                (BundleType::KeyRemove, key_body(&key, "owner"))
            }
            KeyChange::RemovePartner => {
                if !partnered {
                    return Err("this phone has no partner".into());
                }
                ui::heading("Remove the partner");
                if let Some(key) = partner {
                    ui::field("Partner key", whose(&key));
                }
                println!("This removes the partner's key and phone PIN or password, and returns the phone");
                println!(
                    "to solo mode, where you alone approve every change. It needs your partner's"
                );
                println!("approval too.");
                if armed {
                    ui::info(format!(
                        "It waits out the phone's delay: {}.",
                        paint(Paint::Yellow, delay()?)
                    ));
                    println!("  It can be cancelled on the phone until then.");
                }
                (BundleType::PartnerRemove, Value::object::<String>([]))
            }
        };
        sign_and_deliver(
            link,
            owner.as_ref(),
            Outgoing {
                bundle_type,
                body,
                apk: None,
                needs_partner: partnered,
                ask_first: armed || bundle_type == BundleType::PartnerRemove,
            },
            to_file.as_deref(),
        )?;
        Ok(())
    })
}

fn key_body(public_key: &[u8; 32], role: &str) -> Value {
    Value::object([
        ("public_key", Value::string(hex::encode(public_key))),
        ("role", Value::string(role)),
    ])
}

/// How keys are shown, here and on the phone: `A1B2 C3D4 E5F6 0718`.
fn short_id(public_key: &[u8; 32]) -> String {
    fingerprint(public_key)
}

/// Ask a question and accept only "yes": approving a change should be deliberate.
fn confirm(question: &str) -> Result<bool, AnyError> {
    Ok(ui::confirm_typed(question, "yes")?)
}

/// Replace `path` with `bytes` all at once: a crash leaves the old file or the new one.
fn replace_file(path: &Path, bytes: &[u8]) -> Result<(), AnyError> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".partial");
    let temp = PathBuf::from(temp);
    write_new(&temp, bytes)?;
    std::fs::rename(&temp, path).map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        format!("{}: {e}", path.display()).into()
    })
}

/// Show a log, newest last, with what each change did.
fn show_log(lines: &[String], last: Option<usize>) -> Result<(), AnyError> {
    let chain = eventlog::verify(lines);
    let mut entries = Vec::new();
    for line in lines {
        entries.push(
            eventlog::parse(line).map_err(|e| format!("the log has an unreadable entry: {e}"))?,
        );
    }
    let described = eventlog::describe_all(&entries);
    let skip = last.map_or(0, |n| described.len().saturating_sub(n));
    for d in &described[skip..] {
        let text = match d.tone {
            Tone::Plain => d.text.clone(),
            Tone::Good => paint(Paint::Green, &d.text),
            Tone::Notice => paint(Paint::Yellow, &d.text),
            Tone::Alert => paint(Paint::Red, &d.text),
        };
        println!(
            "{}  {text}",
            paint(Paint::Dim, inspect::format_time(d.entry.time_ms))
        );
        for detail in &d.details {
            let detail = if let Some(rest) = detail.strip_prefix("LOOSENS ") {
                format!("{} {rest}", ui::change_tag(false))
            } else if let Some(rest) = detail.strip_prefix("tightens ") {
                format!("{} {rest}", ui::change_tag(true))
            } else {
                paint(Paint::Dim, detail)
            };
            println!("                      {detail}");
        }
    }
    println!();
    match chain {
        Chain::Empty => ui::info("The log is empty."),
        Chain::Intact { from_start } => {
            ui::ok(format!("{} entries; the hash chain is intact.", lines.len()));
            if !from_start {
                println!("  The phone keeps the newest 5000 entries, so older ones are gone and the first link cannot be checked.");
            }
            println!(
                "  {}",
                paint(Paint::Dim, "The chain shows entries were not edited or removed afterwards. It is read over an unsigned session, so it is a record, not proof.")
            );
        }
        Chain::Broken { position, why } => {
            return Err(format!(
                "the hash chain is BROKEN at line {}: {why}. Entries were changed, removed or reordered after they were written.",
                position + 1
            )
            .into())
        }
    }
    Ok(())
}

fn run(cli: Cli) -> Result<(), AnyError> {
    let store = KeyStore::at(match cli.key_dir {
        Some(dir) => dir,
        None => KeyStore::default_dir()?,
    });
    ASSUME_YES.store(cli.yes, std::sync::atomic::Ordering::Relaxed);
    let reach = &Reach {
        adb: cli.adb.clone(),
        transport: cli.transport.into(),
        file_fallback: cli.command.writes_files(),
    };

    match cli.command {
        Command::Key(KeyCommand::New { name }) => {
            create_key(&store, &name)?;
            ui::info(format!(
                "You can also back up the encrypted file: quitlock key export {name} <file>"
            ));
        }
        Command::Key(KeyCommand::Restore { name }) => {
            restore_key(&store, &name)?;
        }
        Command::Key(KeyCommand::Phrase { name }) => {
            let key = unlock(&store, &name)?;
            show_phrase(&key, false)?;
        }
        Command::Key(KeyCommand::List) => {
            let entries = store.list()?;
            if entries.is_empty() {
                ui::info(format!(
                    "No keys in {}. Create one with: quitlock key new <name>",
                    store.dir().display()
                ));
            }
            for entry in entries {
                println!("{}", paint(Paint::Bold, &entry.name));
                ui::field("Public key", hex::encode(entry.public_key));
                ui::field("Fingerprint", fingerprint(&entry.public_key));
            }
        }
        Command::Key(KeyCommand::Export { name, file }) => {
            store.export(&name, &file)?;
            ui::ok(format!(
                "Wrote the encrypted key '{name}' to {}",
                file.display()
            ));
            println!(
                "It is still locked by its PIN or password. Never send it to anyone: a partner"
            );
            println!("joins with `quitlock partner join` and needs nothing from your keys.");
        }
        Command::Key(KeyCommand::Import { name, file }) => {
            let entry = store.import(&name, &file)?;
            ui::ok(format!(
                "Imported key '{}' (key ID {})",
                entry.name,
                hex::encode(entry.key_id)
            ));
        }
        Command::Key(KeyCommand::Add {
            owner,
            partner,
            key,
            to_file,
            draft,
        }) => {
            if partner.is_some() {
                return Err("a partner is now added with `quitlock partner invite` (remotely) or `quitlock partner join` (in person), so the phone knows the partner holds their key".into());
            }
            let owner = owner.ok_or("say which key to add with --owner <hex|name>")?;
            key_change(
                reach,
                &store,
                KeyChange::AddOwner(owner),
                key.as_deref(),
                to_file,
                draft,
            )?
        }
        Command::Key(KeyCommand::Remove {
            owner,
            partner,
            key,
            to_file,
            draft,
        }) => {
            if partner {
                return Err("the partner is now removed with `quitlock partner remove`".into());
            }
            let owner = owner.ok_or("say which key to remove with --owner <hex|name>")?;
            key_change(
                reach,
                &store,
                KeyChange::RemoveOwner(owner),
                key.as_deref(),
                to_file,
                draft,
            )?
        }
        Command::Partner(PartnerCommand::Invite { key, out }) => {
            partner::invite(reach, &store, key.as_deref(), out)?
        }
        Command::Partner(PartnerCommand::Join { invite, key, out }) => {
            partner::join(reach, &store, invite.as_deref(), &key, out)?
        }
        Command::Partner(PartnerCommand::Accept { reply, key }) => {
            partner::accept(reach, &store, &reply, key.as_deref())?
        }
        Command::Partner(PartnerCommand::Review { key }) => {
            partner::review(reach, &store, key.as_deref())?
        }
        Command::Partner(PartnerCommand::Sign { bundle, key, out }) => {
            partner::sign(&store, &bundle, key.as_deref(), out)?
        }
        Command::Partner(PartnerCommand::Remove {
            key,
            to_file,
            draft,
        }) => key_change(
            reach,
            &store,
            KeyChange::RemovePartner,
            key.as_deref(),
            to_file,
            draft,
        )?,
        Command::PhoneSecret(PhoneSecretCommand::Allow {
            partner,
            key,
            to_file,
        }) => partner::allow_phone_secret(reach, &store, partner, key.as_deref(), to_file)?,
        Command::Setup { udev: true } => setup::udev()?,
        Command::Setup { udev: false } => setup::run(reach, &store)?,
        Command::Provision { check: true, .. } => provision::check(reach.adb.as_deref())?,
        Command::Provision {
            check: false,
            source,
            key,
            partner,
            config,
        } => {
            source.check()?;
            // Before touching the phone: the key and the settings must be good.
            let owner = pick_key(&store, key.as_deref())?;
            let config = config.as_deref().map(read_config).transpose()?;
            if let Some(config) = &config {
                check_dns_host(&config.dns_host);
            }
            provision::run(
                reach,
                &store,
                provision::Options {
                    key: owner.name,
                    partner,
                    config,
                },
                &mut || source.resolve(),
            )?;
        }
        Command::Status => with_link(connect(reach)?, |link| status(link, &store))?,
        Command::Dash => crate::tui::run(reach.clone())?,
        Command::Enrol {
            key,
            partner,
            config,
            to_file,
        } => {
            let config = config.as_deref().map(read_config).transpose()?;
            if let Some(config) = &config {
                check_dns_host(&config.dns_host);
            }
            enrol(
                reach,
                &store,
                key.as_deref(),
                partner.as_deref(),
                to_file,
                config,
            )?
        }
        Command::Config(ConfigCommand::Init { file }) => {
            write_new(
                &file,
                quitlock_core::config::Config::default_config()
                    .to_toml()
                    .as_bytes(),
            )?;
            ui::ok(format!(
                "Wrote the default config to {}. Edit it, then check it with:",
                file.display()
            ));
            println!("  quitlock config validate {}", file.display());
        }
        Command::Config(ConfigCommand::Validate { file }) => config_validate(&file)?,
        Command::Config(ConfigCommand::Pull { file }) => {
            let config = with_link(connect(reach)?, pull_config)?;
            for key in &config.unknown_keys {
                ui::warn(format!("the phone's config has a setting this tool does not know: {key}. It is not in the output."));
            }
            match file {
                Some(path) => {
                    let bytes = config.to_toml();
                    if path.exists() {
                        let replace = ui::interactive()
                            && ui::yes_no(
                                &format!(
                                    "{} exists. Replace it with the phone's config?",
                                    path.display()
                                ),
                                false,
                            )?;
                        if !replace {
                            return Err(
                                format!("{} exists; nothing written", path.display()).into()
                            );
                        }
                        replace_file(&path, bytes.as_bytes())?;
                    } else {
                        write_new(&path, bytes.as_bytes())?;
                    }
                    ui::ok(format!("Wrote the phone's config to {}.", path.display()));
                }
                None => print!("{}", config.to_toml()),
            }
        }
        Command::Config(ConfigCommand::Edit { key, draft }) => {
            config_edit(reach, &store, key.as_deref(), draft)?
        }
        Command::Config(ConfigCommand::Push {
            file,
            key,
            to_file,
            draft,
        }) => config_push(reach, &store, &file, key.as_deref(), to_file, draft)?,
        Command::Exit(ExitCommand::Request {
            key,
            to_file,
            draft,
        }) => exit_request(reach, &store, key.as_deref(), to_file, draft)?,
        Command::Log(LogCommand::Pull { out, last }) => {
            let lines = with_link(connect(reach)?, |link| Ok(link.session.fetch_log()?))?;
            if let Some(path) = &out {
                write_new(
                    path,
                    lines
                        .iter()
                        .map(|l| format!("{l}\n"))
                        .collect::<String>()
                        .as_bytes(),
                )?;
            }
            show_log(&lines, last)?;
            if let Some(path) = out {
                ui::ok(format!("Saved the raw log to {}.", path.display()));
            }
        }
        Command::Log(LogCommand::Verify { file }) => {
            let text =
                std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let lines: Vec<String> = text
                .lines()
                .filter(|l| !l.is_empty())
                .map(str::to_string)
                .collect();
            show_log(&lines, None)?;
        }
        Command::Send { bundle } => {
            let bytes = std::fs::read(&bundle).map_err(|e| format!("{}: {e}", bundle.display()))?;
            // Check it here first, so a bad file fails before any waiting.
            let (envelope, rest) = Envelope::decode(&bytes)?;
            let parsed = bundle::parse_payload(&envelope.payload)?;
            let is_update = matches!(parsed.body, Body::Update { .. });
            if !rest.is_empty() && !is_update {
                return Err("the file has extra data after the bundle".into());
            }
            let envelope_bytes = &bytes[..bytes.len() - rest.len()];
            let summary = inspect::summarise(&bytes, &local_keys(&store)?, now_ms()?)?;
            print!("{}", summary.text);
            println!();
            if summary.expired {
                return Err(
                    "this bundle has expired, and the phone would refuse it; make it again".into(),
                );
            }
            with_link(connect(reach)?, |link| {
                let result = link
                    .session
                    .send_bundle(envelope_bytes, is_update.then_some(rest))?;
                report(&result)?;
                if result.effect.as_deref() == Some("waiting") {
                    let status = link.session.request("status")?;
                    how_to_approve(&status, &result.needs, Some(&bundle));
                }
                Ok(())
            })?;
        }
        Command::Inspect { bundle } => {
            let bytes = std::fs::read(&bundle).map_err(|e| format!("{}: {e}", bundle.display()))?;
            print!(
                "{}",
                inspect::describe(&bytes, &local_keys(&store)?, now_ms()?)?
            );
        }
        Command::Update {
            source,
            key,
            to_file,
            draft,
        } => {
            source.check()?;
            let source = source.resolve()?;
            let owner = signer(&store, key.as_deref(), draft)?;
            update(reach, owner.as_ref(), source, to_file)?;
        }
    }
    Ok(())
}

fn update(
    reach: &Reach,
    owner: Option<&Signer>,
    source: ApkSource,
    to_file: Option<PathBuf>,
) -> Result<(), AnyError> {
    let apk = source.apk;
    if apk.len() as u64 > quitlock_core::github::MAX_APK {
        return Err(format!(
            "the APK is {} bytes; the phone accepts at most {}",
            apk.len(),
            quitlock_core::github::MAX_APK
        )
        .into());
    }
    let signer = quitlock_core::apk::signer_cert_sha256(&apk)?;
    let hash: [u8; 32] = sha2::Sha256::digest(&apk).into();
    let release_cert = quitlock_core::apk::release_cert_sha256();
    ui::heading("App update");
    ui::field("From", &source.label);
    ui::field("Size", format!("{} bytes", apk.len()));
    ui::field("SHA-256", hex::encode(hash));
    ui::field("Signed by", format!("certificate {}", hex::encode(signer)));
    match release_cert {
        Some(release) if release == signer => ui::field(
            "",
            paint(Paint::Green, "✓ the QuitLock release certificate"),
        ),
        Some(_) => ui::field(
            "",
            paint(Paint::Red, "NOT the QuitLock release certificate"),
        ),
        None => {
            ui::warn("this CLI was built without the release certificate, so it cannot tell who");
            eprintln!("         signed the APK. The phone still refuses an APK not signed like the app it has.");
        }
    }

    with_link(connect(reach)?, |link| {
        let hello = link.session.hello.clone();
        if hello.state == "not_owner" || hello.mode == "none" {
            return Err("this phone has no keys enrolled; there is nothing to sign an update for. Enrol it first with `quitlock enrol`.".into());
        }
        if hello.build == "release" && release_cert.is_some_and(|r| r != signer) {
            return Err("the phone runs the release build, and this APK is not signed with the release certificate. The phone would refuse it.".into());
        }
        if hello.build == "dev" {
            ui::warn("a dev build is marked test-only, and Android does not let a test-only app");
            eprintln!(
                "         update itself. The phone will accept this update, but the install will"
            );
            eprintln!("         fail when it runs. To update a dev build, use `adb install -t -r` instead.");
        }
        let armed = hello.state == "armed";
        if armed {
            let current = pull_config(link)?;
            ui::info(format!(
                "The phone is armed, so the update waits out its delay: {}.",
                paint(Paint::Yellow, current.delay_text())
            ));
            println!("  It can be cancelled on the phone until then.");
        } else {
            ui::info(
                "The phone is not armed, so the update installs at once and the app restarts.",
            );
        }
        let body = Value::object([
            ("apk_sha256", Value::string(hex::encode(hash))),
            ("apk_size", Value::Int(apk.len() as u64)),
        ]);
        let result = sign_and_deliver(
            link,
            owner,
            Outgoing {
                bundle_type: BundleType::Update,
                body,
                apk: Some(&apk),
                needs_partner: hello.mode == "partner",
                ask_first: armed,
            },
            to_file.as_deref(),
        )?;
        if result.is_some_and(|r| r.effect.as_deref() == Some("immediate")) {
            ui::info(
                "The phone is installing it now. QuitLock restarts on the phone when it is done.",
            );
        }
        Ok(())
    })
}

fn main() -> ExitCode {
    ui::install_painter();
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            ui::error(e);
            ExitCode::FAILURE
        }
    }
}
