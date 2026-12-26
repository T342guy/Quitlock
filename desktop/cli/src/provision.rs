//! `quitlock provision`: the provisioning assistant (docs/src/guide/setup.md).
//! Checks the phone, helps clear what stops setup (asking
//! before removing anything), installs the app, makes it device owner and
//! enrols the owner key.

use std::path::Path;

use crate::ui::{self, Paint, paint};
use quitlock_core::adb::Adb;
use quitlock_core::keystore::KeyStore;
use quitlock_core::preflight::{self, Facts, Finding};
use quitlock_core::provision::{self as steps, describe};
use quitlock_core::release::{ApkSource, Build};

use crate::AnyError;

/// Find the one phone over adb. A phone that is not ready (not yet
/// allowed, offline, no USB permission) is an error at once, saying what to do.
pub fn find_phone(adb_path: Option<&Path>) -> Result<Adb, AnyError> {
    Ok(steps::find_phone(adb_path)?)
}

fn show(facts: &Facts, findings: &[Finding]) {
    ui::heading("Phone");
    ui::field(
        "Android",
        match facts.sdk {
            Some(sdk) => format!("{} (API {sdk})", facts.release),
            None => "(not reported)".into(),
        },
    );
    ui::field(
        "Maker",
        if facts.manufacturer.is_empty() {
            "(not reported)"
        } else {
            &facts.manufacturer
        },
    );
    ui::field(
        "QuitLock",
        if facts.installed.is_empty() {
            "not installed".to_string()
        } else {
            facts.installed.join(", ")
        },
    );
    ui::heading("Preflight");
    if findings.is_empty() {
        ui::ok("Nothing stops setup.");
    }
    for finding in findings {
        let (what, advice) = describe(finding);
        let mark = match finding {
            Finding::AlreadyOwner { .. } => paint(Paint::Green, "✓"),
            f if f.blocks() => paint(Paint::Red, "✗"),
            _ => paint(Paint::Yellow, "!"),
        };
        println!("  {mark} {what}");
        if !advice.is_empty() {
            println!("    {}", paint(Paint::Dim, advice));
        }
    }
    let notes = preflight::manufacturer_notes(&facts.manufacturer);
    if !notes.is_empty() {
        ui::heading("Good to know");
        for note in notes {
            println!("  - {note}");
        }
    }
    println!();
}

/// `quitlock provision --check`. An error when something stops setup, so
/// scripts can tell.
pub fn check(adb_path: Option<&Path>) -> Result<(), AnyError> {
    let adb = find_phone(adb_path)?;
    let facts = preflight::read_facts(&adb)?;
    let findings = preflight::check(&facts);
    show(&facts, &findings);
    let blockers = findings.iter().filter(|f| f.blocks()).count();
    if findings
        .iter()
        .any(|f| matches!(f, Finding::AlreadyOwner { .. }))
    {
        ui::info(
            "QuitLock is set up on this phone. If it has no key yet, run `quitlock setup` again, or `quitlock enrol --config quitlock.toml`.",
        );
    } else if blockers == 0 {
        ui::info("Ready: run `quitlock setup`, or `quitlock provision <APK>` (or --github).");
    }
    match blockers {
        0 => Ok(()),
        1 => Err("one thing stops setup".into()),
        n => Err(format!("{n} things stop setup").into()),
    }
}

/// Browsers that will be suspended once armed: a chance to save their data
/// first. Asked only when someone is there to answer; otherwise the warning
/// shown with the preflight stands.
fn confirm_browsers(findings: &[Finding]) -> Result<(), AnyError> {
    let unmanaged = findings
        .iter()
        .any(|f| matches!(f, Finding::UnmanagedBrowsers(_)));
    if !unmanaged || !ui::interactive() {
        return Ok(());
    }
    if ui::yes_no(
        "Have you exported what you want to keep from those browsers? Go on with setup?",
        false,
    )? {
        Ok(())
    } else {
        Err(
            "stopped so you can save your browser data; nothing was changed. \
             Run `quitlock setup` again when you are ready."
                .into(),
        )
    }
}

pub struct Options {
    pub key: String,
    pub partners: Vec<String>,
    /// `--rule`, as typed.
    pub rule: Option<String>,
    /// The config to enrol with; the recommended config if None. When given,
    /// a phone the key is already enrolled on gets it as a config change.
    pub config: Option<quitlock_core::config::Config>,
}

