//! The phone's status answer, typed (docs/src/protocol/sessions.md). Read
//! over an unsigned connection: for display, never for decisions the phone
//! does not check itself.

use crate::cjson::Value;
use crate::config::Config;
use crate::eventlog::Described;
use crate::rule::Rule;
use crate::session;

/// A change counting down on the phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    /// `config`, `exit`, `update`, ... ([`crate::eventlog::pending_kind`] says it in words).
    pub kind: String,
    pub remaining_ms: Option<u64>,
    /// When it takes effect (ms since 1970).
    pub deadline: Option<u64>,
}

/// A change waiting on the phone for approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// The bundle type: `config`, `update`, `exit`, ...
    pub kind: String,
    pub approved: Vec<String>,
    pub needs: Vec<String>,
    pub expires: Option<u64>,
    /// The partner keys that have signed it.
    pub approved_partners: Vec<[u8; 32]>,
    /// How many more partners must approve.
    pub partners_needed: u64,
}

/// An app QuitLock keeps suspended on an armed phone, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuspendedApp {
    pub package: String,
    /// `blocklist`, `standard_blocklist`, `browser`, `vpn`, `untrusted_source` or `needs_approval`.
    pub reason: String,
    /// The app's own name for itself; None from an app that does not say.
    pub label: Option<String>,
}

impl SuspendedApp {
    /// Why it is suspended, in words.
    pub fn why(&self) -> &str {
        suspension_text(&self.reason)
    }

    /// Its name: what the app calls itself, else the name QuitLock knows
    /// it by, else the package ID.
    pub fn name(&self) -> &str {
        self.label
            .as_deref()
            .or_else(|| crate::apps::known_name(&self.package))
            .unwrap_or(&self.package)
    }

    /// [config] with this app allowed: a browser on `browser_allowlist`,
    /// another app, such as one with a VPN or on QuitLock's standard
    /// blocklist, on `allowlist`. None for a blocklisted app, which is taken
    /// off the blocklist instead, or one already on the list. A loosening
    /// change either way, so it waits out the delay.
    pub fn allowed_in(&self, config: &Config) -> Option<Config> {
        let mut allowed = config.clone();
        let list = match self.reason.as_str() {
            "browser" => &mut allowed.browser_allowlist,
            "standard_blocklist" | "vpn" | "untrusted_source" | "needs_approval" => {
                &mut allowed.app_allowlist
            }
            _ => return None,
        };
        list.insert(self.package.clone()).then_some(allowed)
    }
}

/// Why an app is suspended, in words ([`SuspendedApp::reason`]).
pub fn suspension_text(reason: &str) -> &str {
    match reason {
        "blocklist" => "on the blocklist",
        "standard_blocklist" => "on QuitLock's standard blocklist",
        "browser" => "a browser QuitLock cannot manage",
        "vpn" => "has a VPN, which can get around the DNS filter",
        "untrusted_source" => "not from a trusted store",
        "needs_approval" => "needs approval",
        other => other,
    }
}

/// What the phone says about itself.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PhoneStatus {
    /// `armed`, `unarmed` or `not_owner`.
    pub state: String,
    /// `none` (no keys yet), `solo` or `partner`.
    pub mode: String,
    pub owner_keys: Vec<[u8; 32]>,
    /// Up to ten; none in solo mode.
    pub partner_keys: Vec<[u8; 32]>,
    /// The partners' rule in force; None in solo mode, or from an app that has none.
    pub rule: Option<Rule>,
    /// None until settings have reached the phone.
    pub dns_host: Option<String>,
    pub delay_tier: Option<String>,
    /// The config's fallback DNS filter; None without one, or from an app that has none.
    pub dns_fallback: Option<String>,
    /// Private DNS is set to the fallback, since the DNS filter did not answer.
    pub dns_fallback_in_use: bool,
    /// The phone's own switch for connecting over Wi-Fi. None before settings
    /// have reached it, or from 1.0.0-rc5 and older, where the config says.
    pub wifi: Option<bool>,
    /// The last self-check's problems; None when not reported.
    pub self_check: Option<Vec<String>>,
    pub pending: Option<Pending>,
    /// The kind of phone lock each role has (`pin` or `password`).
    pub owner_lock: Option<String>,
    pub partner_lock: Option<String>,
    pub waiting: Option<Waiting>,
    /// The apps kept suspended, while armed; empty from an app that does not say.
    pub suspended: Vec<SuspendedApp>,
    /// Whether the phone is waiting for a partner key; None from an app that
    /// says so only in the hello. See [`PhoneStatus::partner_ready_or`].
    pub partner_ready: Option<bool>,
}

