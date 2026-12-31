//! `quitlock config`: validate, show, edit and push the phone's settings,
//! checking a new DNS filter host from this computer first
//! (docs/src/design/config.md).

use std::path::{Path, PathBuf};

use quitlock_core::bundle::BundleType;
use quitlock_core::cjson::Value;
use quitlock_core::files::{read_config, write_new};
use quitlock_core::keys::Signer;
use quitlock_core::keystore::KeyStore;
use quitlock_core::link::{Link, Reach};
use quitlock_core::phone::{Outgoing, pull_config};

use crate::ui::{self, Paint, paint};
use crate::{AnyError, Offline, connect, deliver_offline, sign_and_deliver, signer, with_link};

/// Check from this computer that the DNS filter host answers DNS over TLS,
/// and say so. The phone checks only when it switches to the host: when
/// arming, which then fails, or on an armed phone, which then has no DNS.
/// False when it did not answer.
pub(crate) fn check_dns_host(host: &str) -> bool {
    check_host(
        "DNS filter",
        host,
        &[
            "The phone would refuse to arm with it, and an armed phone would have no",
            "working internet. Check the name. (If this computer blocks port 853, the",
            "phone may still reach it.)",
        ],
    )
}

/// The same for the fallback filter, which the phone tries only when the
/// DNS filter does not answer. False when it did not answer.
pub(crate) fn check_fallback_host(host: &str) -> bool {
    check_host(
        "fallback DNS filter",
        host,
        &[
            "The phone would switch to it when the DNS filter does not answer, find that",
            "it does not answer either, and go back. Check the name. (If this computer",
            "blocks port 853, the phone may still reach it.)",
        ],
    )
}

/// Check both DNS filter hosts of `config` and say how each did.
pub(crate) fn check_dns_hosts(config: &quitlock_core::config::Config) {
    check_dns_host(&config.dns_host);
    if let Some(fallback) = &config.dns_fallback {
        check_fallback_host(fallback);
    }
}

fn check_host(what: &str, host: &str, explain: &[&str]) -> bool {
    match ui::spin(&format!("Checking the {what} {host}"), || {
        quitlock_core::dnscheck::check(host)
    }) {
        Ok(()) => {
            ui::ok(format!("The {what} {host} answers."));
            true
        }
        Err(why) => {
            ui::warn(format!("the {what} {host} does not answer: {why}."));
            for line in explain {
                eprintln!("         {line}");
            }
            false
        }
    }
}

pub(crate) fn config_validate(file: &Path) -> Result<(), AnyError> {
    let config = read_config(file)?;
    ui::ok(format!("{} is a valid config.", file.display()));
    show_config(&config);
    ui::warn_needed(&config);
    check_dns_hosts(&config);
    Ok(())
}

/// A config in a few lines.
pub(crate) fn config_rows(config: &quitlock_core::config::Config) -> Vec<String> {
    let mut rows = Vec::new();
    rows.push(ui::row("DNS filter", &config.dns_host));
    if let Some(fallback) = &config.dns_fallback {
        rows.push(ui::row("Fallback filter", fallback));
    }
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
            "SafeSearch {}, incognito blocking {}, adult-site filter {}, {} blocked URLs, {} allowed URLs",
            flag(config.force_safesearch),
            flag(config.disable_incognito),
            flag(config.safe_sites),
            config.url_blocklist.len(),
            config.url_allowlist.len()
        ),
    ));
    rows.push(ui::row(
        "Connect",
        if config.wifi {
            "over USB and Wi-Fi"
        } else {
            "over USB only"
        },
    ));
    rows
}

pub(crate) fn show_config(config: &quitlock_core::config::Config) {
    for row in config_rows(config) {
        println!("  {row}");
    }
    println!(
        "{}",
        paint(
            Paint::Dim,
            "Domain lists apply inside supported browsers only, and an allowlist entry cannot\nunblock a domain that the DNS provider blocks. QuitLock's own list of search engines,\nweb proxies and archives is blocked there too: https://quitlock.org/guide/browsers"
        )
    );
}

pub(crate) fn config_push(
    reach: &Reach,
    store: &KeyStore,
    file: &Path,
    key: Option<&str>,
    to_file: Option<PathBuf>,
    offline: Option<Offline>,
    draft: bool,
) -> Result<(), AnyError> {
    let proposed = read_config(file)?;
    ui::warn_needed(&proposed);
    let owner = signer(store, key, draft)?;
    if let Some(offline) = offline {
        // No current config to compare with, so the bundle names none it
        // replaces, and no diff is shown: the phone shows it on import.
        ui::info("Not connected, so the change cannot be compared with the phone's settings here.");
        if !check_dns_host(&proposed.dns_host) {
            let send = ui::interactive() && ui::yes_no("Write it anyway?", false)?;
            if !send {
                return Err("not written: fix the DNS filter host first".into());
            }
        }
        let body = Value::object([("config", proposed.to_value())]);
        return deliver_offline(&offline, owner.as_ref(), BundleType::Config, body, None);
    }

    // The diff needs the phone's current config, so the connection comes first.
    with_link(connect(reach)?, |link| {
        push_config(link, owner.as_ref(), &proposed, to_file.as_deref())?;
        Ok(())
    })
}

