//! The command line's arguments: every command, subcommand and flag, with
//! the help text clap shows. What each command does is in its own module;
//! `main.rs` signs, sends and dispatches.

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use quitlock_core::link::Transport;
use quitlock_core::release::ApkSource;

use crate::AnyError;
use crate::update::{fetch_from_github, fetch_matching};

#[derive(Parser)]
#[command(
    name = "quitlock",
    version,
    about = "Set up a QuitLock phone and authorise changes to it over USB.",
    long_about = "Set up a QuitLock phone and authorise changes to it over USB.\n\n\
        Commands that reach the phone need it plugged in and unlocked, or on the same\n\
        Wi-Fi once `quitlock wifi link` has set that up; nothing needs a tap.\n\
        On an armed phone with no USB accessory (Windows, --transport adb), tap\n\
        Allow USB debugging in QuitLock first. `quitlock dash` shows the phone\n\
        interactively.\n\n\
        Colour is used on a terminal; set NO_COLOR=1 to turn it off.",
    after_help = "New here? `quitlock setup` walks you through setting up a phone."
)]
pub(crate) struct Cli {
    /// Directory holding encrypted key files [env: QUITLOCK_KEY_DIR]
    #[arg(long, global = true, value_name = "DIR")]
    pub(crate) key_dir: Option<PathBuf>,

    /// Path to the adb program (default: found on PATH)
    #[arg(long, global = true, value_name = "PATH")]
    pub(crate) adb: Option<PathBuf>,

    /// How to reach the phone: auto uses adb when the phone has USB debugging
    /// on, otherwise the USB accessory (Linux only), otherwise Wi-Fi when this
    /// computer is set up for it
    #[arg(long, global = true, value_enum, default_value_t = TransportArg::Auto)]
    pub(crate) transport: TransportArg,

    /// Connect over Wi-Fi to the phone at this address, as QuitLock shows it
    /// on the phone, instead of searching the network
    #[arg(long, global = true, value_name = "IP[:PORT]")]
    pub(crate) address: Option<String>,

    /// Do not ask "Send it?" before a loosening change; for scripts
    #[arg(long, short = 'y', global = true)]
    pub(crate) yes: bool,

    #[command(subcommand)]
    pub(crate) command: Command,
}

/// `--transport`: [`Transport`] with the help text clap shows.
#[derive(Clone, Copy, clap::ValueEnum)]
pub(crate) enum TransportArg {
    /// adb when the phone has it on; otherwise the USB accessory (Linux);
    /// otherwise Wi-Fi, when this computer is set up for it.
    Auto,
    /// Only the USB accessory: no adb needed, and adb stays off on an armed phone. Linux only.
    Usb,
    /// Only adb. On an armed phone, tap Allow USB debugging on it first.
    Adb,
    /// Only Wi-Fi. Set it up first, over a cable: `quitlock wifi link`.
    Wifi,
}

impl From<TransportArg> for Transport {
    fn from(arg: TransportArg) -> Self {
        match arg {
            TransportArg::Auto => Transport::Auto,
            TransportArg::Usb => Transport::Usb,
            TransportArg::Adb => Transport::Adb,
            TransportArg::Wifi => Transport::Wifi,
        }
    }
}

#[derive(Subcommand)]
pub(crate) enum Command {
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
    /// Connect to the phone over Wi-Fi, without a cable
    #[command(subcommand)]
    Wifi(WifiCommand),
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
    /// Give an APK file, or --github to download the latest release. The
    /// phone installs it at once, and only an APK signed like the app it
    /// already has and not older. A phone running QuitLock 1.0.0-rc1 or
    /// earlier makes it wait out the delay while armed, like a loosening
    /// change, and it can be cancelled on the phone until then.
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
        /// Send it even if the phone already has this version
        #[arg(long)]
        reinstall: bool,
    },
}

impl Command {
    /// Commands that can write a bundle to a file when no connection works.
    pub(crate) fn writes_files(&self) -> bool {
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

#[derive(Subcommand)]
pub(crate) enum WifiCommand {
    /// Set this computer up to reach the phone over Wi-Fi
    ///
    /// Plug the phone in and unlock it. This asks for your key's PIN or
    /// password once. Turn Wi-Fi on from the phone too: Settings, Extras,
    /// Connect over Wi-Fi. From then on any command finds the phone by itself while
    /// QuitLock is open on it, on the same network. Every change is still
    /// signed with your key.
    Link {
        /// Name of your owner or partner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
    },
    /// List the phones this computer is set up to reach over Wi-Fi
    Status,
    /// Forget a phone on this computer
    ///
    /// To shut out a computer you no longer have, use Forget computers on
    /// Wi-Fi in QuitLock's Settings on the phone.
    Forget {
        /// The phone's device ID, as `quitlock wifi status` shows it. Needed
        /// when there is more than one.
        #[arg(value_name = "HEX")]
        device_id: Option<String>,
    },
}

/// Where an APK comes from: a file, or a GitHub release.
#[derive(clap::Args)]
pub(crate) struct ApkSourceArgs {
    /// The QuitLock APK file
    pub(crate) apk: Option<PathBuf>,
    /// Download the APK from the project's GitHub releases instead. For a
    /// private repository, set GH_TOKEN or GITHUB_TOKEN.
    #[arg(long, conflicts_with = "apk")]
    pub(crate) github: bool,
    /// With --github: this release tag instead of the latest release
    #[arg(long, value_name = "TAG")]
    pub(crate) tag: Option<String>,
    /// With --github: the repository, as owner/name [default: the QuitLock repository]
    #[arg(long, value_name = "OWNER/NAME")]
    pub(crate) repo: Option<String>,
}

impl ApkSourceArgs {
    /// Catch flags that make no sense together, before anything is done.
    pub(crate) fn check(&self) -> Result<(), AnyError> {
        // clap's `requires` does not work against a boolean flag, so check here.
        if !self.github && (self.tag.is_some() || self.repo.is_some()) {
            return Err("--tag and --repo go with --github".into());
        }
        Ok(())
    }

    /// Read the file or download the release. Without `--tag`, [matching]
    /// asks for the release of this CLI's version (setting a phone up),
    /// otherwise for the latest (an update).
    pub(crate) fn resolve(&self, matching: bool) -> Result<ApkSource, AnyError> {
        let repo = self
            .repo
            .as_deref()
            .unwrap_or(quitlock_core::github::DEFAULT_REPO);
        match (&self.apk, self.github) {
            (Some(path), _) => Ok(ApkSource {
                apk: std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?,
                label: format!("file {}", path.display()),
            }),
            (None, true) if matching && self.tag.is_none() => fetch_matching(repo),
            (None, true) => fetch_from_github(repo, self.tag.as_deref()),
            (None, false) => Err("give the QuitLock APK to install, or --github".into()),
        }
    }
}

#[derive(Subcommand)]
pub(crate) enum ConfigCommand {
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
pub(crate) enum ExitCommand {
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
pub(crate) enum PartnerCommand {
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
pub(crate) enum PhoneSecretCommand {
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
pub(crate) enum LogCommand {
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
pub(crate) enum KeyCommand {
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