fn text(value: &Value, key: &str) -> Option<String> {
    match value.get(key) {
        Some(Value::String(s)) => Some(s.clone()),
        _ => None,
    }
}

fn int(value: &Value, key: &str) -> Option<u64> {
    match value.get(key) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

fn key(value: &Value) -> Option<[u8; 32]> {
    match value {
        Value::String(text) => hex::decode(text).ok()?.try_into().ok(),
        _ => None,
    }
}

impl PhoneStatus {
    /// Read a `status` answer. Anything missing or malformed is left out.
    pub fn parse(status: &Value) -> PhoneStatus {
        let lock = |role: &str| -> Option<String> {
            match status.get("phone_secrets")?.get(role)? {
                Value::String(kind) => Some(kind.clone()),
                _ => None,
            }
        };
        PhoneStatus {
            state: text(status, "state").unwrap_or_default(),
            mode: text(status, "mode").unwrap_or_default(),
            owner_keys: match status.get("owner_keys") {
                Some(Value::Array(keys)) => keys.iter().filter_map(key).collect(),
                _ => Vec::new(),
            },
            partner_keys: match status.get("partner_keys") {
                Some(Value::Array(keys)) => keys.iter().filter_map(key).collect(),
                _ => Vec::new(),
            },
            rule: status.get("rule").and_then(Rule::parse),
            dns_host: text(status, "dns_host"),
            delay_tier: text(status, "delay_tier"),
            dns_fallback: text(status, "dns_fallback"),
            dns_fallback_in_use: matches!(
                status.get("dns_fallback_in_use"),
                Some(Value::Bool(true))
            ),
            wifi: match status.get("wifi") {
                Some(Value::Bool(on)) => Some(*on),
                _ => None,
            },
            self_check: match status.get("self_check") {
                Some(Value::Array(items)) => Some(
                    items
                        .iter()
                        .filter_map(|p| match p {
                            Value::String(s) => Some(s.clone()),
                            _ => None,
                        })
                        .collect(),
                ),
                _ => None,
            },
            pending: status.get("pending").map(|p| Pending {
                kind: text(p, "kind").unwrap_or_default(),
                remaining_ms: int(p, "remaining_ms"),
                deadline: int(p, "deadline"),
            }),
            owner_lock: lock("owner"),
            partner_lock: lock("partner"),
            suspended: match status.get("suspended") {
                Some(Value::Array(apps)) => apps
                    .iter()
                    .filter_map(|app| {
                        Some(SuspendedApp {
                            package: text(app, "package")?,
                            reason: text(app, "reason").unwrap_or_default(),
                            label: text(app, "label").and_then(|l| crate::apps::clean_title(&l)),
                        })
                    })
                    .collect(),
                _ => Vec::new(),
            },
            waiting: status.get("waiting").map(|w| Waiting {
                kind: text(w, "type").unwrap_or_default(),
                approved: session::strings(w, "approved"),
                needs: session::strings(w, "needs"),
                expires: int(w, "expires"),
                approved_partners: match w.get("approved_partners") {
                    Some(Value::Array(keys)) => keys.iter().filter_map(key).collect(),
                    _ => Vec::new(),
                },
                // An older app needs one partner at most.
                partners_needed: int(w, "partners_needed").unwrap_or_else(|| {
                    u64::from(session::strings(w, "needs").iter().any(|r| r == "partner"))
                }),
            }),
            partner_ready: match status.get("partner_ready") {
                Some(Value::Bool(ready)) => Some(*ready),
                _ => None,
            },
        }
    }

    /// Whether the phone is waiting for a partner key. The hello says so
    /// too, but it is read once per connection and goes stale when the
    /// owner taps Add a partner while connected; `from_hello` is for an app
    /// whose status does not say.
    pub fn partner_ready_or(&self, from_hello: bool) -> bool {
        self.partner_ready.unwrap_or(from_hello)
    }

    /// Whether connecting over Wi-Fi is on: the phone's switch, or `config`'s
    /// word on a phone that has none.
    pub fn wifi_on(&self, config: Option<&Config>) -> bool {
        self.wifi
            .unwrap_or_else(|| config.is_some_and(|config| config.wifi))
    }

    pub fn armed(&self) -> bool {
        self.state == "armed"
    }

    pub fn is_owner(&self) -> bool {
        !self.state.is_empty() && self.state != "not_owner"
    }

    /// Keys are enrolled, so the phone takes signed changes.
    pub fn has_keys(&self) -> bool {
        self.is_owner() && !self.mode.is_empty() && self.mode != "none"
    }

    /// The DNS filter in words: the host, or the fallback while it is in use.
    /// None until settings have reached the phone.
    pub fn dns_text(&self) -> Option<String> {
        let host = self.dns_host.as_deref()?;
        Some(match (&self.dns_fallback, self.dns_fallback_in_use) {
            (Some(fallback), true) => {
                format!("{fallback}, the fallback, while {host} does not answer")
            }
            _ => host.to_string(),
        })
    }

    /// Settings have reached the phone.
    pub fn has_settings(&self) -> bool {
        self.dns_host.is_some()
    }

    pub fn partnered(&self) -> bool {
        self.mode == "partner"
    }

    /// The rule in force: as reported, or the default for a partnered phone
    /// whose app does not say.
    pub fn rule_in_force(&self) -> Option<Rule> {
        if !self.partnered() {
            return None;
        }
        let partners = (self.partner_keys.len() as u64).max(1);
        Some(self.rule.unwrap_or_default().clamped_to(partners))
    }

    /// The stage the phone is at, in the words its main screen uses.
    pub fn stage(&self) -> Stage {
        if !self.is_owner() {
            Stage::NotSetUp
        } else if !self.has_keys() {
            Stage::AlmostSetUp
        } else if self.armed() {
            Stage::Armed
        } else {
            Stage::NotArmed
        }
    }
}

/// The phone's setup stage, as its main screen shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// QuitLock is not the device owner.
    NotSetUp,
    /// Device owner, but no key and settings yet.
    AlmostSetUp,
    NotArmed,
    Armed,
}