/// `quitlock config edit`: pull, edit in the user's editor, push.
pub(crate) fn config_edit(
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
    // Windows Notepad may open the file as a tab in a Notepad already
    // running and return at once, before anything was edited.
    let mut may_return_early = false;
    match chosen {
        // It may carry arguments ("code --wait"), so it goes through the shell.
        Some(editor) if cfg!(windows) => tries.push(windows_shell(&editor, path)),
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
            may_return_early = true;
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
        let started = std::time::Instant::now();
        match command.status() {
            Ok(status) if status.success() => {
                if may_return_early && started.elapsed() < std::time::Duration::from_secs(3) {
                    ui::ask(&format!(
                        "If {} is still open in Notepad, edit it, save it, close it, then press Enter",
                        path.display()
                    ))?;
                }
                return Ok(());
            }
            Ok(status) => {
                return Err(format!("the editor stopped with {status}; nothing was sent").into());
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("could not start an editor: {e}").into()),
        }
    }
    Err("no editor found. Set EDITOR (for example `export EDITOR=nano`) and run this again.".into())
}

/// `cmd /S /C "<editor> "<path>""`, passed to cmd as written: Rust's own
/// quoting of an argument escapes quotes as `\"`, which cmd does not read.
#[cfg(windows)]
fn windows_shell(editor: &str, path: &Path) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new("cmd");
    c.args(["/S", "/C"])
        .raw_arg(format!("\"{editor} \"{}\"\"", path.display()));
    c
}

#[cfg(not(windows))]
fn windows_shell(_: &str, _: &Path) -> std::process::Command {
    unreachable!("only called on Windows")
}

/// Show what changes from the phone's config to `proposed`, then sign and
/// send it. When it applies at once, read it back to confirm it.
pub(crate) fn push_config(
    link: &mut Link,
    owner: Option<&Signer>,
    proposed: &quitlock_core::config::Config,
    to_file: Option<&Path>,
) -> Result<(), AnyError> {
    let hello = link.session.hello.clone();
    for note in quitlock_core::config::left_out_notes(&hello, proposed) {
        ui::warn(note);
    }
    let proposed = &proposed.for_phone(&hello);
    let (current_raw, current) = quitlock_core::phone::pull_config_raw(link)?;
    let plan = quitlock_core::change::plan_config(
        hello.state == "armed",
        hello.mode == "partner",
        current_raw,
        &current,
        proposed,
    );
    if plan.is_empty() {
        ui::ok("The phone already has exactly these settings. Nothing to send.");
        return Ok(());
    }
    ui::heading("Changes to the phone's config");
    for change in &plan.changes {
        println!("  {}  {}", ui::change_tag(change.tightening), change.text);
    }
    // Unarmed, arming will switch to the host; armed, a new host is switched to at once.
    if plan.check_dns && !check_dns_host(&proposed.dns_host) {
        let send = ui::interactive() && ui::yes_no("Send it anyway?", false)?;
        if !send {
            return Err("not sent: fix the DNS filter host first".into());
        }
    }
    // The phone tests the fallback only when it needs it; one that does not
    // answer then costs a few minutes back on the DNS filter.
    if let Some(fallback) = &proposed.dns_fallback
        && current.dns_fallback.as_ref() != Some(fallback)
        && !check_fallback_host(fallback)
    {
        let send = ui::interactive() && ui::yes_no("Send it anyway?", false)?;
        if !send {
            return Err("not sent: fix the fallback DNS filter host first".into());
        }
    }
    if !plan.armed {
        ui::info(
            "The phone is not armed, so nothing is enforced yet and this applies as soon as the phone accepts it.",
        );
    } else if plan.tightening {
        ui::info("Every change tightens, so this applies at once.");
    } else {
        ui::info(format!(
            "At least one change loosens, so the whole change waits out the phone's delay: {}.",
            paint(Paint::Yellow, &plan.delay_text)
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
            body: plan.body.clone(),
            apk: None,
            needs_partner: plan.needs_partner,
            ask_first: plan.ask_first,
        },
        to_file,
    )?;
    if let Some(result) = result
        && !matches!(result.effect.as_deref(), Some("delayed" | "waiting"))
    {
        confirm_config(link, proposed)?;
    }
    Ok(())
}

/// Read the phone's settings back and check they are `expected`.
pub(crate) fn confirm_config(
    link: &mut Link,
    expected: &quitlock_core::config::Config,
) -> Result<(), AnyError> {
    quitlock_core::phone::verify_config(link, expected)?;
    ui::ok("Checked: the phone reports exactly these settings.");
    Ok(())
}
