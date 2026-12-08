//! The provisioning preflight (docs/src/guide/setup.md): what stops this
//! phone from making QuitLock its device owner, read without changing
//! anything, and what to do about each thing.
//!
//! The parsers work on the text of `pm list users`, `dumpsys account` and
//! `dumpsys device_policy`, whose formats are not a stable interface. The
//! fixtures in tests/fixtures/preflight were captured from emulators, and
//! docs/src/dev/platform-facts.md, item 11 says which versions were checked. When a format
//! is not recognised the parser says so instead of guessing "nothing there".
//!
//! Account names are e-mail addresses or similar. They are never kept: the
//! account parser returns types only (docs/src/guide/setup.md).

use crate::adb::{self, Adb};

/// A user or profile on the phone, from `pm list users`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub id: u32,
    pub name: String,
    pub running: bool,
}

/// Users other than the system user (0). Each one, including a work
/// profile or Samsung's Secure Folder, stops device owner from being set.
/// None if the output is not the expected format.
pub fn parse_users(output: &str) -> Option<Vec<User>> {
    if !output.lines().any(|l| l.trim() == "Users:") {
        return None;
    }
    let mut users = Vec::new();
    for line in output.lines() {
        let Some(start) = line.find("UserInfo{") else {
            continue;
        };
        let inner = &line[start + "UserInfo{".len()..];
        let end = inner.rfind('}')?;
        let body = &inner[..end];
        // id:name:flags; the name may itself contain ':'.
        let (id, rest) = body.split_once(':')?;
        let name = rest.rsplit_once(':').map_or(rest, |(name, _flags)| name);
        users.push(User {
            id: id.trim().parse().ok()?,
            name: name.to_string(),
            running: inner[end..].contains("running"),
        });
    }
    if users.is_empty() {
        return None;
    }
    Some(users)
}

/// Account types with how many accounts of each, from `dumpsys account`.
/// Names are dropped as soon as a line is read. None if the format is not
/// recognised.
pub fn parse_account_types(output: &str) -> Option<Vec<(String, usize)>> {
    let mut recognised = false;
    let mut types: Vec<(String, usize)> = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.starts_with("Accounts:") || line.starts_with("User UserAccounts{") {
            recognised = true;
        }
        // "Account {name=<never read>, type=com.google}"
        let Some(rest) = line.strip_prefix("Account {") else {
            continue;
        };
        let Some((_, after)) = rest.rsplit_once(", type=") else {
            continue;
        };
        let kind = after.trim_end_matches('}').trim().to_string();
        match types.iter_mut().find(|(t, _)| *t == kind) {
            Some((_, n)) => *n += 1,
            None => types.push((kind, 1)),
        }
    }
    recognised.then_some(types)
}

/// Device and profile owners, from `dumpsys device_policy`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Owners {
    /// The device owner's package, if there is one.
    pub device_owner: Option<String>,
    /// (user ID, package) for each profile owner.
    pub profile_owners: Vec<(u32, String)>,
}

