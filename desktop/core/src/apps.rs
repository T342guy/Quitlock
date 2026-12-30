//! Choosing apps by name (docs/src/guide/desktop-app.md, "Choosing apps"):
//! the apps on the phone, as it lists them when asked
//! (docs/src/protocol/sessions.md, "The apps"), and what choosing one does
//! to the settings. The rules are those of the phone's own Choose apps
//! (android/core/src/main/kotlin/org/quitlock/core/AppChoices.kt).
//!
//! Which apps are on a phone is shown and then forgotten: never logged,
//! never written down.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};

use crate::cjson::Value;
use crate::config::{self, Config};
use crate::session::{self, Error, Session};
use crate::status::{PhoneStatus, suspension_text};
use crate::{browsers, services};

/// The most icons one request may name (the phone refuses more).
pub const MAX_ICONS: usize = 12;
/// The largest icon taken, as a PNG: more than the phone sends.
const MAX_ICON_BYTES: usize = 48 * 1024;
/// The longest name shown.
const MAX_TITLE: usize = 60;

/// An app on the phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApp {
    pub package: String,
    /// The app's own name for itself. Any app can call itself anything.
    pub title: Option<String>,
    /// Where it came from, in the phone's words; empty when not known.
    pub source: String,
    /// What keeps it from running, as in [`crate::status::SuspendedApp::reason`].
    pub why: Option<String>,
    /// To run, it has to be on `allowlist`.
    pub needs_allowlist: bool,
    /// To run, it has to be on `browser_allowlist`.
    pub needs_browser_allowlist: bool,
    /// False for an app the phone cannot do without: blocking it does nothing.
    pub blockable: bool,
}

impl InstalledApp {
    /// An app known only by its package ID.
    pub fn by_id(package: &str) -> InstalledApp {
        let browser = browsers::of(package).is_some();
        InstalledApp {
            package: package.into(),
            title: None,
            source: String::new(),
            why: None,
            needs_allowlist: !browser,
            needs_browser_allowlist: browser,
            blockable: !config::needed_by_phone(package),
        }
    }

    /// What to call it: its own name, the name QuitLock knows it by, or its
    /// package ID.
    pub fn name(&self) -> &str {
        self.title
            .as_deref()
            .or_else(|| known_name(&self.package))
            .unwrap_or(&self.package)
    }

    /// Whether to list it under Allow: what does not run can be allowed, and
    /// what runs can be blocked.
    pub fn offered(&self, allowing: bool) -> bool {
        if allowing {
            self.why.is_some()
        } else {
            self.why.is_none() && self.blockable
        }
    }

    /// Whether `search` finds it, by name or package ID.
    pub fn found_by(&self, search: &str) -> bool {
        let search = search.trim().to_lowercase();
        self.name().to_lowercase().contains(&search) || self.package.contains(&search)
    }

    fn from_value(value: &Value) -> Option<InstalledApp> {
        let text = |key: &str| match value.get(key) {
            Some(Value::String(s)) => Some(s.as_str()),
            _ => None,
        };
        let package = text("package").filter(|p| config::package_ok(p))?;
        let needs = session::strings(value, "needs");
        Some(InstalledApp {
            package: package.into(),
            title: text("title").and_then(clean_title),
            source: text("source").and_then(clean_title).unwrap_or_default(),
            why: text("why").map(String::from),
            needs_allowlist: needs.iter().any(|n| n == "allowlist"),
            needs_browser_allowlist: needs.iter().any(|n| n == "browser_allowlist"),
            blockable: matches!(value.get("blockable"), Some(Value::Bool(true))),
        })
    }
}

/// The name of a browser or service QuitLock knows by its package ID.
pub fn known_name(package: &str) -> Option<&'static str> {
    browsers::of(package).map(|b| b.name).or_else(|| {
        services::KNOWN
            .iter()
            .find(|s| s.packages.contains(&package))
            .map(|s| s.name)
    })
}