impl Stage {
    pub fn title(self) -> &'static str {
        match self {
            Stage::NotSetUp => "Not set up",
            Stage::AlmostSetUp => "Almost set up",
            Stage::NotArmed => "Not armed",
            Stage::Armed => "Armed",
        }
    }

    /// One sentence on what comes next.
    pub fn sentence(self) -> &'static str {
        match self {
            Stage::NotSetUp => {
                "QuitLock is not the phone's device owner yet. Set the phone up from this computer."
            }
            Stage::AlmostSetUp => {
                "QuitLock runs the phone, but your key and settings have not reached it yet. Run setup again."
            }
            Stage::NotArmed => "Ready. Nothing is enforced until you tap Arm on the phone.",
            Stage::Armed => "Protection is on. Loosening anything waits out the delay.",
        }
    }
}

/// A waiting change's type in words: "a config change", "an app update", ...
pub fn waiting_kind_text(kind: &str) -> &str {
    match kind {
        "config" => "a config change",
        "update" => "an app update",
        "key_add" => "a new key",
        "key_remove" => "removing an owner key",
        "partner_remove" => "removing a partner",
        "rule" => "a change to the partners' rule",
        "phone_secret" => "setting a phone PIN or password",
        "exit" => "removing QuitLock",
        other => other,
    }
}

/// A phone lock kind in words; None when there is none.
pub fn lock_text(kind: Option<&str>) -> Option<String> {
    Some(match kind? {
        "pin" => "PIN".to_string(),
        "password" => "password".to_string(),
        other => other.to_string(),
    })
}

