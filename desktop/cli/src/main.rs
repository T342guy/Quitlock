use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use quitlock_core::bundle::{self, Body, Envelope};
use quitlock_core::cjson::Value;
use quitlock_core::files::{now_ms, read_config, replace_file, write_new};
use quitlock_core::inspect::{self, fingerprint};
use quitlock_core::keys::{self, Signer};
use quitlock_core::keystore::KeyStore;
use quitlock_core::link::{self, Link, Reach, Transport};
use quitlock_core::phone::{
    Outgoing, PARTNER_DAYS, device_id_of, phone_lock_kind, pull_config, roles,
};
use quitlock_core::release::ApkSource;
use quitlock_core::session::BundleResult;
use ui::{Paint, paint};

mod config;
mod enrol;
mod exit;
mod key_change;
mod key_files;
mod log;
mod offline;
mod partner;
mod phone_secret;
mod prompt;
mod provision;
mod setup;
mod status;
mod tui;
mod ui;
mod update;

use config::{
    check_dns_host, config_edit, config_push, config_rows, config_validate, confirm_config,
    push_config, show_config,
};
use enrol::enrol;
use exit::exit_request;
use key_change::{KeyChange, key_change};
use key_files::{create_key, restore_key, show_phrase, unlock, unlock_with_secret, unlocked};
use log::show_log;
use offline::{Offline, deliver_offline, offline_target, parse_device_id};
use status::status;
use update::{fetch_from_github, update};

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

    /// How to reach the phone: auto uses adb when the phone has USB debugging
    /// on, otherwise the USB accessory (Linux only)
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
        #[arg(long, conflicts_with_all = ["apk", "github", "tag", "repo", "key", "partners", "rule", "config"])]
        check: bool,
        #[command(flatten)]
        source: ApkSourceArgs,
        /// Name of your owner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// A partner's public key, 64 hex characters; repeat for up to 10.
        /// Turns on partner mode.
        #[arg(long = "partner", value_name = "HEX")]
        partners: Vec<String>,
        /// With partners: how many a loosening change needs, then how many
        /// apply it at once (0: never), then how many may tighten without you
        /// (0: none). [default: 1,0,0]
        #[arg(long, value_name = "DELAYED,AT_ONCE,TIGHTEN", requires = "partners")]
        rule: Option<String>,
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
        /// A partner's public key, 64 hex characters; repeat for up to 10.
        /// Turns on partner mode.
        #[arg(long = "partner", value_name = "HEX")]
        partners: Vec<String>,
        /// With partners: how many a loosening change needs, then how many
        /// apply it at once (0: never), then how many may tighten without you
        /// (0: none). [default: 1,0,0]
        #[arg(long, value_name = "DELAYED,AT_ONCE,TIGHTEN", requires = "partners")]
        rule: Option<String>,
        /// Settings to enrol with, a config file (default: the recommended settings)
        #[arg(long, value_name = "FILE")]
        config: Option<PathBuf>,
        /// Write the signed bundle to a file instead of sending it
        #[arg(long, value_name = "PATH", visible_alias = "out")]
        to_file: Option<PathBuf>,
        /// With --to-file, pair a new key on a phone that already has one: the
        /// device ID its Leave or Recovery screen shows after "Pair a new key"
        #[arg(long, value_name = "HEX", requires = "to_file")]
        device_id: Option<String>,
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
    /// Make your key's PIN or password your phone PIN or password too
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
        /// With --to-file, write it without connecting to the phone: the
        /// device ID QuitLock shows under Leave or recover
        #[arg(long, value_name = "HEX", requires = "to_file")]
        device_id: Option<String>,
        /// Send it unsigned, to approve on the phone with your phone PIN or password
        #[arg(long, conflicts_with = "key")]
        draft: bool,
    },
}

