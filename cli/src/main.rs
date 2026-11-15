use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use clap::{Parser, Subcommand};
use quitlock::bundle::{self, Body, BundleType, Envelope, Payload};
use quitlock::cjson::Value;
use quitlock::eventlog::{self, Chain, Tone};
use quitlock::inspect::{self, KnownKey};
use quitlock::keyfile::KdfParams;
use quitlock::keystore::KeyStore;
use quitlock::link::{self, Link};
use quitlock::session::BundleResult;
use quitlock::ui::{self, paint, Paint};
use sha2::Digest;
use zeroize::Zeroizing;

mod provision;

#[derive(Parser)]
#[command(
    name = "quitlock",
    version,
    about = "Set up a QuitLock phone and authorise changes to it over USB.",
    long_about = "Set up a QuitLock phone and authorise changes to it over USB.\n\n\
        Commands that reach the phone need a session: on the phone, open QuitLock and\n\
        tap Connect to PC. `quitlock dash` shows the phone interactively.\n\n\
        Colour is used on a terminal; set NO_COLOR=1 to turn it off."
)]
struct Cli {
    /// Directory holding encrypted key files [env: QUITLOCK_KEY_DIR]
    #[arg(long, global = true, value_name = "DIR")]
    key_dir: Option<PathBuf>,

    /// Path to the adb program (default: found on PATH)
    #[arg(long, global = true, value_name = "PATH")]
    adb: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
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
        #[arg(long, conflicts_with_all = ["apk", "github", "tag", "repo", "key", "partner"])]
        check: bool,
        /// The QuitLock APK to install
        apk: Option<PathBuf>,
        /// Download the APK from the project's GitHub releases instead
        #[arg(long, conflicts_with = "apk")]
        github: bool,
        /// With --github: this release tag instead of the latest release
        #[arg(long, value_name = "TAG")]
        tag: Option<String>,
        /// With --github: the repository, as owner/name [default: the QuitLock repository]
        #[arg(long, value_name = "OWNER/NAME")]
        repo: Option<String>,
        /// Name of your owner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// Partner's public key, 64 hex characters. Turns on partner mode.
        #[arg(long, value_name = "HEX")]
        partner: Option<String>,
    },
    /// Show the phone's state, mode, countdown and self-check result
    Status,
    /// Interactive view of the phone: status, countdown, history and config
    ///
    /// Read-only: nothing is signed or sent. Keeps the session open while it
    /// runs and refreshes every few seconds; q quits and ends the session.
    Dash,
    /// Enrol your key on a new phone, or pair a new key with one that asks for it
    ///
    /// A new phone (device owner, not armed, no keys) gets your key and the
    /// default config. A phone where "Pair a new key" was tapped gets your
    /// key in place of all its keys, and keeps its config.
    Enrol {
        /// Name of your owner key (see `quitlock key list`)
        #[arg(long, value_name = "NAME")]
        key: String,
        /// Partner's public key, 64 hex characters. Turns on partner mode.
        #[arg(long, value_name = "HEX")]
        partner: Option<String>,
        /// Write the signed bundle to a file instead of sending it (new phones only)
        #[arg(long, value_name = "PATH")]
        to_file: Option<PathBuf>,
    },
    /// Create and check config files
    #[command(subcommand)]
    Config(ConfigCommand),
    /// Remove QuitLock from the phone, after the phone's delay
    #[command(subcommand)]
    Exit(ExitCommand),
    /// The phone's history of changes
    #[command(subcommand)]
    Log(LogCommand),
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
    #[command(group = clap::ArgGroup::new("source").required(true).args(["apk", "github"]))]
    Update {
        /// The APK to install
        apk: Option<PathBuf>,
        /// Download the APK from the project's GitHub releases instead. For a
        /// private repository, set GH_TOKEN or GITHUB_TOKEN.
        #[arg(long)]
        github: bool,
        /// With --github: this release tag instead of the latest release
        #[arg(long, value_name = "TAG")]
        tag: Option<String>,
        /// With --github: the repository, as owner/name [default: the QuitLock repository]
        #[arg(long, value_name = "OWNER/NAME")]
        repo: Option<String>,
        /// Name of your owner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// Write the signed bundle, with the APK after it, to a file instead of sending it
        #[arg(long, value_name = "PATH")]
        to_file: Option<PathBuf>,
    },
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
        #[arg(default_value = "quitlock.toml")]
        file: PathBuf,
    },
    /// Fetch the config the phone is using
    ///
    /// The phone is the source of truth; this recovers the config on a
    /// computer that has no copy of it.
    Pull {
        /// File to write; must not exist. Printed if omitted.
        file: Option<PathBuf>,
    },
    /// Show what would change, sign it, and send it to the phone
    ///
    /// A change that only tightens applies at once. Anything else waits out
    /// the phone's delay and can be cancelled on the phone until then.
    /// Domain lists apply inside Chrome only; an allowlist entry cannot
    /// unblock a domain the DNS provider blocks.
    Push {
        file: PathBuf,
        /// Name of your owner key (default: your only key)
        #[arg(long, value_name = "NAME")]
        key: Option<String>,
        /// Write the signed bundle to a file instead of sending it
        #[arg(long, value_name = "PATH")]
        to_file: Option<PathBuf>,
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
        #[arg(long, value_name = "PATH")]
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
    Verify { file: PathBuf },
}

