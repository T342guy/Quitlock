//! The Set up page's work, done on background threads: looking at the
//! phone, fixing what can be fixed from here, and step 5 itself.

use std::path::PathBuf;

use quitlock_core::config::{Config, left_out_notes};
use quitlock_core::github;
use quitlock_core::keys::Signer;
use quitlock_core::link::{self, Reach, Transport};
use quitlock_core::phone::{self, Enrolled};
use quitlock_core::preflight::{self, Finding};
use quitlock_core::provision::{self, Preflight};
use quitlock_core::release::{self, Build};
use quitlock_core::wifi::{self, links::Links};

use crate::dialogs::PhoneHash;
use crate::task::Reporter;

/// What can be done here about a finding.
#[derive(Clone)]
pub(super) enum Fix {
    RemoveUser { id: u32, name: String },
    OpenAccounts,
}

/// The phone as the preflight found it.
pub(super) struct PhoneView {
    pub(super) android: String,
    pub(super) maker: String,
    pub(super) installed: Vec<String>,
    /// What, the advice, whether it blocks, and what can be done here.
    pub(super) findings: Vec<(String, &'static str, bool, Option<Fix>)>,
    pub(super) notes: Vec<&'static str>,
    /// Browsers were found that are suspended once armed.
    pub(super) browsers: bool,
    /// QuitLock is already the device owner.
    pub(super) owner: Option<String>,
}

impl PhoneView {
    pub(super) fn blockers(&self) -> usize {
        self.findings.iter().filter(|f| f.2).count()
    }
}

pub(super) fn look_at_phone() -> Result<PhoneView, String> {
    let adb = provision::find_phone(None).map_err(|e| e.to_string())?;
    let pre = Preflight::read(&adb).map_err(|e| e.to_string())?;
    let findings = pre
        .findings
        .iter()
        .flat_map(|f| {
            let (what, advice) = provision::describe(f);
            let fixes: Vec<Option<Fix>> = match f {
                Finding::ExtraUsers(users) => users
                    .iter()
                    .map(|u| {
                        Some(Fix::RemoveUser {
                            id: u.id,
                            name: u.name.clone(),
                        })
                    })
                    .collect(),
                Finding::Accounts(_) => vec![Some(Fix::OpenAccounts)],
                _ => vec![None],
            };
            let first = fixes.first().cloned().flatten();
            let mut rows = vec![(what, advice, f.blocks(), first)];
            for fix in fixes.into_iter().skip(1) {
                rows.push((String::new(), "", false, fix));
            }
            rows
        })
        .collect();
    let view = PhoneView {
        android: pre.android(),
        maker: pre.facts.manufacturer.clone(),
        installed: pre.facts.installed.clone(),
        notes: preflight::manufacturer_notes(&pre.facts.manufacturer),
        browsers: pre
            .findings
            .iter()
            .any(|f| matches!(f, Finding::UnmanagedBrowsers(_))),
        owner: pre.quitlock_owner().map(str::to_string),
        findings,
    };
    tracing::info!(
        android = %view.android,
        maker = %view.maker,
        findings = view.findings.len(),
        blockers = view.blockers(),
        quitlock_owner = view.owner.is_some(),
        "looked at the phone for setup"
    );
    Ok(view)
}

pub(super) fn do_fix(fix: Fix) -> Result<String, String> {
    let adb = provision::find_phone(None).map_err(|e| e.to_string())?;
    // The user's number only: their name on the phone is theirs.
    match &fix {
        Fix::RemoveUser { id, .. } => tracing::info!(user = id, "removing a user for setup"),
        Fix::OpenAccounts => tracing::info!("opening the accounts screen for setup"),
    }
    match fix {
        Fix::RemoveUser { id, .. } => provision::remove_user(&adb, id)
            .map(|()| format!("Removed user {id}."))
            .map_err(|e| e.to_string()),
        Fix::OpenAccounts => {
            provision::open_accounts(&adb);
            Ok("The accounts screen is open on the phone: remove every account listed there, then look again.".into())
        }
    }
}

/// A line of the final step's progress.
pub(super) enum Line {
    Doing(String),
    Done(String),
    Warn(String),
}

/// Where the APK comes from.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum ApkFrom {
    GitHub,
    File(Option<PathBuf>),
}

