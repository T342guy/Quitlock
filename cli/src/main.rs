use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use std::net::TcpStream;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand};
use quitlock::adb::{Adb, DeviceState};
use quitlock::bundle::{self, Body, BundleType, Envelope, Payload};
use quitlock::cjson::Value;
use quitlock::inspect::{self, KnownKey};
use quitlock::keyfile::KdfParams;
use quitlock::keystore::KeyStore;
use quitlock::session::{BundleResult, Session};
use sha2::Digest;
use zeroize::Zeroizing;

#[derive(Parser)]
#[command(
    name = "quitlock",
    version,
    about = "Set up a QuitLock phone and authorise changes to it over USB.",
    long_about = "Set up a QuitLock phone and authorise changes to it over USB.\n\n\
        Commands that reach the phone need a session: on the phone, open QuitLock and\n\
        tap Connect to PC. Not every command exists yet; see docs/PROGRESS.md."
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
    /// Show the phone's state, mode and self-check result
    Status,
    /// Enrol keys and the default config on a phone that has none
    ///
    /// The phone must be set up as device owner and not armed. This is the
    /// enrolment step of `provision`, usable on its own.
    Enrol {
        /// Name of your owner key (see `quitlock key list`)
        #[arg(long, value_name = "NAME")]
        key: String,
        /// Partner's public key, 64 hex characters. Turns on partner mode.
        #[arg(long, value_name = "HEX")]
        partner: Option<String>,
        /// Write the signed bundle to a file instead of sending it
        #[arg(long, value_name = "PATH")]
        to_file: Option<PathBuf>,
    },
    /// Create and check config files
    #[command(subcommand)]
    Config(ConfigCommand),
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

const RELEASE_SOCKET: &str = "org.quitlock.app.session";
const DEV_SOCKET: &str = "org.quitlock.app.dev.session";
/// How long to wait for the user to tap Connect to PC.
const CONNECT_WAIT: Duration = Duration::from_secs(300);

fn now_ms() -> Result<u64, AnyError> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64)
}

/// An open session, with the adb port forward that carries it.
struct Link {
    session: Session<TcpStream>,
    adb: Adb,
    port: u16,
}

impl Link {
    fn finish(self) {
        self.session.finish();
        self.adb.remove_forward(self.port);
    }
}

/// Reach the app over adb. If no session is open yet, say what to do once and wait.
fn connect(adb_path: Option<&std::path::Path>) -> Result<Link, AnyError> {
    let mut adb = Adb::new(adb_path);
    let started = Instant::now();
    let mut told_connect = false;
    let mut told_authorise = false;
    loop {
        let devices = adb.devices()?;
        let ready: Vec<_> = devices
            .iter()
            .filter(|d| d.state == DeviceState::Device)
            .collect();
        if ready.len() > 1 {
            return Err(
                "more than one phone or emulator is connected; leave only one plugged in".into(),
            );
        }
        if let Some(device) = ready.first() {
            adb.select(&device.serial);
            for name in [RELEASE_SOCKET, DEV_SOCKET] {
                let Ok(port) = adb.forward_abstract(name) else {
                    continue;
                };
                let attempt = TcpStream::connect(("127.0.0.1", port)).and_then(|stream| {
                    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
                    stream.set_nodelay(true)?;
                    Ok(stream)
                });
                match attempt
                    .map_err(quitlock::session::Error::from)
                    .and_then(Session::start)
                {
                    Ok(session) => return Ok(Link { session, adb, port }),
                    // Nothing listening yet: no session is open on the phone.
                    Err(quitlock::session::Error::Closed | quitlock::session::Error::Io(_)) => {
                        adb.remove_forward(port)
                    }
                    Err(e) => {
                        adb.remove_forward(port);
                        return Err(e.into());
                    }
                }
            }
        } else if devices.iter().any(|d| d.state == DeviceState::Unauthorized) && !told_authorise {
            eprintln!("The phone is asking whether to allow USB debugging from this computer.");
            eprintln!(
                "Accept the prompt on the phone and tick \"Always allow from this computer\"."
            );
            told_authorise = true;
        }
        if !told_connect {
            eprintln!("On the phone, open QuitLock and tap Connect to PC. Waiting...");
            told_connect = true;
        }
        if started.elapsed() > CONNECT_WAIT {
            return Err("gave up waiting for a session. If adb will not work on this computer, use --to-file and import the file on the phone.".into());
        }
        std::thread::sleep(Duration::from_millis(700));
    }
}