pub fn parse_owners(output: &str) -> Option<Owners> {
    if !output.contains("Device Policy Manager")
        && !output.contains("Device Owner")
        && !output.contains("Profile Owner")
    {
        return None;
    }
    let mut owners = Owners::default();
    // What the most recent heading said: device owner, or profile owner of a user.
    let mut section: Option<Option<u32>> = None;
    for line in output.lines() {
        let trimmed = line.trim();
        // "Device Owner:", not "Device Owner Type: -1", which is there without one.
        if trimmed == "Device Owner:" {
            section = Some(None);
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("Profile Owner (User ") {
            section = rest
                .split(')')
                .next()
                .and_then(|n| n.trim().parse().ok())
                .map(Some);
            continue;
        }
        let Some(current) = section else { continue };
        let package = trimmed
            .strip_prefix("package=")
            .map(str::to_string)
            .or_else(|| {
                trimmed
                    .strip_prefix("admin=ComponentInfo{")
                    .and_then(|c| c.split('/').next())
                    .map(str::to_string)
            });
        let Some(package) = package.filter(|p| !p.is_empty()) else {
            // Any other heading at the same depth ends the section.
            if !line.starts_with("    ") && trimmed.ends_with(':') {
                section = None;
            }
            continue;
        };
        match current {
            None => {
                owners.device_owner.get_or_insert(package);
            }
            Some(user) => {
                if !owners.profile_owners.iter().any(|(u, _)| *u == user) {
                    owners.profile_owners.push((user, package));
                }
            }
        }
    }
    Some(owners)
}

pub const RELEASE_PACKAGE: &str = "org.quitlock";
pub const DEV_PACKAGE: &str = "org.quitlock.dev";

/// Every QuitLock build's package.
pub const PACKAGES: [&str; 2] = [RELEASE_PACKAGE, DEV_PACKAGE];

/// The admin component to make device owner, for a package.
pub fn admin_component(package: &str) -> String {
    format!("{package}/org.quitlock.QuitLockAdminReceiver")
}

/// Everything the preflight reads from the phone.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Facts {
    pub sdk: Option<u32>,
    pub release: String,
    pub manufacturer: String,
    pub users: Option<Vec<User>>,
    pub accounts: Option<Vec<(String, usize)>>,
    pub owners: Option<Owners>,
    /// Which QuitLock packages are installed.
    pub installed: Vec<String>,
    /// Enabled browsers found on the phone, sorted (see [`find_browsers`]).
    pub browsers: Vec<String>,
}

/// Read the facts from the selected phone. Only reads; changes nothing.
pub fn read_facts(adb: &Adb) -> Result<Facts, adb::Error> {
    // A failed command is an error, never facts: if the phone dropped off
    // (unauthorised, offline), adb's error text must not be read as output.
    let run = |command: &str| -> Result<String, adb::Error> {
        match adb.shell(command)? {
            (true, text) => Ok(text),
            (false, text) => Err(adb::Error::Failed {
                command: format!("shell {command}"),
                output: text.trim().to_string(),
            }),
        }
    };
    let prop = |name: &str| -> Result<String, adb::Error> {
        Ok(run(&format!("getprop {name}"))?.trim().to_string())
    };
    let sdk = prop("ro.build.version.sdk")?.parse().ok();
    let release = prop("ro.build.version.release")?;
    let manufacturer = prop("ro.product.manufacturer")?;
    let users = parse_users(&run("pm list users")?);
    // The text holds account names: it goes straight to the parser, which
    // keeps types only, and is never printed or saved.
    let accounts = parse_account_types(&run("dumpsys account")?);
    let owners = parse_owners(&run("dumpsys device_policy")?);
    let listed = run("pm list packages org.quitlock")?;
    let installed = PACKAGES
        .into_iter()
        .filter(|p| listed.lines().any(|l| l.trim() == format!("package:{p}")))
        .map(str::to_string)
        .collect();
    let browsers = find_browsers(adb);
    Ok(Facts {
        sdk,
        release,
        manufacturer,
        users,
        accounts,
        owners,
        installed,
        browsers,
    })
}

/// The host QuitLock's browser check asks about; it cannot exist (RFC 2606).
const PROBE_URL: &str = "https://quitlock-browser-check.invalid/";

/// Enabled browsers on the phone, found as the phone finds them: apps that
/// open links to any web site. `MATCH_ALL` (0x20000) is asked for where the
/// shell takes query flags, since without it Android may answer with the
/// default browser only; known browsers from the package list are added in
/// case the query is not available. Best effort: a failed command finds
/// nothing, and never stops the preflight.
pub fn find_browsers(adb: &Adb) -> Vec<String> {
    let query = |flags: &str| {
        let command = format!(
            "cmd package query-activities --components{flags} -a android.intent.action.VIEW \
             -c android.intent.category.BROWSABLE -d {PROBE_URL}"
        );
        match adb.shell(&command) {
            Ok((true, text)) => parse_activity_packages(&text),
            _ => Vec::new(),
        }
    };
    let mut found = query(" --query-flags 0x20000");
    found.extend(query(""));
    if let Ok((true, text)) = adb.shell("pm list packages -e") {
        found.extend(
            text.lines()
                .filter_map(|l| l.trim().strip_prefix("package:"))
                .filter(|p| crate::browsers::of(p).is_some())
                .map(str::to_string),
        );
    }
    found.sort();
    found.dedup();
    found
}