/// A name an app gave itself, made safe to show: on one line, not too long,
/// and without characters that move the words around it or a terminal's
/// cursor. The phone does the same; this does not rely on it.
pub fn clean_title(title: &str) -> Option<String> {
    let visible: String = title
        .chars()
        .filter(|c| !is_invisible(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let line = visible.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= MAX_TITLE {
        return (!line.is_empty()).then_some(line);
    }
    let short: String = line.chars().take(MAX_TITLE - 1).collect();
    Some(format!("{}…", short.trim_end()))
}

/// Unicode's format characters: direction marks, joiners, tags.
fn is_invisible(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}'
        | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}'
        | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

/// Ask the phone for its apps, sorted by name. Only a phone whose hello
/// says `apps` may be asked: an older one would end the connection.
pub fn fetch<S: Read + Write>(session: &mut Session<S>) -> Result<Vec<InstalledApp>, Error> {
    if !session.hello.apps {
        return Err(Error::Protocol(
            "this version of QuitLock on the phone cannot list its apps".into(),
        ));
    }
    let answer = session.request("apps")?;
    let Some(Value::Array(items)) = answer.get("apps") else {
        return Err(Error::Protocol("no list of apps".into()));
    };
    let apps = sorted(items.iter().filter_map(InstalledApp::from_value));
    tracing::debug!(apps = apps.len(), "the phone listed its apps");
    Ok(apps)
}

/// The icons of `packages` (at most [`MAX_ICONS`] are asked for), as PNG
/// files from the phone: not to be trusted. Those it leaves out have none.
pub fn icons<S: Read + Write>(
    session: &mut Session<S>,
    packages: &[String],
) -> Result<BTreeMap<String, Vec<u8>>, Error> {
    let asked = &packages[..packages.len().min(MAX_ICONS)];
    if !session.hello.apps || asked.is_empty() {
        return Ok(BTreeMap::new());
    }
    let names = Value::Array(asked.iter().map(Value::string).collect());
    let answer = session.request_with("app_icons", vec![("packages", names)])?;
    let Some(Value::Array(items)) = answer.get("icons") else {
        return Err(Error::Protocol("no list of icons".into()));
    };
    Ok(items
        .iter()
        .filter_map(|item| match (item.get("package"), item.get("png")) {
            (Some(Value::String(package)), Some(Value::String(png)))
                if asked.contains(package) && png.len() <= 2 * MAX_ICON_BYTES =>
            {
                Some((package.clone(), hex::decode(png).ok()?))
            }
            _ => None,
        })
        .collect())
}

/// What can be chosen on a phone that cannot list its apps: the services
/// QuitLock knows, and the apps that are suspended or on a list.
pub fn known(status: &PhoneStatus, config: &Config) -> Vec<InstalledApp> {
    let mut apps: BTreeMap<&str, InstalledApp> = BTreeMap::new();
    let listed = [
        &config.app_blocklist,
        &config.app_allowlist,
        &config.browser_allowlist,
    ];
    let services = services::KNOWN.iter().flat_map(|s| s.packages).copied();
    for package in listed
        .into_iter()
        .flatten()
        .map(String::as_str)
        .chain(services)
    {
        let mut app = InstalledApp::by_id(package);
        if config.app_blocklist.contains(package) {
            app.why = Some("blocklist".into());
            // It ran before it was blocked, for all this computer knows.
            app.needs_allowlist = false;
            app.needs_browser_allowlist = false;
        }
        apps.insert(package, app);
    }
    for suspended in &status.suspended {
        let browser = suspended.reason == "browser";
        apps.insert(
            &suspended.package,
            InstalledApp {
                title: suspended.label.clone(),
                why: Some(suspended.reason.clone()),
                needs_allowlist: !browser && suspended.reason != "blocklist",
                needs_browser_allowlist: browser,
                ..InstalledApp::by_id(&suspended.package)
            },
        );
    }
    sorted(apps.into_values())
}

/// Each app once, by name, as a person reads them; two of the same name
/// keep a fixed order.
fn sorted(apps: impl Iterator<Item = InstalledApp>) -> Vec<InstalledApp> {
    let once: BTreeMap<String, InstalledApp> = apps.map(|a| (a.package.clone(), a)).collect();
    let mut apps: Vec<InstalledApp> = once.into_values().collect();
    apps.sort_by_key(|a| a.name().to_lowercase());
    apps
}

/// The line under an app's name: where it came from, and why it does not
/// run. With `twin`, another app has the same name, so the package ID shows
/// which is which; it also shows when nothing else is known.
pub fn line(app: &InstalledApp, twin: bool) -> String {
    let mut parts = Vec::new();
    if !app.source.is_empty() {
        parts.push(app.source.clone());
    }
    if let Some(why) = &app.why {
        parts.push(suspension_text(why).to_string());
    }
    let named = app.name() != app.package;
    if named && (twin || parts.is_empty()) {
        parts.push(app.package.clone());
    }
    parts.join(" · ")
}

/// Block `package` in `draft`. It stays on the lists that allow it: the
/// blocklist wins over them.
pub fn block(draft: &mut Config, package: &str) {
    draft.app_blocklist.insert(package.into());
}

/// Take `app` off the blocklist in `draft`, and put it on every list it
/// needs to run.
pub fn allow(draft: &mut Config, app: &InstalledApp) {
    draft.app_blocklist.remove(&app.package);
    if app.needs_allowlist {
        draft.app_allowlist.insert(app.package.clone());
    }
    if app.needs_browser_allowlist {
        draft.browser_allowlist.insert(app.package.clone());
    }
}

/// The three lists a choice edits.
fn lists(config: &mut Config) -> [&mut BTreeSet<String>; 3] {
    [
        &mut config.app_blocklist,
        &mut config.app_allowlist,
        &mut config.browser_allowlist,
    ]
}

/// Put `package` back on the lists it is on in `current`, and off the
/// others: the choice taken back.
pub fn undo(draft: &mut Config, current: &Config, package: &str) {
    for (list, was) in lists(draft).into_iter().zip(lists(&mut current.clone())) {
        if was.contains(package) {
            list.insert(package.into());
        } else {
            list.remove(package);
        }
    }
}

/// Whether `draft` blocks `package` and `current` does not.
pub fn blocks(draft: &Config, current: &Config, package: &str) -> bool {
    draft.app_blocklist.contains(package) && !current.app_blocklist.contains(package)
}

/// Whether `draft` allows `package` more than `current` does, and does not
/// block it.
pub fn allows(draft: &Config, current: &Config, package: &str) -> bool {
    let added = |now: &BTreeSet<String>, was: &BTreeSet<String>| {
        now.contains(package) && !was.contains(package)
    };
    !draft.app_blocklist.contains(package)
        && (current.app_blocklist.contains(package)
            || added(&draft.app_allowlist, &current.app_allowlist)
            || added(&draft.browser_allowlist, &current.browser_allowlist))
}

/// What changed on the app lists between `from` and `to`, made to `onto` as
/// well, which may have changed in other ways since.
pub fn carry(from: &Config, to: &Config, onto: &mut Config) {
    let (mut from, mut to) = (from.clone(), to.clone());
    for ((from, to), onto) in lists(&mut from)
        .into_iter()
        .zip(lists(&mut to))
        .zip(lists(onto))
    {
        onto.retain(|p| to.contains(p) || !from.contains(p));
        onto.extend(to.difference(from).cloned());
    }
}

// They talk to the fake phone, which is part of the desktop feature.
#[cfg(all(test, feature = "desktop"))]
#[path = "apps_tests.rs"]
mod tests;