/// How long the countdown runs in all, from when it started (the last
/// `pending_start` in the log); at least the time left, and never 0.
pub fn countdown_total(history: &[Described], remaining: u64) -> u64 {
    history
        .iter()
        .rev()
        .find(|d| d.entry.kind == "pending_start")
        .and_then(|d| match d.entry.data.get("delay_ms") {
            Some(Value::Int(ms)) => Some(*ms),
            _ => None,
        })
        .unwrap_or(remaining)
        .max(remaining)
        .max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(fields: Vec<(&str, Value)>) -> Value {
        Value::object(fields)
    }

    fn s(text: &str) -> Value {
        Value::string(text)
    }

    #[test]
    fn a_fresh_device_owner() {
        let status = PhoneStatus::parse(&obj(vec![
            ("state", s("unarmed")),
            ("mode", s("none")),
            ("owner_keys", Value::Array(vec![])),
        ]));
        assert_eq!(status.stage(), Stage::AlmostSetUp);
        assert!(!status.has_settings());
        assert!(status.pending.is_none() && status.waiting.is_none());
    }

    #[test]
    fn a_suspended_app_is_named_where_quitlock_knows_it() {
        let name = |package: &str| {
            let app = SuspendedApp {
                package: package.into(),
                reason: "blocklist".into(),
                label: None,
            };
            app.name().to_string()
        };
        assert_eq!(name("org.mozilla.firefox"), "Firefox");
        assert_eq!(name("com.reddit.frontpage"), "Reddit");
        assert_eq!(name("org.example.notes"), "org.example.notes");
        // A phone since 1.0.0-rc5 says what the app calls itself.
        let status = PhoneStatus::parse(
            &Value::parse(
                r#"{"suspended":[{"label":"My  notes","package":"org.example.notes","reason":"blocklist"}]}"#
                    .as_bytes(),
            )
            .unwrap(),
        );
        assert_eq!(status.suspended[0].name(), "My notes");
    }

    /// The fallback shows only while it is in use, and only from an app that reports it.
    #[test]
    fn the_dns_line_names_the_fallback_while_in_use() {
        let with = |fallback: Option<&str>, in_use: Option<bool>| {
            let mut fields = vec![("dns_host", s("family.example"))];
            if let Some(fallback) = fallback {
                fields.push(("dns_fallback", s(fallback)));
            }
            if let Some(in_use) = in_use {
                fields.push(("dns_fallback_in_use", Value::Bool(in_use)));
            }
            PhoneStatus::parse(&obj(fields)).dns_text().unwrap()
        };
        assert_eq!(with(None, None), "family.example");
        assert_eq!(with(Some("other.example"), Some(false)), "family.example");
        assert_eq!(
            with(Some("other.example"), Some(true)),
            "other.example, the fallback, while family.example does not answer"
        );
        assert_eq!(PhoneStatus::default().dns_text(), None);
    }

    /// The phone's switch wins over its config, which only says how it was
    /// set up; a phone without the switch goes by the config.
    #[test]
    fn the_phones_wifi_switch_comes_before_its_config() {
        let config = |wifi| Config {
            wifi,
            ..Config::default_config()
        };
        let switch = |on| PhoneStatus::parse(&obj(vec![("wifi", Value::Bool(on))]));
        assert!(!switch(false).wifi_on(Some(&config(true))));
        assert!(switch(true).wifi_on(Some(&config(false))));
        let older = PhoneStatus::parse(&obj(vec![]));
        assert_eq!(older.wifi, None);
        assert!(older.wifi_on(Some(&config(true))));
        assert!(!older.wifi_on(Some(&config(false))));
        assert!(!older.wifi_on(None));
    }

    #[test]
    fn not_device_owner() {
        let status = PhoneStatus::parse(&obj(vec![("state", s("not_owner")), ("mode", s("none"))]));
        assert_eq!(status.stage(), Stage::NotSetUp);
        assert_eq!(PhoneStatus::default().stage(), Stage::NotSetUp);
    }

    #[test]
    fn armed_with_a_countdown_and_a_waiting_change() {
        let status = obj(vec![
            ("state", s("armed")),
            ("mode", s("partner")),
            ("owner_keys", Value::strings(["11".repeat(32)])),
            ("partner_keys", Value::strings(["22".repeat(32)])),
            ("dns_host", s("family.example")),
            ("delay_tier", s("long")),
            ("self_check", Value::strings(["proxy"])),
            (
                "pending",
                obj(vec![
                    ("kind", s("config")),
                    ("remaining_ms", Value::Int(5000)),
                    ("deadline", Value::Int(99)),
                ]),
            ),
            ("phone_secrets", obj(vec![("owner", s("pin"))])),
            (
                "waiting",
                obj(vec![
                    ("type", s("exit")),
                    ("approved", Value::strings(["owner"])),
                    ("needs", Value::strings(["partner"])),
                    ("expires", Value::Int(7)),
                ]),
            ),
        ]);
        let s = PhoneStatus::parse(&status);
        assert_eq!(s.stage(), Stage::Armed);
        assert!(s.partnered() && s.has_settings());
        assert_eq!(s.owner_keys, vec![[0x11; 32]]);
        assert_eq!(s.partner_keys, vec![[0x22; 32]]);
        assert_eq!(s.rule_in_force(), Some(Rule::default()));
        assert_eq!(s.self_check.as_deref(), Some(&["proxy".to_string()][..]));
        let pending = s.pending.unwrap();
        assert_eq!(
            (
                pending.kind.as_str(),
                pending.remaining_ms,
                pending.deadline
            ),
            ("config", Some(5000), Some(99))
        );
        assert_eq!(s.owner_lock.as_deref(), Some("pin"));
        assert_eq!(s.partner_lock, None);
        let waiting = s.waiting.unwrap();
        assert_eq!(waiting_kind_text(&waiting.kind), "removing QuitLock");
        assert_eq!(waiting.needs, ["partner"]);
        assert_eq!(waiting.expires, Some(7));
        assert_eq!(waiting.partners_needed, 1);
    }

    #[test]
    fn several_partners_and_a_rule() {
        let rule = Rule {
            delayed: 1,
            at_once: 2,
            tighten: 2,
        };
        let s = PhoneStatus::parse(&obj(vec![
            ("state", s("armed")),
            ("mode", s("partner")),
            ("owner_keys", Value::strings(["11".repeat(32)])),
            (
                "partner_keys",
                Value::strings(["22".repeat(32), "33".repeat(32)]),
            ),
            ("rule", rule.to_value()),
            (
                "waiting",
                obj(vec![
                    ("type", s("config")),
                    ("approved", Value::strings(["owner", "partner"])),
                    ("approved_partners", Value::strings(["33".repeat(32)])),
                    ("needs", Value::strings(["partner"])),
                    ("partners_needed", Value::Int(1)),
                ]),
            ),
        ]));
        assert_eq!(s.partner_keys, vec![[0x22; 32], [0x33; 32]]);
        assert_eq!(s.rule_in_force(), Some(rule));
        let waiting = s.waiting.unwrap();
        assert_eq!(waiting.approved_partners, vec![[0x33; 32]]);
        assert_eq!(waiting.partners_needed, 1);
    }

    #[test]
    fn partner_ready_is_read_with_the_hello_as_fallback() {
        let ready = PhoneStatus::parse(&obj(vec![("partner_ready", Value::Bool(true))]));
        assert_eq!(ready.partner_ready, Some(true));
        // The status is current: a stale hello does not change it.
        assert!(ready.partner_ready_or(false));
        let stopped = PhoneStatus::parse(&obj(vec![("partner_ready", Value::Bool(false))]));
        assert!(!stopped.partner_ready_or(true));
        // An app that says it only in the hello.
        let older = PhoneStatus::parse(&obj(vec![("state", s("unarmed"))]));
        assert_eq!(older.partner_ready, None);
        assert!(older.partner_ready_or(true));
        assert!(!older.partner_ready_or(false));
    }

    #[test]
    fn suspended_apps_are_read_and_can_be_allowed() {
        let app =
            |package: &str, reason: &str| obj(vec![("package", s(package)), ("reason", s(reason))]);
        let status = PhoneStatus::parse(&obj(vec![
            ("state", s("armed")),
            (
                "suspended",
                Value::Array(vec![
                    app("com.example.browser", "browser"),
                    app("com.example.sideloaded", "untrusted_source"),
                    app("com.example.blocked", "blocklist"),
                    // Malformed: left out.
                    obj(vec![("reason", s("browser"))]),
                ]),
            ),
        ]));
        let [browser, sideloaded, blocked] = &status.suspended[..] else {
            panic!("three apps: {:?}", status.suspended);
        };
        assert_eq!(browser.why(), "a browser QuitLock cannot manage");
        let config = Config::default_config();
        let allowed = browser.allowed_in(&config).unwrap();
        assert!(allowed.browser_allowlist.contains("com.example.browser"));
        assert_eq!(allowed.app_allowlist, config.app_allowlist);
        let allowed = sideloaded.allowed_in(&config).unwrap();
        assert!(allowed.app_allowlist.contains("com.example.sideloaded"));
        // Already allowed: nothing to change.
        assert_eq!(sideloaded.allowed_in(&allowed), None);
        // A blocklisted app is taken off the blocklist instead.
        assert_eq!(blocked.allowed_in(&config), None);
        // One on QuitLock's own list, or with a VPN, goes on the allowlist.
        for (reason, why) in [
            ("standard_blocklist", "on QuitLock's standard blocklist"),
            ("vpn", "has a VPN, which can get around the DNS filter"),
        ] {
            let app = SuspendedApp {
                package: "com.example.vpn".into(),
                reason: reason.into(),
                label: None,
            };
            assert_eq!(app.why(), why);
            let allowed = app.allowed_in(&config).unwrap();
            assert!(allowed.app_allowlist.contains("com.example.vpn"));
            assert_eq!(allowed.browser_allowlist, config.browser_allowlist);
        }
        assert!(
            PhoneStatus::parse(&obj(vec![("state", s("unarmed"))]))
                .suspended
                .is_empty()
        );
    }
}