fn warn_if_dev(link: &Link) {
    if link.session.hello.build == "dev" {
        eprintln!("warning: this phone runs a DEV build of QuitLock. It can be removed instantly");
        eprintln!("         and is not for real use. Install the release build for that.");
    }
}

fn explain(code: &str) -> &'static str {
    match code {
        "malformed" => "the phone could not read it as a QuitLock bundle",
        "unsupported_version" | "unsupported_type" => {
            "it was made for a different version of QuitLock"
        }
        "missing_signature" => "it carries no signature",
        "unknown_key" => "it is signed by a key this phone does not have enrolled",
        "bad_signature" => "a signature on it is not valid",
        "wrong_device" => "it was made for a different phone",
        "expired" => "it has expired; create it again",
        "stale_sequence" => "it is not newer than the last change this phone accepted",
        "sequence_in_future" => {
            "its date is more than a day ahead of the phone's clock; check this computer's clock"
        }
        "wrong_state" => "the phone is not in a state where this is possible",
        "not_permitted" => "this action does not exist in the phone's current mode",
        "insufficient_signatures" => {
            "it needs another signature (in partner mode, both owner and partner)"
        }
        "invalid_config" => "the config in it is not valid",
        "pending_action_exists" => {
            "another change is already counting down on the phone; cancel it or wait"
        }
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
        (Some("delayed"), Some(deadline)) => println!(
            "Accepted. It takes effect after the phone's delay, at about {}. It can be cancelled on the phone until then.",
            inspect::format_time(deadline)
        ),
        (Some("delayed"), None) => println!("Accepted. It takes effect after the phone's delay."),
        _ => println!("Accepted and applied."),
    }
    Ok(())
}