/// The packages in `cmd package query-activities --components` output: one
/// `package/class` per line. Anything else (a count, an error) is skipped.
pub fn parse_activity_packages(output: &str) -> Vec<String> {
    let mut packages: Vec<String> = output
        .lines()
        .filter_map(|line| {
            let (package, class) = line.trim().split_once('/')?;
            let ok = !package.is_empty()
                && !class.is_empty()
                && package.contains('.')
                && package
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
                && !class.contains(char::is_whitespace);
            ok.then(|| package.to_string())
        })
        .collect();
    packages.sort();
    packages.dedup();
    packages
}

/// One thing that stops provisioning, or that the user should know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    TooOld {
        sdk: u32,
    },
    UnknownVersion,
    Accounts(Vec<(String, usize)>),
    ExtraUsers(Vec<User>),
    OtherOwner {
        package: String,
        profile_of: Option<u32>,
    },
    /// QuitLock is already device owner: provisioning is done but for enrolment.
    AlreadyOwner {
        package: String,
    },
    /// Could not read a dump; the raw output is shown with this.
    Unreadable(&'static str),
    /// Browsers QuitLock will suspend once armed, unless allowed: every one
    /// found that is not verified (`crate::browsers`). Never blocks setup.
    UnmanagedBrowsers(Vec<String>),
}

impl Finding {
    /// Whether it stops `dpm set-device-owner`. A dump that could not be
    /// read does not: Android checks again when the owner is set.
    pub fn blocks(&self) -> bool {
        !matches!(
            self,
            Finding::AlreadyOwner { .. } | Finding::Unreadable(_) | Finding::UnmanagedBrowsers(_)
        )
    }
}

/// The findings for these facts, most fundamental first.
pub fn check(facts: &Facts) -> Vec<Finding> {
    let mut out = Vec::new();
    match facts.sdk {
        Some(sdk) if sdk < 29 => out.push(Finding::TooOld { sdk }),
        Some(_) => {}
        None => out.push(Finding::UnknownVersion),
    }
    match &facts.owners {
        None => out.push(Finding::Unreadable("dumpsys device_policy")),
        Some(owners) => {
            if let Some(package) = &owners.device_owner {
                if PACKAGES.contains(&package.as_str()) {
                    out.push(Finding::AlreadyOwner {
                        package: package.clone(),
                    });
                } else {
                    out.push(Finding::OtherOwner {
                        package: package.clone(),
                        profile_of: None,
                    });
                }
            }
            for (user, package) in &owners.profile_owners {
                out.push(Finding::OtherOwner {
                    package: package.clone(),
                    profile_of: Some(*user),
                });
            }
        }
    }
    let quitlock_owner = out
        .iter()
        .any(|f| matches!(f, Finding::AlreadyOwner { .. }));
    // Once QuitLock is device owner, accounts and users added later do not matter here.
    if !quitlock_owner {
        match &facts.accounts {
            None => out.push(Finding::Unreadable("dumpsys account")),
            Some(types) if !types.is_empty() => out.push(Finding::Accounts(types.clone())),
            Some(_) => {}
        }
        match &facts.users {
            None => out.push(Finding::Unreadable("pm list users")),
            Some(users) => {
                let extra: Vec<User> = users.iter().filter(|u| u.id != 0).cloned().collect();
                if !extra.is_empty() {
                    out.push(Finding::ExtraUsers(extra));
                }
            }
        }
    }
    let unmanaged = unmanaged_browsers(&facts.browsers);
    if !unmanaged.is_empty() {
        out.push(Finding::UnmanagedBrowsers(unmanaged));
    }
    out
}

/// The browsers in `found` that a release build suspends once armed:
/// all but the verified ones, and never QuitLock itself.
pub fn unmanaged_browsers(found: &[String]) -> Vec<String> {
    found
        .iter()
        .filter(|p| !PACKAGES.contains(&p.as_str()))
        .filter(|p| {
            crate::browsers::of(p).map(|b| b.support) != Some(crate::browsers::Support::Verified)
        })
        .cloned()
        .collect()
}