#[derive(Subcommand)]
enum KeyCommand {
    /// Create a new key, encrypted with a passphrase
    New {
        /// Name for the key, for example "owner"
        name: String,
    },
    /// List keys with their public keys and key IDs
    List,
    /// Copy a key's encrypted file out, for backup or another computer
    Export {
        name: String,
        /// File to write; must not exist
        file: PathBuf,
    },
    /// Copy an encrypted key file in. It keeps its passphrase.
    Import {
        /// Name to store it under
        name: String,
        file: PathBuf,
    },
}

type AnyError = Box<dyn std::error::Error>;

/// Ask for the passphrase without echo. `QUITLOCK_PASSPHRASE` replaces the
/// prompt, for scripts and tests.
fn passphrase(confirm: bool) -> Result<Zeroizing<String>, AnyError> {
    if let Ok(value) = std::env::var("QUITLOCK_PASSPHRASE") {
        return Ok(Zeroizing::new(value));
    }
    let first = Zeroizing::new(rpassword::prompt_password("Passphrase: ")?);
    if confirm {
        let second = Zeroizing::new(rpassword::prompt_password("Passphrase again: ")?);
        if *first != *second {
            return Err("the two passphrases differ".into());
        }
    }
    Ok(first)
}

/// How long to wait for the user to tap Connect to PC.
const CONNECT_WAIT: Duration = Duration::from_secs(300);
const DAY_MS: u64 = 24 * 60 * 60 * 1000;

fn now_ms() -> Result<u64, AnyError> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64)
}

/// Reach the app over adb. If no session is open yet, say what to do once and wait.
fn connect(adb_path: Option<&Path>) -> Result<Link, AnyError> {
    let link = link::connect(
        adb_path,
        CONNECT_WAIT,
        &mut |w| ui::waiting(w.instruction()),
        &|| false,
    )?;
    if link.session.hello.build == "dev" {
        ui::warn("this phone runs a DEV build of QuitLock. It can be removed instantly and is");
        eprintln!("         not for real use. Install the release build for that.");
    }
    Ok(link)
}

