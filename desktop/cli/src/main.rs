//! `quitlock`, the command line (docs/src/guide/cli-reference.md). The
//! arguments are in `args.rs` and each command's work in a module of its
//! own; this file connects, signs and sends, and dispatches in `run`.

use std::path::Path;
use std::process::ExitCode;

use clap::Parser;
use quitlock_core::bundle::{self, Body, Envelope};
use quitlock_core::cjson::Value;
use quitlock_core::files::{now_ms, read_config, replace_file, write_new};
use quitlock_core::inspect::{self, fingerprint};
use quitlock_core::keys::{self, Signer};
use quitlock_core::keystore::KeyStore;
use quitlock_core::link::{self, Link, Reach};
use quitlock_core::phone::{
    Outgoing, PARTNER_DAYS, device_id_of, phone_lock_kind, pull_config, roles,
};
use quitlock_core::release::ApkSource;
use quitlock_core::session::BundleResult;
use quitlock_core::wifi::links::Links;
use ui::{Paint, paint};

mod args;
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
mod wifi;

use args::{
    Cli, Command, ConfigCommand, ExitCommand, KeyCommand, LogCommand, PartnerCommand,
    PhoneSecretCommand,
};
use config::{
    check_dns_host, check_dns_hosts, config_edit, config_push, config_rows, config_validate,
    confirm_config, push_config, show_config,
};
use enrol::enrol;
use exit::exit_request;
use key_change::{KeyChange, key_change};
use key_files::{create_key, restore_key, show_phrase, unlock, unlock_with_secret, unlocked};
use log::show_log;
use offline::{Offline, deliver_offline, offline_target, parse_device_id};
use status::status;
use update::update;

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
    let (transport, address) = wifi::transport(cli.transport.into(), cli.address.as_deref())?;
    let reach = &Reach {
        adb: cli.adb.clone(),
        transport,
        links: Some(Links::beside(&store)),
        address,
        no_search: false,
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
                check_dns_hosts(config);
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
                &mut || source.resolve(true),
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
                check_dns_hosts(config);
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
        Command::Wifi(command) => wifi::run(reach, &store, command)?,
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
            reinstall,
        } => {
            source.check()?;
            let offline = offline_target(to_file.as_deref(), device_id.as_deref())?;
            let source = source.resolve(false)?;
            let owner = signer(&store, key.as_deref(), draft)?;
            update(reach, owner.as_ref(), source, to_file, offline, reinstall)?;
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