/// Plain words for an account type.
pub fn account_label(kind: &str) -> String {
    let known = match kind {
        "com.google" => "Google",
        "com.osp.app.signin" => "Samsung account",
        "com.xiaomi" => "Xiaomi account",
        "com.oneplus.account" | "com.heytap.account" => "OnePlus / HeyTap account",
        "com.microsoft.workaccount" | "com.microsoft.office" => "Microsoft",
        "com.whatsapp" => "WhatsApp",
        "com.facebook.auth.login" => "Facebook",
        "com.android.exchange" | "com.google.android.gm.exchange" => "Exchange e-mail",
        "com.dropbox.android.account" => "Dropbox",
        _ => "",
    };
    if known.is_empty() {
        kind.to_string()
    } else {
        format!("{known} ({kind})")
    }
}

/// What `dpm set-device-owner` printed, mapped to the finding it means.
/// The caller always shows the raw text as well.
pub fn interpret_dpm_error(output: &str) -> Option<&'static str> {
    // Only the error lines: on some versions dpm prints its whole usage text
    // first, which mentions device and profile owners.
    let errors: Vec<&str> = output
        .lines()
        .filter(|l| l.starts_with("Error:") || l.contains("Exception:"))
        .collect();
    let text = if errors.is_empty() {
        output.to_string()
    } else {
        errors.join("\n")
    }
    .to_ascii_lowercase();
    let rules: [(&[&str], &str); 9] = [
        (
            &["some accounts on the device", "accounts on the device"],
            "Accounts are still on the phone. Remove every account (Settings > Accounts), then try again.",
        ),
        (
            &["several users", "some users", "more than one user"],
            "There are extra users or profiles (a work profile, Secure Folder, a guest). Remove them, then try again.",
        ),
        (
            &[
                "is already set",
                "already has a device owner",
                "already a device owner",
            ],
            "An app is already the device owner. Only one can be, and it cannot be taken over.",
        ),
        (
            &["profile owner"],
            "An app is a profile owner (a work profile or similar). Remove that profile first.",
        ),
        (
            &[
                "already provisioned",
                "already been provisioned",
                "setup has been completed",
            ],
            "Android refuses because setup is complete and something is still present: usually an account or an extra user. Remove them and try again.",
        ),
        (
            &["unknown admin", "invalid component"],
            "QuitLock is not installed, or not the expected build. Install it first.",
        ),
        (
            &["not active admin"],
            "Android had not finished cleaning up after an earlier attempt. Try again.",
        ),
        (
            &[
                "manage_profile_and_device_owners",
                "manage_device_admins",
                "not allowed to set the device owner",
            ],
            "The phone does not let adb set a device owner. On Xiaomi, turn on \"USB debugging (Security settings)\" and turn off MIUI optimisation in developer options.",
        ),
        (
            &["is not a test-only", "testonly"],
            "This build cannot be made device owner this way.",
        ),
    ];
    rules
        .iter()
        .find(|(needles, _)| needles.iter().any(|n| text.contains(n)))
        .map(|(_, why)| *why)
}

/// Whether `dpm set-device-owner` failed only because Android had not
/// finished undoing an earlier refused attempt (seen on API 36), so trying
/// again after a moment works.
pub fn needs_retry(output: &str) -> bool {
    output.contains("Not active admin")
}