/// The whole of step 5, on its own thread.
pub(super) fn set_up(
    say: &Reporter<Line>,
    signer: Signer,
    phone_secret: Option<PhoneHash>,
    apk: ApkFrom,
    config: Config,
    links: &Links,
) -> Result<String, String> {
    // Fixed sentences, so they can be logged as shown.
    let done = |t: &str| {
        tracing::info!(step = t, "setup: done");
        say.send(Line::Done(t.into()))
    };
    let doing = |t: &str| {
        tracing::info!(step = t, "setup: doing");
        say.send(Line::Doing(t.into()))
    };
    let run = || -> Result<String, quitlock_core::Error> {
        doing("Looking for the phone over adb");
        let adb = provision::find_phone(None)?;
        let pre = Preflight::read(&adb)?;
        let package = match pre.quitlock_owner() {
            Some(package) => {
                done("QuitLock is already the device owner; it is kept as it is.");
                package.to_string()
            }
            None => {
                let blockers = pre.blockers();
                if let Some(first) = blockers.first() {
                    return Err(format!(
                        "something still stops setup: {} Go back to The phone and look again.",
                        provision::describe(first).0
                    )
                    .into());
                }
                let source = match apk {
                    ApkFrom::GitHub => release::fetch_matching(github::DEFAULT_REPO, &mut |p| {
                        say.send(match p {
                            release::Progress::NoMatch { .. } => Line::Warn(p.text()),
                            _ => Line::Doing(p.text()),
                        })
                    })?,
                    ApkFrom::File(Some(path)) => release::from_file(&path)?,
                    ApkFrom::File(None) => return Err("no APK file was chosen".into()),
                };
                let build = release::check_apk(&source.apk)?;
                match build.warning() {
                    Some(w) => say.send(Line::Warn(capital(w))),
                    None => done(
                        "The APK is the QuitLock release build, signed with the release certificate.",
                    ),
                }
                doing("Installing QuitLock");
                provision::install(&adb, &source.apk, build)?;
                done("Installed.");
                doing("Making QuitLock the device owner");
                provision::set_device_owner(&adb, build)?;
                done("QuitLock is the device owner.");
                if build == Build::Dev {
                    say.send(Line::Warn(
                        "A dev build can be removed at once and is not for real use.".into(),
                    ));
                }
                build.package().to_string()
            }
        };
        provision::start_app(&adb, &package);
        doing("Connecting to QuitLock on the phone");
        let over_adb = Reach {
            adb: None,
            transport: Transport::Adb,
            ..Reach::default()
        };
        let mut link = link::connect(
            &over_adb,
            &mut |w| say.send(Line::Doing(w.instruction())),
            &|| false,
        )?;
        let hashed = match phone_secret {
            Some(Ok(hashed)) => Some(hashed),
            Some(Err(why)) => {
                say.send(Line::Warn(format!(
                    "Your key's PIN or password cannot be your phone PIN or password: {why}. Rebuild the key from its recovery phrase under a new one, then send it from People."
                )));
                None
            }
            None => None,
        };
        doing("Sending your key and settings");
        for note in left_out_notes(&link.session.hello, &config) {
            say.send(Line::Warn(note));
        }
        let wants_wifi = config.wifi && link.session.hello.wifi_key.is_some();
        let enrolled = phone::enrol(&mut link, &signer, &[], None, &config, hashed.as_ref());
        link.finish();
        let enrolled = enrolled?;
        if wants_wifi {
            // A connection of its own: a phone just enrolled has a new device ID.
            let linked = link::connect(&over_adb, &mut |_| {}, &|| false)
                .map_err(quitlock_core::Error::from)
                .and_then(|mut link| {
                    let linked = wifi::set_up(&mut link, links, &signer);
                    link.finish();
                    linked
                });
            match linked {
                Ok(()) => done("This computer can connect over Wi-Fi too, while QuitLock is open on the phone."),
                Err(e) => say.send(Line::Warn(format!(
                    "This computer is not set up for Wi-Fi: {e}. Try again later from the Phone page."
                ))),
            }
        }
        Ok(match enrolled {
            Enrolled::Fresh { .. } => {
                done("Your key and settings are on the phone, and read back the same.");
                if hashed.is_some() {
                    done("Your key's PIN or password is your phone PIN or password too.");
                }
                "QuitLock is set up with your key and settings.".into()
            }
            Enrolled::RePaired { .. } => {
                done("Your key replaced the phone's old keys; the phone kept its settings.");
                if hashed.is_some() {
                    done("Your key's PIN or password is your phone PIN or password too.");
                }
                "Your new key is paired.".into()
            }
            Enrolled::Updated(sent) => {
                let text = match &sent.effect {
                    None => {
                        "Your key was already enrolled, and the phone already has these settings."
                            .to_string()
                    }
                    Some(effect) => format!(
                        "Your key was already enrolled, so the settings went as a change. {}",
                        phone::effect_text(effect)
                    ),
                };
                done(&text);
                if hashed.is_some() {
                    done("Your key's PIN or password is your phone PIN or password too.");
                }
                text
            }
        })
    };
    run().map_err(|e| {
        tracing::warn!(error = %e, "setup stopped");
        e.to_string()
    })
}

pub(super) fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}