/// Clear what can be cleared here, asking first. Returns the facts once nothing blocks.
fn clear_blockers(adb: &Adb, mut facts: Facts) -> Result<Facts, AnyError> {
    loop {
        let findings = preflight::check(&facts);
        if !findings.iter().any(Finding::blocks) {
            return Ok(facts);
        }
        for finding in &findings {
            match finding {
                f if steps::cannot_clear(f) => {
                    return Err("this phone cannot be set up while that is so (see above)".into());
                }
                Finding::ExtraUsers(users) => {
                    for user in users {
                        let question = format!(
                            "Remove user {} \"{}\" from the phone? Everything in it is deleted.",
                            user.id, user.name
                        );
                        if !ui::yes_no(&question, false)? {
                            return Err(
                                "setup cannot go on while other users or profiles exist".into()
                            );
                        }
                        steps::remove_user(adb, user.id)?;
                        ui::ok(format!("Removed user {}.", user.id));
                    }
                }
                Finding::Accounts(_) => {
                    println!("  Before removing an account, make sure you can sign back in to it:");
                    println!(
                        "  you know the password, and have a backup code or a second device for"
                    );
                    println!("  two-step verification.");
                    if !ui::yes_no("  Open the accounts screen on the phone now?", true)? {
                        return Err("stopped; nothing else was changed".into());
                    }
                    steps::open_accounts(adb);
                    println!("  Remove every account listed there.");
                    if ui::ask("  Press Enter when they are all gone (or type q to stop):")?
                        .eq_ignore_ascii_case("q")
                    {
                        return Err("stopped; nothing else was changed".into());
                    }
                }
                _ => {}
            }
        }
        facts = preflight::read_facts(adb)?;
        let left: Vec<_> = preflight::check(&facts)
            .into_iter()
            .filter(Finding::blocks)
            .collect();
        for finding in &left {
            println!("  {} {}", paint(Paint::Red, "✗"), describe(finding).0);
        }
    }
}

/// Check the APK is a QuitLock build this CLI may provision, and say which.
fn check_apk(apk: &[u8]) -> Result<Build, AnyError> {
    let build = quitlock_core::release::check_apk(apk)?;
    match build.warning() {
        None => {
            ui::ok("The APK is the QuitLock release build, signed with the release certificate.")
        }
        Some(warning) => ui::warn(warning),
    }
    Ok(build)
}

/// `quitlock provision`.
pub fn run(
    reach: &quitlock_core::link::Reach,
    store: &KeyStore,
    options: Options,
    source: &mut dyn FnMut() -> Result<ApkSource, AnyError>,
) -> Result<(), AnyError> {
    let adb = find_phone(reach.adb.as_deref())?;
    let facts = preflight::read_facts(&adb)?;
    let findings = preflight::check(&facts);
    show(&facts, &findings);
    confirm_browsers(&findings)?;

    let owner = facts.owners.as_ref().and_then(|o| o.device_owner.clone());
    let package = match owner.as_deref() {
        Some(p) if preflight::PACKAGES.contains(&p) => {
            ui::info("QuitLock is already the device owner; going on to enrolment.");
            println!(
                "  The app on the phone is kept as it is; `quitlock update` installs a newer one."
            );
            p.to_string()
        }
        _ => {
            // The APK first: a bad file or a failed download should stop
            // setup before anything is removed from the phone.
            let source = source()?;
            ui::heading("Install");
            ui::field("From", &source.label);
            let build = check_apk(&source.apk)?;
            let package = build.package();
            let facts = clear_blockers(&adb, facts)?;
            if facts.installed.iter().any(|p| p != package) {
                ui::warn(
                    "another QuitLock build is installed too. It is left alone; remove it with `adb uninstall` if it is not wanted.",
                );
            }
            ui::waiting("Installing...");
            steps::install(&adb, &source.apk, build)?;
            ui::ok("Installed.");

            ui::heading("Device owner");
            if let Err(e) = steps::set_device_owner(&adb, build) {
                ui::error(e);
                return Err("QuitLock is installed but is not the device owner".into());
            }
            ui::ok("QuitLock is the device owner.");
            package.to_string()
        }
    };

    // Bring QuitLock to the front, so the owner sees what happens next.
    steps::start_app(&adb, &package);
    // adb is already up (the phone is not armed yet), so enrol over it: the
    // USB accessory switch would make the phone drop off USB and come back.
    let over_adb = quitlock_core::link::Reach {
        adb: reach.adb.clone(),
        transport: quitlock_core::link::Transport::Adb,
        ..quitlock_core::link::Reach::default()
    };
    crate::enrol(
        &over_adb,
        store,
        Some(&options.key),
        &options.partners,
        options.rule.as_deref(),
        None,
        None,
        options.config,
    )?;

    ui::heading("Next");
    println!(
        "  1. Sign back in to your accounts on the phone (Settings > Accounts). That is fine now."
    );
    println!("  2. Your key's PIN or password is now your phone PIN or password too. It lets you");
    println!("     request exit on the phone itself, so leaving never depends on this computer");
    println!("     or the cable.");
    println!("  3. Tap Arm when you are ready. From then on, loosening anything waits out the");
    println!("     phone's delay.");
    println!();
    Ok(())
}