fn write_new(path: &std::path::Path, bytes: &[u8]) -> Result<(), AnyError> {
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
    eprintln!(
        "Asking GitHub for {} of {repo}...",
        tag.map_or("the latest release".to_string(), |t| format!("release {t}"))
    );
    let release = client.release(tag)?;
    if release.prerelease {
        eprintln!("note: {} is marked as a pre-release.", release.tag);
    }
    eprintln!(
        "Downloading {} ({} bytes)...",
        release.apk.name, release.apk.size
    );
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

fn run(cli: Cli) -> Result<(), AnyError> {
    let store = KeyStore::at(match cli.key_dir {
        Some(dir) => dir,
        None => KeyStore::default_dir()?,
    });

    match cli.command {
        Command::Key(KeyCommand::New { name }) => {
            println!("Choose a passphrase for the new key '{name}'.");
            println!("There is no way to recover a forgotten passphrase. If the key is lost, the");
            println!("phone's keyless key replacement (after its delay) is the way back.");
            let entry = store.create(&name, passphrase(true)?.as_bytes(), KdfParams::DEFAULT)?;
            println!("Created key '{}' in {}", entry.name, store.dir().display());
            println!("  Public key: {}", hex::encode(entry.public_key));
            println!("  Key ID:     {}", hex::encode(entry.key_id));
            println!("Back it up with: quitlock key export {name} <file>");
        }
        Command::Key(KeyCommand::List) => {
            let entries = store.list()?;
            if entries.is_empty() {
                println!(
                    "No keys in {}. Create one with: quitlock key new <name>",
                    store.dir().display()
                );
            }
            for entry in entries {
                println!("{}", entry.name);
                println!("  Public key: {}", hex::encode(entry.public_key));
                println!("  Key ID:     {}", hex::encode(entry.key_id));
            }
        }
        Command::Key(KeyCommand::Export { name, file }) => {
            store.export(&name, &file)?;
            println!("Wrote the encrypted key '{name}' to {}", file.display());
            println!("It is still protected by its passphrase. To share a key with a partner,");
            println!("send only the public key shown by `quitlock key list`, never this file.");
        }
        Command::Key(KeyCommand::Import { name, file }) => {
            let entry = store.import(&name, &file)?;
            println!(
                "Imported key '{}' (key ID {})",
                entry.name,
                hex::encode(entry.key_id)
            );
        }
        Command::Status => {
            let mut link = connect(cli.adb.as_deref())?;
            warn_if_dev(&link);
            let status = link.session.request("status")?;
            let hello = link.session.hello.clone();
            link.finish();
            println!("State:      {}", text_of(&status, "state"));
            println!("Mode:       {}", text_of(&status, "mode"));
            println!("DNS filter: {}", text_of(&status, "dns_host"));
            println!(
                "Device ID:  {}",
                if hello.device_id.is_empty() {
                    "(not enrolled)"
                } else {
                    &hello.device_id
                }
            );
            println!("App:        {} ({} build)", hello.app_version, hello.build);
            match status.get("self_check") {
                _ if text_of(&status, "state") != "armed" => {
                    println!("Self-check: nothing is enforced (not armed)")
                }
                Some(Value::Array(problems)) if problems.is_empty() => {
                    println!("Self-check: all policies in place")
                }
                Some(Value::Array(problems)) => {
                    println!("Self-check: problems found");
                    for problem in problems {
                        if let Value::String(text) = problem {
                            println!("  - {text}");
                        }
                    }
                }
                _ => println!("Self-check: (not reported)"),
            }
            match status.get("pending") {
                None => println!("Pending:    nothing"),
                Some(pending) => {
                    let what = match text_of(pending, "kind") {
                        "config" => "a config change that loosens protection",
                        "key_add" => "adding an owner key",
                        "key_remove" => "removing a key",
                        "exit" | "keyless_exit" => "removing QuitLock",
                        "key_replacement" => "replacing all keys",
                        "update" => "installing an app update",
                        other => other,
                    };
                    let when = match pending.get("deadline") {
                        Some(Value::Int(deadline)) => inspect::format_time(*deadline),
                        _ => "(not reported)".to_string(),
                    };
                    println!("Pending:    {what}; takes effect at about {when}");
                    println!("            It can be cancelled on the phone until then.");
                }
            }
        }
        Command::Enrol {
            key,
            partner,
            to_file,
        } => {
            let owner = store
                .list()?
                .into_iter()
                .find(|e| e.name == key)
                .ok_or_else(|| format!("no key named '{key}' (see `quitlock key list`)"))?;
            let partner_key = match &partner {
                None => None,
                Some(hex_text) => {
                    let bytes: [u8; 32] = hex::decode(hex_text)
                        .ok()
                        .and_then(|b| b.try_into().ok())
                        .ok_or("--partner must be a public key of 64 hex characters")?;
                    if bytes == owner.public_key {
                        return Err(
                            "the partner key must be a different key from the owner key".into()
                        );
                    }
                    Some(bytes)
                }
            };

            // With a phone connected, check it can be enrolled before asking for a passphrase.
            let link = match to_file {
                Some(_) => None,
                None => {
                    let link = connect(cli.adb.as_deref())?;
                    warn_if_dev(&link);
                    let hello = &link.session.hello;
                    if hello.mode != "none" {
                        link.finish();
                        return Err("this phone already has keys enrolled. If the key is lost, use Request key replacement on the phone.".into());
                    }
                    if hello.state == "not_owner" {
                        link.finish();
                        return Err(
                            "QuitLock is installed on the phone but is not the device owner yet"
                                .into(),
                        );
                    }
                    // Armed with no keys: a key replacement has completed and
                    // the phone is waiting for exactly this.
                    if hello.state == "armed" {
                        println!("This phone has completed a key replacement and is waiting for a new enrolment.");
                    }
                    Some(link)
                }
            };

            let mut device_id = [0u8; bundle::DEVICE_ID_LEN];
            match link.as_ref().map(|l| l.session.hello.device_id.as_str()) {
                Some(existing) if !existing.is_empty() => {
                    hex::decode_to_slice(existing, &mut device_id)
                        .map_err(|_| "the phone reported a malformed device ID")?
                }
                _ => getrandom::fill(&mut device_id).map_err(|_| "could not get random bytes")?,
            }

            let mut body = vec![
                ("device_id", Value::string(hex::encode(device_id))),
                (
                    "owner_keys",
                    Value::strings([hex::encode(owner.public_key)]),
                ),
                (
                    "config",
                    quitlock::config::Config::default_config().to_value(),
                ),
            ];
            if let Some(partner_key) = partner_key {
                body.push(("partner_key", Value::string(hex::encode(partner_key))));
            }
            let created = now_ms()?;
            let payload = Payload {
                bundle_type: BundleType::Enrol,
                device_id,
                seq: created,
                expires: created + 24 * 60 * 60 * 1000,
                body: Value::object(body),
            };

            println!(
                "This enrols your key '{}' as the owner key, with the default config.",
                owner.name
            );
            match partner_key {
                Some(_) => println!("It also enrols a partner key: loosening changes will then need both signatures."),
                None => println!("Solo mode: no partner key."),
            }
            let rearming = link
                .as_ref()
                .is_some_and(|l| l.session.hello.state == "armed");
            if rearming {
                println!("The phone stays armed. The config in this enrolment (the defaults) replaces its current one.");
            } else {
                println!("Nothing is enforced until you arm QuitLock on the phone.");
            }
            let signing_key = store.load(&key, passphrase(false)?.as_bytes())?;
            let mut envelope = Envelope::new(payload.encode()?);
            envelope.sign(&signing_key);
            let bytes = envelope.encode();

            match (to_file, link) {
                (Some(path), _) => {
                    std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&path)
                        .and_then(|mut f| std::io::Write::write_all(&mut f, &bytes))
                        .map_err(|e| format!("{}: {e}", path.display()))?;
                    println!("Wrote the signed bundle to {}.", path.display());
                    println!("Copy it to the phone and use Import bundle from file in QuitLock. It expires in 24 hours.");
                }
                (None, Some(mut link)) => {
                    let result = link.session.send_bundle(&bytes, None);
                    link.finish();
                    report(&result?)?;
                    if !rearming {
                        println!(
                            "Next: on the phone, open QuitLock and tap Arm when you are ready."
                        );
                    }
                }
                (None, None) => unreachable!("a session is opened whenever --to-file is absent"),
            }
        }
        Command::Config(ConfigCommand::Init { file }) => {
            let text = quitlock::config::Config::default_config().to_toml();
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&file)
                .and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()))
                .map_err(|e| format!("{}: {e}", file.display()))?;
            println!(
                "Wrote the default config to {}. Edit it, then check it with:",
                file.display()
            );
            println!("  quitlock config validate {}", file.display());
        }
        Command::Config(ConfigCommand::Validate { file }) => {
            let text =
                std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let config = quitlock::config::Config::from_toml(&text)
                .map_err(|e| format!("{}: {e}", file.display()))?;
            println!("{} is a valid config.", file.display());
            println!("  DNS filter host:    {}", config.dns_host);
            println!(
                "  Delay:              {} ({})",
                config.tier_name(),
                config.tier_duration()
            );
            println!("  App install policy: {}", config.policy_name());
            println!(
                "  App lists:          {} blocked, {} allowed, {} allowed browsers, {} trusted installers",
                config.app_blocklist.len(),
                config.app_allowlist.len(),
                config.browser_allowlist.len(),
                config.trusted_installers.len()
            );
            println!(
                "  Chrome:             SafeSearch {}, incognito blocking {}, {} blocked URLs, {} allowed URLs",
                if config.force_safesearch { "on" } else { "OFF" },
                if config.disable_incognito { "on" } else { "OFF" },
                config.url_blocklist.len(),
                config.url_allowlist.len()
            );
            println!(
                "Domain lists apply inside Chrome only, and an allowlist entry cannot unblock a"
            );
            println!("domain that the DNS provider blocks.");
        }
        Command::Config(ConfigCommand::Pull { file }) => {
            let mut link = connect(cli.adb.as_deref())?;
            warn_if_dev(&link);
            let config = pull_config(&mut link);
            link.finish();
            let config = config?;
            for key in &config.unknown_keys {
                eprintln!("warning: the phone's config has a setting this tool does not know: {key}. It is not in the output.");
            }
            match file {
                Some(path) => {
                    write_new(&path, config.to_toml().as_bytes())?;
                    println!("Wrote the phone's config to {}.", path.display());
                }
                None => print!("{}", config.to_toml()),
            }
        }
        Command::Config(ConfigCommand::Push { file, key, to_file }) => {
            let text =
                std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let proposed = quitlock::config::Config::from_toml(&text)
                .map_err(|e| format!("{}: {e}", file.display()))?;
            let owner = pick_key(&store, key.as_deref())?;

            // The diff needs the phone's current config, so a session comes first.
            let mut link = connect(cli.adb.as_deref())?;
            warn_if_dev(&link);
            let current = match pull_config(&mut link) {
                Ok(current) => current,
                Err(e) => {
                    link.finish();
                    return Err(e);
                }
            };
            let hello = link.session.hello.clone();
            let changes = quitlock::config::diff(&current, &proposed);
            if changes.is_empty() {
                link.finish();
                println!("The phone already has exactly this config. Nothing to send.");
                return Ok(());
            }
            let tightening = changes.iter().all(|c| c.tightening);
            println!("Changes to the phone's config:");
            for change in &changes {
                println!(
                    "  [{}] {}",
                    if change.tightening {
                        "tightens"
                    } else {
                        "LOOSENS "
                    },
                    change.text
                );
            }
            let armed = hello.state == "armed";
            if !armed {
                println!(
                    "The phone is not armed, so nothing is enforced yet and this applies at once."
                );
            } else if tightening {
                println!("Every change tightens, so this applies at once.");
            } else {
                println!(
                    "At least one change loosens, so the whole change waits out the phone's delay: {} ({}).",
                    current.tier_name(),
                    current.tier_duration()
                );
                println!("It can be cancelled on the phone until then.");
            }
            if armed && !tightening && hello.mode == "partner" {
                link.finish();
                return Err("this phone is in partner mode, where a loosening change needs the partner's signature too. That flow (`quitlock partner sign`) is not built yet.".into());
            }

            let mut device_id = [0u8; bundle::DEVICE_ID_LEN];
            hex::decode_to_slice(&hello.device_id, &mut device_id)
                .map_err(|_| "the phone reported a malformed device ID")?;
            let created = now_ms()?;
            let payload = Payload {
                bundle_type: BundleType::Config,
                device_id,
                seq: created,
                expires: created + 24 * 60 * 60 * 1000,
                body: Value::object([("config", proposed.to_value())]),
            };
            println!("Signing with your key '{}'.", owner.name);
            let signing_key =
                match passphrase(false).and_then(|p| Ok(store.load(&owner.name, p.as_bytes())?)) {
                    Ok(signing_key) => signing_key,
                    Err(e) => {
                        link.finish();
                        return Err(e);
                    }
                };
            let mut envelope = Envelope::new(payload.encode()?);
            envelope.sign(&signing_key);
            let bytes = envelope.encode();
            match to_file {
                Some(path) => {
                    link.finish();
                    write_new(&path, &bytes)?;
                    println!(
                        "Wrote the signed bundle to {}. It expires in 24 hours.",
                        path.display()
                    );
                }
                None => {
                    let result = link.session.send_bundle(&bytes, None);
                    link.finish();
                    report(&result?)?;
                }
            }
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
            let mut link = connect(cli.adb.as_deref())?;
            warn_if_dev(&link);
            let envelope_bytes = &bytes[..bytes.len() - rest.len()];
            let result = link
                .session
                .send_bundle(envelope_bytes, is_update.then_some(rest));
            link.finish();
            report(&result?)?;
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
            update(&cli.adb, &store, &owner, source, to_file)?;
        }
    }
    Ok(())
}

