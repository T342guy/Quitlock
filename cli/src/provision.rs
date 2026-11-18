//! `quitlock provision`: the provisioning assistant (QUITLOCK_SPEC.md
//! section 11). Checks the phone, helps clear what stops setup (asking
//! before removing anything), installs the app, makes it device owner and
//! enrols the owner key.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use quitlock::adb::{Adb, DeviceState};
use quitlock::keystore::KeyStore;
use quitlock::preflight::{self, Facts, Finding, DEV_PACKAGE, RELEASE_PACKAGE};
use quitlock::ui::{self, paint, Paint};

use crate::{AnyError, ApkSource};

const AUTHORISE_WAIT: Duration = Duration::from_secs(120);

/// How to get a phone ready for adb, for when none is found.
pub const NO_PHONE: &str =
    "no phone found. Plug it in and turn on USB debugging: Settings > About phone, \
    tap Build number seven times, then Settings > System > Developer options > USB debugging.";

/// Find the one phone over adb, waiting for "Allow USB debugging?".
pub fn find_phone(adb_path: Option<&Path>) -> Result<Adb, AnyError> {
    let mut adb = Adb::new(adb_path);
    let started = Instant::now();
    let mut told: Vec<DeviceState> = Vec::new();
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
            return Ok(adb);
        }
        if devices.is_empty() {
            return Err(NO_PHONE.into());
        }
        // Say what the phone is waiting for, once per kind of wait.
        let state = devices[0].state;
        if !told.contains(&state) {
            match &state {
                DeviceState::Unauthorized => {
                    ui::waiting(quitlock::link::Waiting::Authorise.instruction())
                }
                DeviceState::Offline => ui::waiting(
                    "The phone is connected but adb reports it offline. Unplug it and plug it in again, \
                     or turn USB debugging off and on. Waiting...",
                ),
                _ => ui::waiting(
                    "adb sees the phone but cannot use it. On Linux this is usually USB permissions: \
                     run `quitlock setup --udev`, then plug the phone in again. Waiting...",
                ),
            }
            told.push(state);
        }
        if started.elapsed() > AUTHORISE_WAIT {
            return Err("gave up waiting for the phone to be ready over adb".into());
        }
        std::thread::sleep(Duration::from_millis(700));
    }
}