/// Run `body` with the link, and always end the session afterwards.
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
        "stale_sequence" => "it is not newer than the last change this phone accepted",
        "sequence_in_future" => "its date is more than a day ahead of the phone's clock; check this computer's clock",
        "wrong_state" => "the phone is not in a state where this is possible",
        "not_permitted" => {
            "this is not allowed in the phone's current mode (a re-pair while armed cannot loosen the config)"
        }
        "insufficient_signatures" => "it needs another signature (in partner mode, both owner and partner)",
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
        _ => ui::ok("Accepted and applied."),
    }
    Ok(())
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
fn pull_config(link: &mut Link) -> Result<quitlock::config::Config, AnyError> {
    let answer = link.session.request("config")?;
    let Some(config) = answer.get("config") else {
        return Err("this phone has no config yet; enrol it first with `quitlock enrol`".into());
    };
    Ok(quitlock::config::Config::from_value(config)
        .map_err(|e| format!("the phone reported a config this tool cannot read: {e}"))?)
}

/// The owner key to sign with: the one named, or the only one there is.
fn pick_key(store: &KeyStore, name: Option<&str>) -> Result<quitlock::keystore::Entry, AnyError> {
    let mut keys = store.list()?;
    match name {
        Some(name) => keys
            .into_iter()
            .find(|e| e.name == name)
            .ok_or_else(|| format!("no key named '{name}' (see `quitlock key list`)").into()),
        None if keys.len() == 1 => Ok(keys.remove(0)),
        None if keys.is_empty() => {
            Err("no keys on this computer; create or import one first".into())
        }
        None => Err("more than one key on this computer; say which with --key <name>".into()),
    }
}

fn device_id_of(link: &Link) -> Result<[u8; bundle::DEVICE_ID_LEN], AnyError> {
    let mut device_id = [0u8; bundle::DEVICE_ID_LEN];
    hex::decode_to_slice(&link.session.hello.device_id, &mut device_id)
        .map_err(|_| "the phone reported a malformed device ID")?;
    Ok(device_id)
}

/// Sign a bundle of `bundle_type` for the connected phone with `owner`, then
/// send it (with `apk` after it, for an update) or write it to `to_file`.
fn sign_and_deliver(
    link: &mut Link,
    store: &KeyStore,
    owner: &quitlock::keystore::Entry,
    bundle_type: BundleType,
    body: Value,
    apk: Option<&[u8]>,
    to_file: Option<&Path>,
) -> Result<Option<BundleResult>, AnyError> {
    let created = now_ms()?;
    let payload = Payload {
        bundle_type,
        device_id: device_id_of(link)?,
        seq: created,
        expires: created + DAY_MS,
        body,
    };
    println!(
        "Signing with your key '{}'.",
        paint(Paint::Bold, &owner.name)
    );
    let signing_key = store.load(&owner.name, passphrase(false)?.as_bytes())?;
    let mut envelope = Envelope::new(payload.encode()?);
    envelope.sign(&signing_key);
    let bytes = envelope.encode();
    match to_file {
        Some(path) => {
            let all = match apk {
                Some(apk) => [bytes.as_slice(), apk].concat(),
                None => bytes,
            };
            write_new(path, &all)?;
            ui::ok(format!(
                "Wrote the signed bundle to {}. It expires in 24 hours.",
                path.display()
            ));
            println!("  Copy it to the phone and use Import bundle from file in QuitLock.");
            Ok(None)
        }
        None => {
            if let Some(apk) = apk {
                ui::waiting(format!("Sending {} bytes...", apk.len()));
            }
            let result = link.session.send_bundle(&bytes, apk)?;
            report(&result)?;
            Ok(Some(result))
        }
    }
}

/// Where an update's APK came from, for display.
struct ApkSource {
    apk: Vec<u8>,
    label: String,
}