fn update(
    adb: &Option<PathBuf>,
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
    println!("App update from {}", source.label);
    println!("  Size:        {} bytes", apk.len());
    println!("  SHA-256:     {}", hex::encode(hash));
    println!("  Signed by:   certificate {}", hex::encode(signer));
    match release_cert {
        Some(release) if release == signer => {
            println!("               (the QuitLock release certificate)")
        }
        Some(_) => println!("               (NOT the QuitLock release certificate)"),
        None => {
            eprintln!(
                "warning: this CLI was built without the release certificate, so it cannot tell"
            );
            eprintln!(
                "         who signed the APK. The phone still refuses an APK not signed like the"
            );
            eprintln!("         app it has.");
        }
    }

    let mut link = connect(adb.as_deref())?;
    warn_if_dev(&link);
    let hello = link.session.hello.clone();
    let refuse = |link: Link, text: &str| -> Result<(), AnyError> {
        link.finish();
        Err(text.to_string().into())
    };
    if hello.state == "not_owner" || hello.mode == "none" {
        return refuse(link, "this phone has no keys enrolled; there is nothing to sign an update for. Enrol it first with `quitlock enrol`.");
    }
    if hello.build == "release" && release_cert.is_some_and(|r| r != signer) {
        return refuse(link, "the phone runs the release build, and this APK is not signed with the release certificate. The phone would refuse it.");
    }
    if hello.build == "dev" {
        eprintln!(
            "warning: a dev build is marked test-only, and Android does not let a test-only app"
        );
        eprintln!(
            "         update itself. The phone will accept this update, but the install will"
        );
        eprintln!(
            "         fail when it runs. To update a dev build, use `adb install -t -r` instead."
        );
    }
    let armed = hello.state == "armed";
    if armed && hello.mode == "partner" {
        return refuse(link, "this phone is in partner mode, where an update needs the partner's signature too. That flow (`quitlock partner sign`) is not built yet.");
    }
    if armed {
        let current = match pull_config(&mut link) {
            Ok(current) => current,
            Err(e) => {
                link.finish();
                return Err(e);
            }
        };
        println!(
            "The phone is armed, so the update waits out its delay: {} ({}).",
            current.tier_name(),
            current.tier_duration()
        );
        println!("It can be cancelled on the phone until then.");
    } else {
        println!("The phone is not armed, so the update installs at once and the app restarts.");
    }

    let mut device_id = [0u8; bundle::DEVICE_ID_LEN];
    hex::decode_to_slice(&hello.device_id, &mut device_id)
        .map_err(|_| "the phone reported a malformed device ID")?;
    let created = now_ms()?;
    let payload = Payload {
        bundle_type: BundleType::Update,
        device_id,
        seq: created,
        expires: created + 24 * 60 * 60 * 1000,
        body: Value::object([
            ("apk_sha256", Value::string(hex::encode(hash))),
            ("apk_size", Value::Int(apk.len() as u64)),
        ]),
    };
    println!("Signing with your key '{}'.", owner.name);
    let signing_key =
        match passphrase(false).and_then(|p| Ok(store.load(&owner.name, p.as_bytes())?)) {
            Ok(signing_key) => signing_key,
            Err(e) => {
                link.finish();
                return Err(e);
            }
        };
    let mut envelope = Envelope::new(payload.encode()?);
    envelope.sign(&signing_key);
    let bytes = envelope.encode();
    match to_file {
        Some(path) => {
            link.finish();
            write_new(&path, &[bytes.as_slice(), &apk].concat())?;
            println!(
                "Wrote the signed update, with the APK, to {}. It expires in 24 hours.",
                path.display()
            );
        }
        None => {
            println!("Sending {} bytes...", apk.len());
            let result = link.session.send_bundle(&bytes, Some(&apk));
            link.finish();
            let result = result?;
            report(&result)?;
            if result.effect.as_deref() == Some("immediate") {
                println!("The phone is installing it now. QuitLock restarts on the phone when it is done.");
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
