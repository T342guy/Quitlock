//! The phone's status answer, typed (docs/src/protocol/sessions.md). Read
//! over an unsigned connection: for display, never for decisions the phone
//! does not check itself.

use crate::cjson::Value;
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
    /// The last self-check's problems; None when not reported.
    pub self_check: Option<Vec<String>>,
    pub pending: Option<Pending>,
    /// The kind of phone lock each role has (`pin`, `password`, `screen_lock`).
    pub owner_lock: Option<String>,
    pub partner_lock: Option<String>,
    pub waiting: Option<Waiting>,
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
            partner_keys: match (status.get("partner_keys"), status.get("partner_key")) {
                (Some(Value::Array(keys)), _) => keys.iter().filter_map(key).collect(),
                // An app from before several partners.
                (None, Some(one)) => key(one).into_iter().collect(),
                _ => Vec::new(),
            },
            rule: status.get("rule").and_then(Rule::parse),
            dns_host: text(status, "dns_host"),
            delay_tier: text(status, "delay_tier"),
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
        }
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
        "phone_secret_allow" => "a phone PIN or password reset",
        "exit" => "removing QuitLock",
        other => other,
    }
}

/// A phone lock kind in words; None when there is none.
pub fn lock_text(kind: Option<&str>) -> Option<String> {
    Some(match kind? {
        "pin" => "PIN".to_string(),
        "password" => "password".to_string(),
        "screen_lock" => "the phone's screen lock".to_string(),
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
            ("partner_key", s(&"22".repeat(32))),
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
        // An app from before several partners reports one key.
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
}