/// A finding in plain words: what it is, and what to do.
fn describe(finding: &Finding) -> (String, &'static str) {
    match finding {
        Finding::TooOld { sdk } => (
            format!("Android API {sdk} is too old: QuitLock needs Android 10 (API 29) or newer."),
            "",
        ),
        Finding::UnknownVersion => ("Could not read the Android version.".into(), ""),
        Finding::Accounts(types) => (
            format!(
                "Accounts are signed in: {}.",
                types
                    .iter()
                    .map(|(kind, n)| format!("{} x{n}", preflight::account_label(kind)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            "Remove each one in Settings > Accounts (\"Passwords & accounts\" on some phones). \
             Your data stays with the account; sign back in once setup is done.",
        ),
        Finding::ExtraUsers(users) => (
            format!(
                "Other users or profiles exist: {}.",
                users
                    .iter()
                    .map(|u| format!("{} \"{}\"", u.id, u.name))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            "A work profile, Secure Folder, guest or second user each stop setup. Removing one deletes \
             everything in it. This assistant can remove them after asking.",
        ),
        Finding::OtherOwner { package, profile_of: None } => (
            format!("{package} is already the device owner."),
            "Only one app can be device owner, and it cannot be taken over. Usually only a factory reset removes it.",
        ),
        Finding::OtherOwner { package, profile_of: Some(user) } => (
            format!("{package} manages the profile of user {user}."),
            "Remove that profile (Settings > Accounts, or the work profile's settings) first.",
        ),
        Finding::AlreadyOwner { package } => (format!("QuitLock ({package}) is already the device owner."), ""),
        Finding::Unreadable(command) => (
            format!("Could not read `{command}`: its output is not in a format this CLI knows."),
            "Setup may still work: Android checks again when the device owner is set.",
        ),
    }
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
        ui::info("Setup is done but for enrolment: run `quitlock enrol`.");
    } else if blockers == 0 {
        ui::info("Ready: run `quitlock setup`, or `quitlock provision <APK>` (or --github).");
    }
    match blockers {
        0 => Ok(()),
        1 => Err("one thing stops setup".into()),
        n => Err(format!("{n} things stop setup").into()),
    }
}

pub struct Options {
    pub key: String,
    pub partner: Option<String>,
    /// The config to enrol with; the default config if None.
    pub config: Option<quitlock::config::Config>,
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
                Finding::TooOld { .. } | Finding::UnknownVersion | Finding::OtherOwner { .. } => {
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
                        // The ID is a number read from the phone: safe to pass to its shell.
                        let (_, out) = adb.shell(&format!("pm remove-user {}", user.id))?;
                        if out.contains("Success") {
                            ui::ok(format!("Removed user {}.", user.id));
                        } else {
                            ui::warn(format!(
                                "the phone did not remove user {}: {}",
                                user.id,
                                out.trim()
                            ));
                            ui::info("Remove it in Settings on the phone (Secure Folder has its own Uninstall), then run this again.");
                            return Err("an extra user is still on the phone".into());
                        }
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
                    let _ = adb.shell("am start -a android.settings.SYNC_SETTINGS");
                    println!("  Remove every account listed there.");
                    if ui::ask("  Press Enter when they are all gone (or type q to stop):")?
                        .eq_ignore_ascii_case("q")
                    {
                        return Err("stopped; nothing else was changed".into());
                    }
                }
                Finding::AlreadyOwner { .. } | Finding::Unreadable(_) => {}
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

/// Check the APK is a QuitLock build this CLI may provision. Returns its package.
fn check_apk(apk: &[u8]) -> Result<&'static str, AnyError> {
    let package = quitlock::apk::package_name(apk)?;
    let signer = quitlock::apk::signer_cert_sha256(apk)?;
    match package.as_str() {
        RELEASE_PACKAGE => match quitlock::apk::release_cert_sha256() {
            Some(release) if release == signer => {
                ui::ok("The APK is the QuitLock release build, signed with the release certificate.");
                Ok(RELEASE_PACKAGE)
            }
            Some(_) => Err("this APK claims to be QuitLock but is NOT signed with the release certificate. Do not install it.".into()),
            None => Err("this CLI was built without the release certificate, so it cannot check a release APK and \
                provisions dev builds only. Use a CLI from a QuitLock release."
                .into()),
        },
        DEV_PACKAGE => {
            ui::warn("this is a DEV build of QuitLock. It can be removed instantly and is not for real use;");
            eprintln!("         use the release build from a QuitLock release for that.");
            Ok(DEV_PACKAGE)
        }
        other => Err(format!("this APK is {other}, not QuitLock").into()),
    }
}

/// A file holding the APK for `adb install`, removed when dropped.
struct TempApk(PathBuf);

impl TempApk {
    fn new(apk: &[u8]) -> Result<TempApk, AnyError> {
        let mut name = [0u8; 8];
        getrandom::fill(&mut name).map_err(|_| "could not get random bytes")?;
        let path = std::env::temp_dir().join(format!("quitlock-{}.apk", hex::encode(name)));
        crate::write_new(&path, apk)?;
        Ok(TempApk(path))
    }
}

impl Drop for TempApk {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `quitlock provision`.
pub fn run(
    reach: &quitlock::link::Reach,
    store: &KeyStore,
    options: Options,
    source: &mut dyn FnMut() -> Result<ApkSource, AnyError>,
) -> Result<(), AnyError> {
    let adb = find_phone(reach.adb.as_deref())?;
    let facts = preflight::read_facts(&adb)?;
    show(&facts, &preflight::check(&facts));

    let owner = facts.owners.as_ref().and_then(|o| o.device_owner.clone());
    let package = match owner.as_deref() {
        Some(p @ (RELEASE_PACKAGE | DEV_PACKAGE)) => {
            ui::info("QuitLock is already the device owner; going on to enrolment.");
            p.to_string()
        }
        _ => {
            // The APK first: a bad file or a failed download should stop
            // setup before anything is removed from the phone.
            let source = source()?;
            ui::heading("Install");
            ui::field("From", &source.label);
            let package = check_apk(&source.apk)?;
            let facts = clear_blockers(&adb, facts)?;
            if facts.installed.iter().any(|p| p != package) {
                ui::warn("another QuitLock build is installed too. It is left alone; remove it with `adb uninstall` if it is not wanted.");
            }
            let file = TempApk::new(&source.apk)?;
            ui::waiting("Installing...");
            adb.install(&file.0, package == DEV_PACKAGE)?;
            ui::ok("Installed.");

            ui::heading("Device owner");
            let command = format!(
                "dpm set-device-owner {}",
                preflight::admin_component(package)
            );
            let (_, mut out) = adb.shell(&command)?;
            if preflight::needs_retry(&out) {
                std::thread::sleep(Duration::from_secs(2));
                out = adb.shell(&command)?.1;
            }
            if !out.contains("Success") {
                match preflight::interpret_dpm_error(&out) {
                    Some(why) => ui::error(why),
                    None => ui::error("Android refused to make QuitLock the device owner."),
                }
                eprintln!("  Android said: {}", out.trim());
                return Err("QuitLock is installed but is not the device owner".into());
            }
            let now = preflight::read_facts(&adb)?
                .owners
                .and_then(|o| o.device_owner);
            if now.as_deref() != Some(package) {
                return Err(
                    "Android reported success, but QuitLock is not listed as the device owner"
                        .into(),
                );
            }
            ui::ok("QuitLock is the device owner.");
            package.to_string()
        }
    };

    // Bring QuitLock to the front, so Connect to PC is one tap away.
    let _ = adb.shell(&format!(
        "am start -n {package}/org.quitlock.app.MainActivity"
    ));
    // adb is already up (the phone is not armed yet), so enrol over it: the
    // USB accessory switch would make the phone drop off USB and come back.
    let over_adb = quitlock::link::Reach {
        adb: reach.adb.clone(),
        transport: quitlock::link::Transport::Adb,
        file_fallback: false,
    };
    crate::enrol(
        &over_adb,
        store,
        Some(&options.key),
        options.partner.as_deref(),
        None,
        options.config,
    )?;

    ui::heading("Next");
    println!(
        "  1. Sign back in to your accounts on the phone (Settings > Accounts). That is fine now."
    );
    println!("  2. Tap Arm when you are ready. From then on, loosening anything waits out the");
    println!("     phone's delay.");
    println!();
    Ok(())
}