fn fetch_from_github(repo: &str, tag: Option<&str>) -> Result<ApkSource, AnyError> {
    use quitlock::github::{checksum_for, Client};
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

fn status(link: &mut Link) -> Result<(), AnyError> {
    let status = link.session.request("status")?;
    let hello = link.session.hello.clone();
    let state = text_of(&status, "state");
    println!();
    println!("  {}", ui::state(state));
    println!();
    ui::field("Mode", text_of(&status, "mode"));
    ui::field("Delay", text_of(&status, "delay_tier").replace('_', " "));
    ui::field("DNS filter", text_of(&status, "dns_host"));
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
    if hello.pairing {
        println!();
        ui::info("The phone is waiting to pair a new key: run `quitlock enrol --key <name>`.");
    }
    println!();
    Ok(())
}

fn enrol(
    cli_adb: Option<&Path>,
    store: &KeyStore,
    key: &str,
    partner: Option<&str>,
    to_file: Option<PathBuf>,
) -> Result<(), AnyError> {
    let owner = store
        .list()?
        .into_iter()
        .find(|e| e.name == key)
        .ok_or_else(|| format!("no key named '{key}' (see `quitlock key list`)"))?;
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

    // With a phone connected, check it can be enrolled before asking for a passphrase.
    let mut link = match to_file {
        Some(_) => None,
        None => {
            let link = connect(cli_adb)?;
            let hello = &link.session.hello;
            if hello.state == "not_owner" {
                link.finish();
                return Err(
                    "QuitLock is installed on the phone but is not the device owner yet".into(),
                );
            }
            if hello.mode != "none" && !hello.pairing {
                link.finish();
                return Err("this phone already has keys enrolled. To replace them (for example, a lost key), tap \"Pair a new key\" on the phone first.".into());
            }
            Some(link)
        }
    };
    let re_pair = link.as_ref().is_some_and(|l| l.session.hello.pairing);
    let armed = link
        .as_ref()
        .is_some_and(|l| l.session.hello.state == "armed");

    // A re-pair keeps the phone's config: while armed, a different one that
    // loosens would be refused, since the new keys must not skip the delay.
    let config = match link.as_mut().filter(|_| re_pair).map(pull_config) {
        Some(Ok(config)) => config,
        Some(Err(e)) => {
            if let Some(link) = link {
                link.finish();
            }
            return Err(e);
        }
        None => quitlock::config::Config::default_config(),
    };

    let mut device_id = [0u8; bundle::DEVICE_ID_LEN];
    match link.as_ref().map(|l| l.session.hello.device_id.as_str()) {
        Some(existing) if !existing.is_empty() => hex::decode_to_slice(existing, &mut device_id)
            .map_err(|_| "the phone reported a malformed device ID")?,
        _ => getrandom::fill(&mut device_id).map_err(|_| "could not get random bytes")?,
    }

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

    if re_pair {
        ui::heading("Pair a new key");
        println!(
            "Your key '{}' replaces every key on the phone. The phone keeps its config.",
            paint(Paint::Bold, &owner.name)
        );
    } else {
        ui::heading("Enrol");
        println!(
            "This enrols your key '{}' as the owner key, with the default config.",
            paint(Paint::Bold, &owner.name)
        );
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
    let signing_key = match passphrase(false).and_then(|p| Ok(store.load(key, p.as_bytes())?)) {
        Ok(k) => k,
        Err(e) => {
            if let Some(link) = link {
                link.finish();
            }
            return Err(e);
        }
    };
    let mut envelope = Envelope::new(payload.encode()?);
    envelope.sign(&signing_key);
    let bytes = envelope.encode();

    match (to_file, link) {
        (Some(path), _) => {
            write_new(&path, &bytes)?;
            ui::ok(format!("Wrote the signed bundle to {}.", path.display()));
            println!("  Copy it to the phone and use Import bundle from file in QuitLock. It expires in 24 hours.");
        }
        (None, Some(link)) => {
            with_link(link, |link| {
                report(&link.session.send_bundle(&bytes, None)?)
            })?;
            if !armed && !re_pair {
                ui::info("Next: on the phone, open QuitLock and tap Arm when you are ready.");
            }
        }
        (None, None) => unreachable!("a session is opened whenever --to-file is absent"),
    }
    Ok(())
}

fn config_validate(file: &Path) -> Result<(), AnyError> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let config = quitlock::config::Config::from_toml(&text)
        .map_err(|e| format!("{}: {e}", file.display()))?;
    ui::ok(format!("{} is a valid config.", file.display()));
    ui::field("DNS filter", &config.dns_host);
    ui::field(
        "Delay",
        format!("{} ({})", config.tier_name(), config.tier_duration()),
    );
    ui::field("Installs", config.policy_name());
    ui::field(
        "App lists",
        format!(
            "{} blocked, {} allowed, {} allowed browsers, {} trusted installers",
            config.app_blocklist.len(),
            config.app_allowlist.len(),
            config.browser_allowlist.len(),
            config.trusted_installers.len()
        ),
    );
    let flag = |on: bool| {
        if on {
            paint(Paint::Green, "on")
        } else {
            paint(Paint::Yellow, "OFF")
        }
    };
    ui::field(
        "Chrome",
        format!(
            "SafeSearch {}, incognito blocking {}, {} blocked URLs, {} allowed URLs",
            flag(config.force_safesearch),
            flag(config.disable_incognito),
            config.url_blocklist.len(),
            config.url_allowlist.len()
        ),
    );
    println!(
        "{}",
        paint(
            Paint::Dim,
            "Domain lists apply inside Chrome only, and an allowlist entry cannot unblock a\ndomain that the DNS provider blocks."
        )
    );
    Ok(())
}

fn config_push(
    cli_adb: Option<&Path>,
    store: &KeyStore,
    file: &Path,
    key: Option<&str>,
    to_file: Option<PathBuf>,
) -> Result<(), AnyError> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let proposed = quitlock::config::Config::from_toml(&text)
        .map_err(|e| format!("{}: {e}", file.display()))?;
    let owner = pick_key(store, key)?;

    // The diff needs the phone's current config, so a session comes first.
    with_link(connect(cli_adb)?, |link| {
        let current = pull_config(link)?;
        let hello = link.session.hello.clone();
        let changes = quitlock::config::diff(&current, &proposed);
        if changes.is_empty() {
            ui::ok("The phone already has exactly this config. Nothing to send.");
            return Ok(());
        }
        let tightening = changes.iter().all(|c| c.tightening);
        ui::heading("Changes to the phone's config");
        for change in &changes {
            println!("  {}  {}", ui::change_tag(change.tightening), change.text);
        }
        let armed = hello.state == "armed";
        if !armed {
            ui::info(
                "The phone is not armed, so nothing is enforced yet and this applies at once.",
            );
        } else if tightening {
            ui::info("Every change tightens, so this applies at once.");
        } else {
            ui::info(format!(
                "At least one change loosens, so the whole change waits out the phone's delay: {}.",
                paint(
                    Paint::Yellow,
                    format!("{} ({})", current.tier_name(), current.tier_duration())
                )
            ));
            println!("  It can be cancelled on the phone until then.");
        }
        if armed && !tightening && hello.mode == "partner" {
            return Err("this phone is in partner mode, where a loosening change needs the partner's signature too. That flow (`quitlock partner sign`) is not built yet.".into());
        }
        sign_and_deliver(
            link,
            store,
            &owner,
            BundleType::Config,
            Value::object([("config", proposed.to_value())]),
            None,
            to_file.as_deref(),
        )?;
        Ok(())
    })
}