impl Command {
    /// Commands that can write a bundle to a file when no connection works.
    fn writes_files(&self) -> bool {
        match self {
            // Those that can do it without a connection (--device-id).
            Command::Enrol { .. }
            | Command::Update { .. }
            | Command::Exit(_)
            | Command::Config(ConfigCommand::Push { .. }) => true,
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
    /// Domain lists apply inside supported browsers only. An allowlist entry cannot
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
    /// Domain lists apply inside supported browsers only; an allowlist entry cannot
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
        /// With --to-file, write it without connecting to the phone: the
        /// device ID QuitLock shows under Leave or recover
        #[arg(long, value_name = "HEX", requires = "to_file")]
        device_id: Option<String>,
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
        /// With --to-file, write it without connecting to the phone: the
        /// device ID QuitLock shows under Leave or recover
        #[arg(long, value_name = "HEX", requires = "to_file")]
        device_id: Option<String>,
        /// Send it unsigned, to approve on the phone with your phone PIN or password
        #[arg(long, conflicts_with = "key")]
        draft: bool,
    },
}

#[derive(Subcommand)]
enum PartnerCommand {
    /// Show the phone's partners and its rule
    List,
    /// Owner: change how many partners changes need
    ///
    /// A rule that asks no less of the partners takes effect at once with
    /// your approval. A weaker one needs the partners the current rule asks
    /// for, and always waits out the phone's delay, however many approve.
    Rule {
        /// Partners who, with you, let a loosening change apply after the delay
        #[arg(long, value_name = "N")]
        delayed: Option<u64>,
        /// Partners who, with you, let it apply at once; 0 for never
        #[arg(long, value_name = "N")]
        at_once: Option<u64>,
        /// Partners who may add protection without you; 0 for none
        #[arg(long, value_name = "N")]
        tighten: Option<u64>,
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
    /// file back (or on to the next partner); the owner runs `quitlock send`.
    /// The phone waits out its delay, and the change can be cancelled on the
    /// phone until then, unless the phone's rule lets this many approvals
    /// apply it at once.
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
    /// Owner: remove a partner; the last one returns the phone to solo mode
    ///
    /// Needs the partners' approval the phone's rule asks for, as well as
    /// yours, and waits out the phone's delay. It can be cancelled on the
    /// phone until then.
    Remove {
        /// The partner to remove: a public key in hex, or the name of a key on
        /// this computer. Needed when the phone has more than one.
        #[arg(long, value_name = "HEX|NAME")]
        partner: Option<String>,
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
    /// Send your key's PIN or password to the phone, as your phone PIN or password
    ///
    /// The phone gets only a hash of it, in a bundle signed by the same key:
    /// the owner's by default, or with --partner the partner's (only on a
    /// phone with one partner). Enrolling sends the owner's by itself; use
    /// this after restoring a key with a new PIN or password, or as a partner.
    Send {
        /// For the partner's phone PIN or password, sent with the partner key
        #[arg(long)]
        partner: bool,
        /// Name of the key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
    },
}

#[derive(Subcommand)]
enum LogCommand {
    /// Fetch the phone's event log, check its hash chain and show it
    ///
    /// The log records changes to QuitLock (bundles, countdowns,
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

type AnyError = quitlock_core::Error;

/// Reach the app. It answers at once, or the error says what to do.
fn connect(reach: &Reach) -> Result<Link, AnyError> {
    let link = link::connect(reach, &mut |w| ui::waiting(w.instruction()), &|| false)?;
    if link.session.hello.build == "dev" {
        ui::warn("this phone runs a DEV build of QuitLock. It can be removed instantly and is");
        eprintln!("         not for real use. Install the release build for that.");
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

fn report(result: &BundleResult) -> Result<(), AnyError> {
    use quitlock_core::phone::Effect;
    match quitlock_core::phone::effect(result)? {
        Effect::Delayed {
            deadline: Some(deadline),
        } => {
            ui::ok(format!(
                "Accepted. It takes effect after the phone's delay, at about {}.",
                paint(Paint::Bold, inspect::format_time(deadline))
            ));
            println!("  It can be cancelled on the phone until then.");
        }
        Effect::Delayed { deadline: None } => {
            ui::ok("Accepted. It takes effect after the phone's delay.")
        }
        Effect::Waiting { needs } => ui::ok(format!(
            "Received. It waits on the phone for approval by {}.",
            paint(Paint::Bold, roles(&needs))
        )),
        Effect::Applied => ui::ok("Accepted and applied."),
    }
    Ok(())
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
    match keys::pick(store, name)? {
        keys::Pick::One(entry) => Ok(entry),
        keys::Pick::Several(mut entries) if ui::interactive() => {
            let labels: Vec<String> = entries.iter().map(keys::label).collect();
            let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
            let i = ui::choose("Which of your keys?", &labels, None)?;
            Ok(entries.remove(i))
        }
        keys::Pick::Several(entries) => Err(keys::several_error(&entries)),
    }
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
    if draft {
        quitlock_core::phone::check_draft_allowed(&status)?;
    }
    if ask_first && !go_ahead()? {
        return Err("stopped; nothing was sent".into());
    }
    let sealed = quitlock_core::phone::seal(
        device_id_of(&link.session.hello)?,
        signer.map(|s| &s.key),
        bundle_type,
        body,
        needs_partner,
    )?;
    if draft {
        println!("Sending it as a draft, with no signature, to approve on the phone.");
    }
    let created = sealed.created;
    let with_apk = || sealed.with_apk(apk);

    // A draft is approved on the phone, so it needs no partner's file.
    if let (Some(path), false) = (to_file, needs_partner && !draft) {
        write_new(path, &with_apk())?;
        ui::ok(format!(
            "Wrote the bundle to {}. It expires in {}.",
            path.display(),
            sealed.lifetime_text()
        ));
        println!("  Copy it to the phone and use Import bundle from file in QuitLock.");
        return Ok(None);
    }
    // For a partner who approves remotely.
    let file = match (needs_partner && !draft, to_file) {
        (false, _) => None,
        (true, Some(path)) => Some(path.to_path_buf()),
        (true, None) => Some(quitlock_core::phone::bundle_file_name(bundle_type, created)),
    };
    if let Some(path) = &file {
        write_new(path, &with_apk())?;
    }
    if let Some(apk) = apk {
        ui::waiting(format!("Sending {} bytes...", apk.len()));
    }
    let result = quitlock_core::phone::send(link, &sealed, apk)?;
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
            println!(
                "  • On the phone: they tap Approve as the partner and type their phone PIN or password."
            );
        }
        let partner_keys =
            matches!(status.get("partner_keys"), Some(Value::Array(keys)) if !keys.is_empty());
        if partner_keys {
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
        paint(
            Paint::Dim,
            format!(
                "It expires in {PARTNER_DAYS} days. Until it is approved nothing changes, and it can be\n  cancelled on the phone."
            )
        )
    );
}

/// How keys are shown, here and on the phone: `A1B2 C3D4 E5F6 0718`.
fn short_id(public_key: &[u8; 32]) -> String {
    fingerprint(public_key)
}

/// Ask a question and accept only "yes": approving a change should be deliberate.
fn confirm(question: &str) -> Result<bool, AnyError> {
    Ok(ui::confirm_typed(question, "yes")?)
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
            for (path, why) in store.unreadable()? {
                ui::warn(format!(
                    "{} could not be read ({why}) and is left out. Move it away, or restore the key from its recovery phrase under another name.",
                    path.display()
                ));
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
            partner,
            key,
            to_file,
            draft,
        }) => key_change(
            reach,
            &store,
            KeyChange::RemovePartner(partner),
            key.as_deref(),
            to_file,
            draft,
        )?,
        Command::Partner(PartnerCommand::Rule {
            delayed,
            at_once,
            tighten,
            key,
            to_file,
            draft,
        }) => key_change(
            reach,
            &store,
            KeyChange::SetRule {
                delayed,
                at_once,
                tighten,
            },
            key.as_deref(),
            to_file,
            draft,
        )?,
        Command::Partner(PartnerCommand::List) => {
            with_link(connect(reach)?, |link| partner::list(link, &store))?
        }
        Command::PhoneSecret(PhoneSecretCommand::Send { partner, key }) => {
            phone_secret::send(reach, &store, partner, key.as_deref())?
        }
        Command::Setup { udev: true } => setup::udev()?,
        Command::Setup { udev: false } => setup::run(reach, &store)?,
        Command::Provision { check: true, .. } => provision::check(reach.adb.as_deref())?,
        Command::Provision {
            check: false,
            source,
            key,
            partners,
            rule,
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
                    partners,
                    rule,
                    config,
                },
                &mut || source.resolve(),
            )?;
        }
        Command::Status => with_link(connect(reach)?, |link| status(link, &store))?,
        Command::Dash => crate::tui::run(reach.clone())?,
        Command::Enrol {
            key,
            partners,
            rule,
            config,
            to_file,
            device_id,
        } => {
            let config = config.as_deref().map(read_config).transpose()?;
            if let Some(config) = &config {
                check_dns_host(&config.dns_host);
            }
            enrol(
                reach,
                &store,
                key.as_deref(),
                &partners,
                rule.as_deref(),
                to_file,
                device_id.as_deref(),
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
                ui::warn(format!(
                    "the phone's config has a setting this tool does not know: {key}. It is not in the output."
                ));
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
            device_id,
            draft,
        }) => {
            let offline = offline_target(to_file.as_deref(), device_id.as_deref())?;
            config_push(
                reach,
                &store,
                &file,
                key.as_deref(),
                to_file,
                offline,
                draft,
            )?
        }
        Command::Exit(ExitCommand::Request {
            key,
            to_file,
            device_id,
            draft,
        }) => {
            let offline = offline_target(to_file.as_deref(), device_id.as_deref())?;
            exit_request(reach, &store, key.as_deref(), to_file, offline, draft)?
        }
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
            let summary = inspect::summarise(&bytes, &keys::local_keys(&store)?, now_ms()?)?;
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
                inspect::describe(&bytes, &keys::local_keys(&store)?, now_ms()?)?
            );
        }
        Command::Update {
            source,
            key,
            to_file,
            device_id,
            draft,
        } => {
            source.check()?;
            let offline = offline_target(to_file.as_deref(), device_id.as_deref())?;
            let source = source.resolve()?;
            let owner = signer(&store, key.as_deref(), draft)?;
            update(reach, owner.as_ref(), source, to_file, offline)?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    ui::install_painter();
    // Off unless QUITLOCK_LOG is set: the terminal is the person's own.
    if let Some(level) = quitlock_core::logging::level_from_env() {
        quitlock_core::logging::init(level, std::io::stderr);
    }
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "quitlock started");
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::warn!(error = %e, "command failed");
            ui::error(e);
            ExitCode::FAILURE
        }
    }
}
