//! Setting a phone up over adb (docs/src/guide/setup.md), as steps the
//! programs drive: find the phone, read what stops setup, clear it (only
//! after the person agrees), install the app, make it device owner. The
//! key and settings follow over a connection ([`crate::phone::enrol_bundle`]).

use std::path::Path;
use std::time::Duration;

use crate::Error;
use crate::adb::{Adb, PhoneProblem};
use crate::files::TempFile;
use crate::preflight::{self, Facts, Finding};
use crate::release::Build;

/// Find the one phone over adb. A phone that is not ready (not yet allowed,
/// offline, no USB permission) is an error at once, saying what to do.
pub fn find_phone(adb_path: Option<&Path>) -> Result<Adb, PhoneProblem> {
    let mut adb = Adb::new(adb_path);
    adb.find_phone()?;
    Ok(adb)
}

/// What the phone is, and what stands in the way of setting it up.
pub struct Preflight {
    pub facts: Facts,
    pub findings: Vec<Finding>,
}

impl Preflight {
    pub fn read(adb: &Adb) -> Result<Preflight, Error> {
        let facts = preflight::read_facts(adb)?;
        let findings = preflight::check(&facts);
        Ok(Preflight { facts, findings })
    }

    /// The findings that stop setup.
    pub fn blockers(&self) -> Vec<&Finding> {
        self.findings.iter().filter(|f| f.blocks()).collect()
    }

    /// A QuitLock build that is already the device owner, if any.
    pub fn quitlock_owner(&self) -> Option<&str> {
        let owner = self.facts.owners.as_ref()?.device_owner.as_deref()?;
        preflight::PACKAGES.contains(&owner).then_some(owner)
    }

    /// Android's version, for display.
    pub fn android(&self) -> String {
        match self.facts.sdk {
            Some(sdk) => format!("{} (API {sdk})", self.facts.release),
            None => "(not reported)".into(),
        }
    }
}

/// A finding in plain words: what it is, and what to do.
pub fn describe(finding: &Finding) -> (String, &'static str) {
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
        Finding::OtherOwner {
            package,
            profile_of: None,
        } if package.starts_with("dev.t342.quitlock") => (
            format!(
                "{package} is already the device owner: QuitLock from before its package ID changed to org.quitlock."
            ),
            "Remove it first: in the old app, Leave or recover, then Remove now (a dev build can always be removed so; \
             an armed release build needs an exit).",
        ),
        Finding::OtherOwner {
            package,
            profile_of: None,
        } => (
            format!("{package} is already the device owner."),
            "Only one app can be device owner, and it cannot be taken over. Usually only a factory reset removes it.",
        ),
        Finding::OtherOwner {
            package,
            profile_of: Some(user),
        } => (
            format!("{package} manages the profile of user {user}."),
            "Remove that profile (Settings > Accounts, or the work profile's settings) first.",
        ),
        Finding::AlreadyOwner { package } => (
            format!("QuitLock ({package}) is already the device owner."),
            "",
        ),
        Finding::Unreadable(command) => (
            format!(
                "Could not read `{command}`: its output is not in a format this program knows."
            ),
            "Setup may still work: Android checks again when the device owner is set.",
        ),
        Finding::UnmanagedBrowsers(packages) => (
            format!(
                "You have browsers QuitLock cannot filter: {}. Once armed, they are suspended.",
                browser_names(packages)
            ),
            BROWSERS_ADVICE,
        ),
    }
}

/// What to do about browsers that will be suspended.
pub const BROWSERS_ADVICE: &str = "Before going on, export any bookmarks, passwords or other data you want to keep \
     from them, or sign in to their sync somewhere else. Their data is not deleted, but they cannot be opened while \
     QuitLock is armed, and removing accounts for setup can stop their sync. To keep one anyway, add it to \
     browser_allowlist later (a loosening change); it is then filtered by DNS only. See the Browsers page of the guide.";

/// Browsers by name where known, with a note for those not yet tested.
pub fn browser_names(packages: &[String]) -> String {
    packages
        .iter()
        .map(|p| match crate::browsers::of(p) {
            Some(b) if b.support == crate::browsers::Support::Candidate => {
                format!(
                    "{} (not yet tested with QuitLock; a dev build allows it)",
                    b.name
                )
            }
            Some(b) => b.name.to_string(),
            None => p.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Whether nothing this program can do clears `finding`.
pub fn cannot_clear(finding: &Finding) -> bool {
    matches!(
        finding,
        Finding::TooOld { .. } | Finding::UnknownVersion | Finding::OtherOwner { .. }
    )
}

/// What to check before removing accounts: that the person can sign back in.
pub const ACCOUNTS_ADVICE: &str = "Before removing an account, make sure you can sign back in to it: you know the password, and have a backup code or a second device for two-step verification.";

/// Remove the user or profile `id` from the phone. Everything in it is
/// deleted, so only after the person has agreed.
pub fn remove_user(adb: &Adb, id: u32) -> Result<(), Error> {
    // The ID is a number read from the phone: safe to pass to its shell.
    let (_, out) = adb.shell(&format!("pm remove-user {id}"))?;
    if out.contains("Success") {
        Ok(())
    } else {
        Err(format!(
            "the phone did not remove user {id}: {}. Remove it in Settings on the phone (Secure Folder has its own Uninstall), then try again.",
            out.trim()
        )
        .into())
    }
}

/// Open the accounts screen on the phone, for the person to remove them.
pub fn open_accounts(adb: &Adb) {
    let _ = adb.shell("am start -a android.settings.SYNC_SETTINGS");
}

/// Install the app.
pub fn install(adb: &Adb, apk: &[u8], build: Build) -> Result<(), Error> {
    let file = TempFile::new(apk, ".apk")?;
    adb.install(file.path(), build == Build::Dev)?;
    Ok(())
}

/// Android would not make QuitLock the device owner.
#[derive(Debug)]
pub struct DpmRefused {
    /// What it means and what to do, when known.
    pub why: Option<&'static str>,
    /// What Android said.
    pub said: String,
}

impl std::fmt::Display for DpmRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} Android said: {}",
            self.why
                .unwrap_or("Android refused to make QuitLock the device owner."),
            self.said
        )
    }
}

impl std::error::Error for DpmRefused {}

/// Make the installed app the device owner, and check Android lists it so.
pub fn set_device_owner(adb: &Adb, build: Build) -> Result<(), Error> {
    let package = build.package();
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
        return Err(Box::new(DpmRefused {
            why: preflight::interpret_dpm_error(&out),
            said: out.trim().to_string(),
        }));
    }
    let now = preflight::read_facts(adb)?
        .owners
        .and_then(|o| o.device_owner);
    if now.as_deref() != Some(package) {
        return Err(
            "Android reported success, but QuitLock is not listed as the device owner".into(),
        );
    }
    Ok(())
}

/// Bring QuitLock to the front, so the owner sees what happens next.
pub fn start_app(adb: &Adb, package: &str) {
    let _ = adb.shell(&format!("am start -n {package}/org.quitlock.MainActivity"));
}