/// Notes for manufacturers with known quirks.
pub fn manufacturer_notes(manufacturer: &str) -> Vec<&'static str> {
    let m = manufacturer.to_ascii_lowercase();
    let mut notes = Vec::new();
    if m.contains("samsung") {
        notes.push("Samsung: Secure Folder is a separate profile and blocks setup. Its contents are lost when it is removed (Settings > Security > Secure Folder > Uninstall). Samsung accounts must be removed too.");
    }
    if m.contains("xiaomi") || m.contains("redmi") || m.contains("poco") {
        notes.push("Xiaomi: in developer options turn on \"USB debugging (Security settings)\" (needs a Mi account signed in, then removed again) and turn off \"MIUI optimisation\", or setting the device owner fails with a permission error.");
    }
    if m.contains("oneplus") || m.contains("oppo") || m.contains("realme") {
        notes.push("OnePlus / OPPO / realme: the system keeps an account of its own (OnePlus or HeyTap). Remove it in Settings > Accounts as well.");
    }
    notes.push("Some phones add an account from the SIM card. If an account comes back after removal, take the SIM out until setup is done.");
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!(
            "{}/tests/fixtures/preflight/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    #[test]
    fn users_on_the_captured_emulators() {
        for api in ["api29", "api36"] {
            let users = parse_users(&fixture(&format!("{api}/pm-list-users.txt"))).unwrap();
            assert_eq!(users.len(), 1, "{api}");
            assert_eq!(users[0].id, 0);
            assert!(users[0].running);
            let more = parse_users(&fixture(&format!("{api}/pm-list-users-extra.txt"))).unwrap();
            assert_eq!(more.len(), 2, "{api}");
            assert_eq!(more[1].name, "Preflight");
            assert!(more[1].id >= 10);
        }
        assert_eq!(parse_users("Error: something"), None);
        // A name containing ':' keeps it.
        let odd = parse_users("Users:\n\tUserInfo{0:Owner:c13} running\n\tUserInfo{11:a:b:30}\n")
            .unwrap();
        assert_eq!(odd[1].name, "a:b");
        assert!(!odd[1].running);
    }

    #[test]
    fn accounts_give_types_never_names() {
        for api in ["api29", "api36"] {
            assert_eq!(
                parse_account_types(&fixture(&format!("{api}/dumpsys-account.txt"))),
                Some(vec![]),
                "{api}"
            );
        }
        // The account line format, from AOSP's AccountManagerService dump.
        let text = "User UserAccounts{userId=0}:\n  Accounts: 3\n    Account {name=someone@example.com, type=com.google}\n    Account {name=x, type=y, type=com.google}\n    Account {name=me, type=com.osp.app.signin}\n";
        let types = parse_account_types(text).unwrap();
        assert_eq!(
            types,
            vec![
                ("com.google".to_string(), 2),
                ("com.osp.app.signin".to_string(), 1)
            ]
        );
        let printed = format!("{types:?}");
        assert!(!printed.contains("someone") && !printed.contains("example.com"));
        assert_eq!(parse_account_types("Can't find service: account"), None);
    }

    #[test]
    fn owners_on_the_captured_emulators() {
        for api in ["api29", "api36"] {
            let none = parse_owners(&fixture(&format!("{api}/dumpsys-device-policy.txt"))).unwrap();
            assert_eq!(none, Owners::default(), "{api}");
            let owned =
                parse_owners(&fixture(&format!("{api}/dumpsys-device-policy-owner.txt"))).unwrap();
            assert_eq!(owned.device_owner.as_deref(), Some(DEV_PACKAGE), "{api}");
            assert!(owned.profile_owners.is_empty(), "{api}");
        }
        assert_eq!(parse_owners("nothing useful"), None);
    }

    #[test]
    fn findings() {
        let clean = Facts {
            sdk: Some(36),
            users: Some(vec![User {
                id: 0,
                name: "Owner".into(),
                running: true,
            }]),
            accounts: Some(vec![]),
            owners: Some(Owners::default()),
            ..Facts::default()
        };
        assert_eq!(check(&clean), vec![]);

        let mut busy = clean.clone();
        busy.sdk = Some(28);
        busy.accounts = Some(vec![("com.google".into(), 1)]);
        busy.users.as_mut().unwrap().push(User {
            id: 150,
            name: "Secure Folder".into(),
            running: true,
        });
        busy.owners = Some(Owners {
            device_owner: None,
            profile_owners: vec![(150, "com.samsung.knox".into())],
        });
        let found = check(&busy);
        assert!(matches!(found[0], Finding::TooOld { sdk: 28 }));
        assert!(found.iter().any(|f| matches!(
            f,
            Finding::OtherOwner {
                profile_of: Some(150),
                ..
            }
        )));
        assert!(found.iter().any(|f| matches!(f, Finding::Accounts(_))));
        assert!(
            found
                .iter()
                .any(|f| matches!(f, Finding::ExtraUsers(u) if u.len() == 1))
        );
        assert!(found.iter().all(Finding::blocks));

        let mut done = clean.clone();
        done.owners = Some(Owners {
            device_owner: Some(RELEASE_PACKAGE.into()),
            profile_owners: vec![],
        });
        done.accounts = Some(vec![("com.google".into(), 1)]);
        assert_eq!(
            check(&done),
            vec![Finding::AlreadyOwner {
                package: RELEASE_PACKAGE.into()
            }]
        );

        // Browsers: a warning, never a blocker; Chrome is not named.
        let mut browsers = clean.clone();
        browsers.browsers = vec![
            "com.android.chrome".into(),
            "com.brave.browser".into(),
            "com.sec.android.app.sbrowser".into(),
        ];
        let found = check(&browsers);
        assert_eq!(
            found,
            vec![Finding::UnmanagedBrowsers(vec![
                "com.brave.browser".into(),
                "com.sec.android.app.sbrowser".into()
            ])]
        );
        assert!(!found[0].blocks());

        let unknown = Facts::default();
        assert!(
            check(&unknown)
                .iter()
                .filter(|f| matches!(f, Finding::Unreadable(_)))
                .count()
                >= 2
        );
    }

    #[test]
    fn browser_query_output() {
        let text = "2 activities found:\n  com.android.chrome/com.google.android.apps.chrome.IntentDispatcher\n\
                    com.sec.android.app.sbrowser/.SBrowserMainActivity\n\
                    com.android.chrome/org.chromium.chrome.browser.Other\n";
        assert_eq!(
            parse_activity_packages(text),
            vec!["com.android.chrome", "com.sec.android.app.sbrowser"]
        );
        assert!(parse_activity_packages("No activities found").is_empty());
        assert!(parse_activity_packages("Error: Unknown option: --query-flags").is_empty());
    }

    #[test]
    fn dpm_errors_from_the_emulators_are_recognised() {
        for api in ["api29", "api36"] {
            let users = fixture(&format!("{api}/dpm-error-users.txt"));
            assert!(
                interpret_dpm_error(&users).unwrap().contains("extra users"),
                "{api}: {users}"
            );
            let owner = fixture(&format!("{api}/dpm-error-owner-set.txt"));
            assert!(
                interpret_dpm_error(&owner)
                    .unwrap()
                    .contains("already the device owner"),
                "{api}: {owner}"
            );
            let unknown = fixture(&format!("{api}/dpm-error-unknown-admin.txt"));
            assert!(
                interpret_dpm_error(&unknown)
                    .unwrap()
                    .contains("not installed"),
                "{api}: {unknown}"
            );
        }
        // API 36: the attempt after a refused one can fail like this; a retry works.
        let after = fixture("api36/dpm-error-after-failure.txt");
        assert!(interpret_dpm_error(&after).unwrap().contains("Try again"));
        assert!(needs_retry(&after));
        assert!(!needs_retry(&fixture("api36/dpm-error-users.txt")));
        // AOSP's wording for accounts.
        assert!(interpret_dpm_error("java.lang.IllegalStateException: Not allowed to set the device owner because there are already some accounts on the device").unwrap().contains("Accounts"));
        assert_eq!(
            interpret_dpm_error("Success: Device owner set to package x"),
            None
        );
    }

    #[test]
    fn notes_for_manufacturers() {
        assert!(
            manufacturer_notes("samsung")
                .iter()
                .any(|n| n.contains("Secure Folder"))
        );
        assert!(
            manufacturer_notes("Xiaomi")
                .iter()
                .any(|n| n.contains("MIUI"))
        );
        assert!(
            manufacturer_notes("OnePlus")
                .iter()
                .any(|n| n.contains("HeyTap"))
        );
        assert_eq!(manufacturer_notes("Google").len(), 1);
    }
}