fn exit_request(
    cli_adb: Option<&Path>,
    store: &KeyStore,
    key: Option<&str>,
    to_file: Option<PathBuf>,
) -> Result<(), AnyError> {
    let owner = pick_key(store, key)?;
    with_link(connect(cli_adb)?, |link| {
        let hello = link.session.hello.clone();
        if hello.state == "not_owner" || hello.mode == "none" {
            return Err("this phone has no keys enrolled; there is nothing to sign an exit for. If it is not armed, use Remove now on the phone.".into());
        }
        if hello.state == "armed" && hello.mode == "partner" {
            return Err("this phone is in partner mode, where an exit needs the partner's signature too. That flow (`quitlock partner sign`) is not built yet.".into());
        }
        ui::heading("Exit");
        println!("QuitLock will undo all of its settings and stop being the device owner.");
        if hello.state == "armed" {
            let current = pull_config(link)?;
            ui::info(format!(
                "The phone is armed, so this waits out its delay: {}.",
                paint(
                    Paint::Yellow,
                    format!("{} ({})", current.tier_name(), current.tier_duration())
                )
            ));
            println!(
                "  It can be cancelled on the phone until then, and protection stays on meanwhile."
            );
        } else {
            ui::info("The phone is not armed, so this happens at once.");
        }
        sign_and_deliver(
            link,
            store,
            &owner,
            BundleType::Exit,
            Value::object::<String>([]),
            None,
            to_file.as_deref(),
        )?;
        Ok(())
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
    let adb = cli.adb.as_deref();

    match cli.command {
        Command::Key(KeyCommand::New { name }) => {
            println!(
                "Choose a passphrase for the new key '{}'.",
                paint(Paint::Bold, &name)
            );
            println!("There is no way to recover a forgotten passphrase. If the key is lost, tap");
            println!("\"Pair a new key\" on the phone and enrol a new one.");
            let entry = store.create(&name, passphrase(true)?.as_bytes(), KdfParams::DEFAULT)?;
            ui::ok(format!(
                "Created key '{}' in {}",
                entry.name,
                store.dir().display()
            ));
            ui::field("Public key", hex::encode(entry.public_key));
            ui::field("Key ID", hex::encode(entry.key_id));
            ui::info(format!(
                "Back it up with: quitlock key export {name} <file>"
            ));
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
                ui::field("Key ID", hex::encode(entry.key_id));
            }
        }
        Command::Key(KeyCommand::Export { name, file }) => {
            store.export(&name, &file)?;
            ui::ok(format!(
                "Wrote the encrypted key '{name}' to {}",
                file.display()
            ));
            println!("It is still protected by its passphrase. To share a key with a partner,");
            println!("send only the public key shown by `quitlock key list`, never this file.");
        }
        Command::Key(KeyCommand::Import { name, file }) => {
            let entry = store.import(&name, &file)?;
            ui::ok(format!(
                "Imported key '{}' (key ID {})",
                entry.name,
                hex::encode(entry.key_id)
            ));
        }
        Command::Provision { check: true, .. } => provision::check(adb)?,
        Command::Provision {
            check: false,
            apk,
            github,
            tag,
            repo,
            key,
            partner,
        } => {
            if !github && (tag.is_some() || repo.is_some()) {
                return Err("--tag and --repo go with --github".into());
            }
            // Before touching the phone: the key must exist.
            let owner = pick_key(&store, key.as_deref())?;
            let mut source = || -> Result<ApkSource, AnyError> {
                match (&apk, github) {
                    (Some(path), _) => Ok(ApkSource {
                        apk: std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?,
                        label: format!("file {}", path.display()),
                    }),
                    (None, true) => fetch_from_github(
                        repo.as_deref().unwrap_or(quitlock::github::DEFAULT_REPO),
                        tag.as_deref(),
                    ),
                    (None, false) => Err("give the QuitLock APK to install, or --github".into()),
                }
            };
            provision::run(
                adb,
                &store,
                provision::Options {
                    key: owner.name,
                    partner,
                },
                &mut source,
            )?;
        }
        Command::Status => with_link(connect(adb)?, status)?,
        Command::Dash => quitlock::tui::run(cli.adb.clone())?,
        Command::Enrol {
            key,
            partner,
            to_file,
        } => enrol(adb, &store, &key, partner.as_deref(), to_file)?,
        Command::Config(ConfigCommand::Init { file }) => {
            write_new(
                &file,
                quitlock::config::Config::default_config()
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
            let config = with_link(connect(adb)?, pull_config)?;
            for key in &config.unknown_keys {
                ui::warn(format!("the phone's config has a setting this tool does not know: {key}. It is not in the output."));
            }
            match file {
                Some(path) => {
                    write_new(&path, config.to_toml().as_bytes())?;
                    ui::ok(format!("Wrote the phone's config to {}.", path.display()));
                }
                None => print!("{}", config.to_toml()),
            }
        }
        Command::Config(ConfigCommand::Push { file, key, to_file }) => {
            config_push(adb, &store, &file, key.as_deref(), to_file)?
        }
        Command::Exit(ExitCommand::Request { key, to_file }) => {
            exit_request(adb, &store, key.as_deref(), to_file)?
        }
        Command::Log(LogCommand::Pull { out, last }) => {
            let lines = with_link(connect(adb)?, |link| Ok(link.session.fetch_log()?))?;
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
            with_link(connect(adb)?, |link| {
                report(
                    &link
                        .session
                        .send_bundle(envelope_bytes, is_update.then_some(rest))?,
                )
            })?;
        }
        Command::Inspect { bundle } => {
            let bytes = std::fs::read(&bundle).map_err(|e| format!("{}: {e}", bundle.display()))?;
            let known: Vec<KnownKey> = store
                .list()?
                .into_iter()
                .map(|e| KnownKey {
                    label: format!("your key '{}'", e.name),
                    public_key: e.public_key,
                })
                .collect();
            print!("{}", inspect::describe(&bytes, &known, now_ms()?)?);
        }
        Command::Update {
            apk,
            github,
            tag,
            repo,
            key,
            to_file,
        } => {
            // clap's `requires` does not work against a boolean flag, so check here.
            if !github && (tag.is_some() || repo.is_some()) {
                return Err("--tag and --repo go with --github".into());
            }
            let owner = pick_key(&store, key.as_deref())?;
            let source = match apk {
                Some(path) => ApkSource {
                    apk: std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?,
                    label: format!("file {}", path.display()),
                },
                None if github => fetch_from_github(
                    repo.as_deref().unwrap_or(quitlock::github::DEFAULT_REPO),
                    tag.as_deref(),
                )?,
                None => unreachable!("clap requires an APK or --github"),
            };
            update(adb, &store, &owner, source, to_file)?;
        }
    }
    Ok(())
}

fn update(
    adb: Option<&Path>,
    store: &KeyStore,
    owner: &quitlock::keystore::Entry,
    source: ApkSource,
    to_file: Option<PathBuf>,
) -> Result<(), AnyError> {
    let apk = source.apk;
    if apk.len() as u64 > quitlock::github::MAX_APK {
        return Err(format!(
            "the APK is {} bytes; the phone accepts at most {}",
            apk.len(),
            quitlock::github::MAX_APK
        )
        .into());
    }
    let signer = quitlock::apk::signer_cert_sha256(&apk)?;
    let hash: [u8; 32] = sha2::Sha256::digest(&apk).into();
    let release_cert = quitlock::apk::release_cert_sha256();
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

    with_link(connect(adb)?, |link| {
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
        if armed && hello.mode == "partner" {
            return Err("this phone is in partner mode, where an update needs the partner's signature too. That flow (`quitlock partner sign`) is not built yet.".into());
        }
        if armed {
            let current = pull_config(link)?;
            ui::info(format!(
                "The phone is armed, so the update waits out its delay: {}.",
                paint(
                    Paint::Yellow,
                    format!("{} ({})", current.tier_name(), current.tier_duration())
                )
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
            store,
            owner,
            BundleType::Update,
            body,
            Some(&apk),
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
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            ui::error(e);
            ExitCode::FAILURE
        }
    }
}
