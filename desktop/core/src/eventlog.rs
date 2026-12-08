//! The phone's event log (docs/src/protocol/event-log.md): parsing, checking
//! the hash chain, and describing each entry in plain words.
//!
//! An entry is one line of canonical JSON with `i` (its number), `t` (the
//! phone's clock, Unix milliseconds), `kind`, `prev` (SHA-256 of the previous
//! line's bytes, 64 zeros for entry 0) and `data`. The chain is checked over
//! the exact lines received; nothing is re-encoded first.
//!
//! The log is read over an unsigned session, so it is a record to look at,
//! not proof: the chain shows entries were not edited, dropped or reordered
//! after the fact by anything that did not also rewrite every later entry.

use sha2::{Digest, Sha256};

use crate::cjson::Value;
use crate::config::{self, Config};
use crate::rule::Rule;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub index: u64,
    pub time_ms: u64,
    pub kind: String,
    pub data: Value,
}

/// How an entry should be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Routine: sessions, accepted tightening changes.
    Plain,
    /// Protection went up or a problem cleared.
    Good,
    /// Something loosening started or finished, or a key changed.
    Notice,
    /// Refused bundles, self-check problems, failures, protection removed.
    Alert,
}

/// An entry described for people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Described {
    pub entry: Entry,
    pub text: String,
    /// Further lines: for a new config, what changed.
    pub details: Vec<String>,
    pub tone: Tone,
}

/// What a check of the chain found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chain {
    /// Every line follows from the one before. `from_start` is false when the
    /// first line is not entry 0: the phone dropped older entries (it keeps
    /// the last 5000), so the first link cannot be checked.
    Intact {
        from_start: bool,
    },
    /// The line at `position` (0-based) does not follow from the one before,
    /// or cannot be read.
    Broken {
        position: usize,
        why: String,
    },
    Empty,
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

pub fn parse(line: &str) -> Result<Entry, String> {
    let value = Value::parse(line.as_bytes()).map_err(|e| format!("not canonical JSON: {e}"))?;
    let int = |key: &str| match value.get(key) {
        Some(Value::Int(n)) => Ok(*n),
        _ => Err(format!("no '{key}'")),
    };
    let kind = match value.get("kind") {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("no 'kind'".into()),
    };
    let data = match value.get("data") {
        Some(data @ Value::Object(_)) => data.clone(),
        _ => return Err("no 'data'".into()),
    };
    Ok(Entry {
        index: int("i")?,
        time_ms: int("t")?,
        kind,
        data,
    })
}

fn prev_of(line: &str) -> Option<[u8; 32]> {
    match Value::parse(line.as_bytes()).ok()?.get("prev") {
        Some(Value::String(text)) => hex::decode(text).ok()?.try_into().ok(),
        _ => None,
    }
}

/// Check that `lines` form one unbroken chain.
pub fn verify(lines: &[String]) -> Chain {
    if lines.is_empty() {
        return Chain::Empty;
    }
    let mut from_start = false;
    let mut previous: Option<(u64, [u8; 32])> = None;
    for (position, line) in lines.iter().enumerate() {
        let broken = |why: &str| Chain::Broken {
            position,
            why: why.to_string(),
        };
        let entry = match parse(line) {
            Ok(entry) => entry,
            Err(e) => return broken(&e),
        };
        let Some(prev) = prev_of(line) else {
            return broken("no 'prev' hash");
        };
        match previous {
            None => {
                if entry.index == 0 {
                    if prev != [0u8; 32] {
                        return broken("entry 0 does not start the chain");
                    }
                    from_start = true;
                }
            }
            Some((index, hash)) => {
                if entry.index != index + 1 {
                    return broken("entries are missing or out of order");
                }
                if prev != hash {
                    return broken("does not follow from the entry before it");
                }
            }
        }
        previous = Some((entry.index, sha256(line.as_bytes())));
    }
    Chain::Intact { from_start }
}

fn str_of<'a>(data: &'a Value, key: &str) -> &'a str {
    match data.get(key) {
        Some(Value::String(s)) => s,
        _ => "",
    }
}

fn int_of(data: &Value, key: &str) -> Option<u64> {
    match data.get(key) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

/// "3 h", "1 d 12 h", "5 min".
pub fn duration(ms: u64) -> String {
    let s = ms.div_ceil(1000);
    let (d, h, m) = (s / 86_400, s % 86_400 / 3600, s % 3600 / 60);
    match (d, h, m) {
        (0, 0, 0) => format!("{s} s"),
        (0, 0, m) => format!("{m} min"),
        (0, h, 0) => format!("{h} h"),
        (0, h, m) => format!("{h} h {m} min"),
        (d, 0, _) => format!("{d} d"),
        (d, h, _) => format!("{d} d {h} h"),
    }
}

/// The partner key IDs in a `keys` entry (16 hex digits each), in the
/// present form or the one-partner form before it.
fn partner_key_ids(data: &Value) -> Vec<String> {
    let short = |id: &str| id.chars().take(16).collect::<String>();
    match (data.get("partner_key_ids"), data.get("partner_key_id")) {
        (Some(Value::Array(ids)), _) => ids
            .iter()
            .filter_map(|id| match id {
                Value::String(id) => Some(short(id)),
                _ => None,
            })
            .collect(),
        (None, Some(Value::String(id))) if !id.is_empty() => vec![short(id)],
        _ => Vec::new(),
    }
}

/// What a pending action is, in words.
pub fn pending_kind(kind: &str) -> &str {
    match kind {
        "config" => "a config change that loosens protection",
        "key_add" => "adding an owner key",
        "key_remove" => "removing a key",
        "exit" => "removing QuitLock",
        "key_replacement" => "allowing a new key to be paired",
        "update" => "installing an app update",
        "partner_remove" => "removing a partner",
        "rule" => "a partners' rule that asks less of them",
        other => other,
    }
}

fn bundle_type(kind: &str) -> &str {
    match kind {
        "config" => "Config change",
        "enrol" => "Enrolment",
        "update" => "App update",
        "key_add" => "New key",
        "key_remove" => "Key removal",
        "exit" => "Exit request",
        "partner_remove" => "Partner removal",
        "phone_secret_allow" => "Phone PIN or password reset",
        "rule" => "Partners' rule change",
        "unreadable" => "Unreadable bundle",
        _ => "Bundle",
    }
}

/// What a tamper code means (docs/src/protocol/event-log.md).
fn tamper_words(code: &str) -> &str {
    match code {
        "proxy" => "a global proxy was set",
        "private_dns" => "Private DNS was changed",
        "restrictions" => "a restriction was lifted",
        "auto_time" => "automatic time was turned off",
        "uninstall_block" => "QuitLock could be uninstalled",
        "wireless_debugging" => "wireless debugging was turned on",
        "background_restricted" => "QuitLock was restricted in the background",
        "battery_optimized" => "QuitLock was put back under battery optimization",
        "job_cancelled" => "QuitLock's periodic check was cancelled",
        "app_unsuspended" => "a suspended app was released",
        "adb_install" => "an app was installed over USB",
        other => other,
    }
}

/// Describe every entry. A new config is compared with the one logged
/// before it, so its details say exactly what changed.
pub fn describe_all(entries: &[Entry]) -> Vec<Described> {
    let mut last_config: Option<Config> = None;
    // How many partner keys the last `keys` entry had; None before the first one.
    let mut had_partner: Option<usize> = None;
    entries
        .iter()
        .map(|entry| {
            let described = describe(entry, last_config.as_ref(), had_partner);
            if entry.kind == "keys" {
                had_partner = Some(partner_key_ids(&entry.data).len());
            }
            if entry.kind == "config"
                && let Some(config) = entry
                    .data
                    .get("config")
                    .and_then(|v| Config::from_value(v).ok())
            {
                last_config = Some(config);
            }
            described
        })
        .collect()
}

fn describe(
    entry: &Entry,
    previous_config: Option<&Config>,
    had_partner: Option<usize>,
) -> Described {
    let data = &entry.data;
    let s = |key: &str| str_of(data, key);
    let mut details = Vec::new();
    let (text, tone) = match entry.kind.as_str() {
        "arm" => (
            format!(
                "Armed (DNS filter {}, delay {})",
                s("dns_host"),
                s("delay_tier").replace('_', " ")
            ),
            Tone::Good,
        ),
        "disarm" => match s("how") {
            "exit" => ("Exit finished: protection removed".to_string(), Tone::Alert),
            "dev_disarm" => (
                "Disarmed instantly, setup kept (dev build)".to_string(),
                Tone::Alert,
            ),
            "tester_override" => (
                "Removed at once with the tester code (an old tester build)".to_string(),
                Tone::Alert,
            ),
            _ => ("Removed instantly (dev build)".to_string(), Tone::Alert),
        },
        "tester_mode" => (
            if s("step") == "on" {
                "Tester mode turned on (dev build)".to_string()
            } else {
                "Tester mode turned off (dev build)".to_string()
            },
            Tone::Notice,
        ),
        "teardown" => (
            match str_of(data, "private_dns_left") {
                "" => "All QuitLock settings undone; no longer device owner".to_string(),
                host => format!(
                    "All QuitLock settings undone; no longer device owner (Private DNS is still set to {}; change it in the phone's Settings)",
                    host.chars().filter(|c| !c.is_control()).collect::<String>()
                ),
            },
            Tone::Alert,
        ),
        "state" => match str_of(data, "step") {
            "restored" => (
                "The phone's stored settings were damaged; its backup copy was used".to_string(),
                Tone::Alert,
            ),
            _ => (
                "The phone's stored settings were damaged; it is in strict mode until a new key is paired".to_string(),
                Tone::Alert,
            ),
        },
        "upkeep_error" => (
            "A background check on the phone could not finish".to_string(),
            Tone::Alert,
        ),
        "teardown_failed" => (
            "Removal did not finish; the phone keeps trying".to_string(),
            Tone::Alert,
        ),
        "removal_abandoned" => (
            "An unfinished removal was dropped: a key was enrolled again".to_string(),
            Tone::Notice,
        ),
        "session_open" => match data.get("adb") {
            Some(Value::Bool(true)) => (
                "Session opened on the phone, with USB debugging on".to_string(),
                Tone::Notice,
            ),
            _ => ("Session opened on the phone".to_string(), Tone::Plain),
        },
        "debug_window_open" => (
            "USB debugging allowed on the phone".to_string(),
            Tone::Notice,
        ),
        "session_close" | "debug_window_close" => {
            let why = match s("reason") {
                "time_limit" => "time limit reached",
                "computer_finished" => "the computer was done",
                "connection_lost" => "connection lost",
                "tamper" => "something was changed over USB",
                "app_stopped" => "QuitLock was stopped meanwhile",
                "error" => "it could not start properly",
                _ => "turned off on the phone",
            };
            let open = int_of(data, "open_ms")
                .map(|ms| format!(", open {}", duration(ms)))
                .unwrap_or_default();
            let what = if entry.kind == "session_close" {
                "Session closed"
            } else {
                "USB debugging off"
            };
            (format!("{what}: {why}{open}"), Tone::Plain)
        }
        "bundle" => {
            let what = bundle_type(s("type"));
            let via = if s("via") == "session" {
                ""
            } else {
                " (from a file)"
            };
            match (s("code"), s("effect")) {
                ("ok", "delayed") => (
                    format!("{what} accepted{via}; waiting out the delay"),
                    Tone::Notice,
                ),
                ("ok", "waiting") => (
                    format!("{what} received{via}; waiting on the phone for approval"),
                    Tone::Notice,
                ),
                ("ok", _) if data.get("at_once") == Some(&Value::Bool(true)) => (
                    format!("{what} applied at once{via}, approved by enough partners"),
                    Tone::Notice,
                ),
                ("ok", _) => (format!("{what} accepted and applied{via}"), Tone::Plain),
                (code, _) => (format!("{what} refused{via}: {code}"), Tone::Alert),
            }
        }
        "pending_start" => (
            format!(
                "Countdown started ({}): {}",
                int_of(data, "delay_ms").map(duration).unwrap_or_default(),
                pending_kind(s("kind"))
            ),
            Tone::Notice,
        ),
        "pending_cancel" => (
            format!("Cancelled on the phone: {}", pending_kind(s("kind"))),
            Tone::Good,
        ),
        "pending_done" => (
            format!("Delay passed, now applied: {}", pending_kind(s("kind"))),
            Tone::Notice,
        ),
        "config" => {
            let new = data.get("config").and_then(|v| Config::from_value(v).ok());
            match (previous_config, new) {
                (Some(old), Some(new)) => {
                    let changes = config::diff(old, &new);
                    for change in &changes {
                        details.push(format!(
                            "{} {}",
                            if change.tightening {
                                "tightens"
                            } else {
                                "LOOSENS "
                            },
                            change.text
                        ));
                    }
                    let loosens = changes.iter().any(|c| !c.tightening);
                    (
                        "New config in force".to_string(),
                        if loosens { Tone::Notice } else { Tone::Good },
                    )
                }
                (None, Some(new)) => {
                    details.push(format!(
                        "DNS filter {}, delay {} ({}), install policy {}",
                        new.dns_host,
                        new.tier_name(),
                        new.tier_duration(),
                        new.policy_name()
                    ));
                    ("Config in force".to_string(), Tone::Plain)
                }
                (_, None) => (
                    "New config in force (not readable by this tool)".to_string(),
                    Tone::Notice,
                ),
            }
        }
        "keys" => {
            let owners = match data.get("owner_key_ids") {
                Some(Value::Array(ids)) => ids
                    .iter()
                    .filter_map(|id| match id {
                        Value::String(id) => Some(id.chars().take(16).collect::<String>()),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
                _ => Vec::new(),
            };
            details.push(format!("owner key IDs: {}", owners.join(", ")));
            let partners = partner_key_ids(data);
            if !partners.is_empty() {
                details.push(format!("partner key IDs: {}", partners.join(", ")));
            }
            let now = partners.len();
            // A key change says which role changed only by comparison with the keys before it.
            let text = match (s("reason"), had_partner, now) {
                ("enrolment", _, 1) => "Keys enrolled, with a partner: partner mode",
                ("enrolment", _, 0) => "Keys enrolled: solo mode",
                ("enrolment", _, _) => "Keys enrolled, with partners: partner mode",
                ("re_pair", _, _) => "New key paired; the old keys were replaced",
                ("key_add", Some(0), 1) => "Partner key enrolled",
                ("key_add", Some(before), now) if now > before => "Another partner key enrolled",
                ("key_add", Some(_), _) => "Owner key added",
                ("key_add", None, _) => "Key added",
                ("partner_remove", _, 0) => "Partner removed: back to solo mode",
                ("partner_remove", _, _) => "A partner removed",
                ("key_remove", Some(before), 0) if before > 0 => "Partner removed: back to solo mode",
                ("key_remove", Some(_), _) => "Owner key removed",
                _ => "Key removed",
            };
            (text.to_string(), Tone::Notice)
        }
        "rule" => {
            match data.get("rule").and_then(Rule::parse) {
                Some(rule) => {
                    details.extend(rule.describe(None, "out the delay"));
                    ("Partners' rule changed".to_string(), Tone::Notice)
                }
                None => (
                    "Partners' rule changed (not readable by this tool)".to_string(),
                    Tone::Notice,
                ),
            }
        }
        "re_pair" => match s("step") {
            "cancelled" => ("Stopped waiting for a new key".to_string(), Tone::Plain),
            _ => (
                "Ready to pair a new key (started on the phone)".to_string(),
                Tone::Notice,
            ),
        },
        "waiting" => {
            let what = bundle_type(s("type"));
            let who = |role: &str| {
                if role == "partner" {
                    "the partner"
                } else {
                    "the owner"
                }
            };
            match s("step") {
                "started" => (
                    format!("{what} waiting on the phone for approval"),
                    Tone::Notice,
                ),
                "approved" => {
                    let how = match s("via") {
                        "phone" => "with their phone PIN or password",
                        "tap" => "with a tap on the phone",
                        _ => "with their signature",
                    };
                    (
                        format!("{what} approved by {} {how}", who(s("role"))),
                        Tone::Notice,
                    )
                }
                "completed" => (format!("{what}: every approval given"), Tone::Notice),
                "cancelled" => (
                    format!("{what} cancelled on the phone before approval"),
                    Tone::Good,
                ),
                "expired" => (
                    format!("{what} expired before it was approved"),
                    Tone::Plain,
                ),
                _ if s("code") == "re_pair" => {
                    (format!("{what} dropped: a new key was paired"), Tone::Plain)
                }
                _ => (format!("{what} dropped: {}", s("code")), Tone::Plain),
            }
        }
        "phone_secret" => {
            let who = if s("role") == "partner" {
                "the partner"
            } else {
                "the owner"
            };
            let kind = match s("kind") {
                "pin" => " (PIN)",
                "password" => " (password)",
                "screen_lock" => " (the phone's screen lock)",
                _ => "",
            };
            let text = match s("step") {
                "set" => format!("Phone PIN or password set for {who}{kind}"),
                "changed" => format!("Phone PIN or password changed for {who}{kind}"),
                "removed" => format!("Phone PIN or password removed for {who}"),
                "allowed" => {
                    format!("A new phone PIN or password may be set for {who} for 10 minutes")
                }
                _ => format!("Phone PIN or password cleared for {who}"),
            };
            (text, Tone::Notice)
        }
        "phone_secret_wrong" => {
            let who = if s("role") == "partner" {
                "the partner"
            } else {
                "the owner"
            };
            let wait = int_of(data, "wait_ms")
                .filter(|ms| *ms > 0)
                .map(|ms| format!("; next try in {}", duration(ms)))
                .unwrap_or_default();
            (
                format!(
                    "Wrong phone PIN or password for {who} ({} in a row{wait})",
                    int_of(data, "failures").unwrap_or(0)
                ),
                Tone::Alert,
            )
        }
        "partner_ready" => match s("step") {
            "ready" => (
                "Ready for a partner key for 10 minutes (started on the phone)".to_string(),
                Tone::Notice,
            ),
            "expired" => (
                "Stopped waiting for a partner key: time up".to_string(),
                Tone::Plain,
            ),
            _ => ("Stopped waiting for a partner key".to_string(), Tone::Plain),
        },
        "tamper" => {
            if let Some(Value::Array(what)) = data.get("what") {
                for code in what {
                    if let Value::String(code) = code {
                        details.push(tamper_words(code).to_string());
                    }
                }
            }
            let pkg = s("package");
            if !pkg.is_empty() {
                details.push(format!("app: {pkg}"));
            }
            (
                "USB debugging ended: a change against policy was made over USB".to_string(),
                Tone::Alert,
            )
        }
        "self_check" => match data.get("problems") {
            Some(Value::Array(problems)) if !problems.is_empty() => {
                for problem in problems {
                    if let Value::String(text) = problem {
                        details.push(text.clone());
                    }
                }
                (
                    format!("Self-check found {} problem(s)", problems.len()),
                    Tone::Alert,
                )
            }
            _ => ("Self-check: all clear again".to_string(), Tone::Good),
        },
        "app" => match s("step") {
            "released" => (format!("Released {}", s("package")), Tone::Notice),
            "resuspended" => (
                format!("Suspended {} again (it had been unsuspended)", s("package")),
                Tone::Alert,
            ),
            _ => (
                format!(
                    "Suspended {} ({})",
                    s("package"),
                    match s("reason") {
                        "blocklist" => "blocklist",
                        "browser" => "a browser QuitLock cannot manage",
                        "untrusted_source" => "not from a trusted store",
                        "needs_approval" => "needs approval",
                        other => other,
                    }
                ),
                Tone::Good,
            ),
        },
        "update" => match s("step") {
            "installed" => (format!("Updated to version {}", s("version")), Tone::Notice),
            "failed" => {
                details.push(s("error").to_string());
                ("An app update did not install".to_string(), Tone::Alert)
            }
            _ => (
                format!("Installing app version {}", s("version")),
                Tone::Notice,
            ),
        },
        other => (
            format!("{other} (an event this tool does not know)"),
            Tone::Plain,
        ),
    };
    Described {
        entry: entry.clone(),
        text,
        details,
        tone,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build lines the way the phone does: canonical JSON, chained by SHA-256.
    fn chain(kinds: &[(&str, Value)], start: u64) -> Vec<String> {
        let mut prev = [0u8; 32];
        let mut lines = Vec::new();
        for (n, (kind, data)) in kinds.iter().enumerate() {
            let line = Value::object([
                ("i", Value::Int(start + n as u64)),
                ("t", Value::Int(1_800_000_000_000 + n as u64)),
                ("kind", Value::string(*kind)),
                ("prev", Value::string(hex::encode(prev))),
                ("data", data.clone()),
            ])
            .encode()
            .unwrap();
            prev = sha256(&line);
            lines.push(String::from_utf8(line).unwrap());
        }
        lines
    }

    fn empty() -> Value {
        Value::object::<String>([])
    }

    #[test]
    fn an_intact_chain_verifies() {
        let lines = chain(
            &[
                ("arm", empty()),
                ("session_open", empty()),
                ("teardown", empty()),
            ],
            0,
        );
        assert_eq!(verify(&lines), Chain::Intact { from_start: true });
        assert_eq!(verify(&[]), Chain::Empty);
    }

    #[test]
    fn edits_removals_and_reordering_break_it() {
        let lines = chain(
            &[
                ("arm", empty()),
                ("bundle", Value::object([("code", Value::string("ok"))])),
                ("session_open", empty()),
                ("teardown", empty()),
            ],
            0,
        );
        let mut edited = lines.clone();
        edited[1] = edited[1].replace("\"ok\"", "\"no\"");
        assert!(matches!(verify(&edited), Chain::Broken { position: 2, .. }));

        let mut removed = lines.clone();
        removed.remove(1);
        assert!(matches!(
            verify(&removed),
            Chain::Broken { position: 1, .. }
        ));

        let swapped = vec![lines[0].clone(), lines[2].clone(), lines[1].clone()];
        assert!(matches!(
            verify(&swapped),
            Chain::Broken { position: 1, .. }
        ));

        // A tail whose start was trimmed by the phone is still a chain.
        assert_eq!(verify(&lines[2..]), Chain::Intact { from_start: false });
        assert!(matches!(
            verify(&["{".to_string()]),
            Chain::Broken { position: 0, .. }
        ));
    }

    #[test]
    fn a_first_entry_that_does_not_start_the_chain_is_caught() {
        let mut lines = chain(&[("arm", empty())], 0);
        lines[0] = lines[0].replace(&"0".repeat(64), &"1".repeat(64));
        assert!(matches!(verify(&lines), Chain::Broken { position: 0, .. }));
    }

    #[test]
    fn a_new_config_is_described_by_what_changed() {
        let mut looser = Config::default_config();
        looser.dns_host = "dns.example.org".into();
        let mut tighter = looser.clone();
        tighter.app_blocklist.insert("com.example.one".into());
        let lines = chain(
            &[
                (
                    "config",
                    Value::object([("config", Config::default_config().to_value())]),
                ),
                ("config", Value::object([("config", looser.to_value())])),
                ("config", Value::object([("config", tighter.to_value())])),
            ],
            0,
        );
        let entries: Vec<Entry> = lines.iter().map(|l| parse(l).unwrap()).collect();
        let described = describe_all(&entries);
        assert_eq!(described[0].tone, Tone::Plain);
        assert_eq!(described[1].tone, Tone::Notice);
        assert!(
            described[1]
                .details
                .iter()
                .any(|d| d.starts_with("LOOSENS") && d.contains("dns.example.org"))
        );
        assert_eq!(described[2].tone, Tone::Good);
        assert_eq!(described[2].details.len(), 1);
        assert!(described[2].details[0].starts_with("tightens"));
    }

    #[test]
    fn key_changes_say_which_role_changed() {
        let keys = |reason: &str, owners: &[&str], partner: Option<&str>| {
            let mut fields = vec![
                ("reason", Value::string(reason)),
                ("owner_key_ids", Value::strings(owners.iter().copied())),
            ];
            if let Some(p) = partner {
                fields.push(("partner_key_id", Value::string(p)));
            }
            ("keys", Value::object(fields))
        };
        let lines = chain(
            &[
                keys("key_add", &["aa"], Some("pp")),
                keys("enrolment", &["aa"], None),
                keys("key_add", &["aa"], Some("pp")),
                keys("key_add", &["aa", "bb"], Some("pp")),
                keys("key_remove", &["aa"], Some("pp")),
                keys("key_remove", &["aa"], None),
                keys("key_add", &["aa"], Some("pp")),
                keys("partner_remove", &["aa"], None),
            ],
            0,
        );
        let entries: Vec<Entry> = lines.iter().map(|l| parse(l).unwrap()).collect();
        let texts: Vec<String> = describe_all(&entries).into_iter().map(|d| d.text).collect();
        assert_eq!(
            texts,
            [
                "Key added",
                "Keys enrolled: solo mode",
                "Partner key enrolled",
                "Owner key added",
                "Owner key removed",
                "Partner removed: back to solo mode",
                "Partner key enrolled",
                "Partner removed: back to solo mode",
            ]
        );
    }

    #[test]
    fn approvals_and_phone_secrets_are_described() {
        let obj = |fields: Vec<(&str, Value)>| Value::object(fields);
        let lines = chain(
            &[
                (
                    "waiting",
                    obj(vec![
                        ("step", Value::string("started")),
                        ("type", Value::string("config")),
                    ]),
                ),
                (
                    "waiting",
                    obj(vec![
                        ("step", Value::string("approved")),
                        ("type", Value::string("config")),
                        ("role", Value::string("partner")),
                        ("via", Value::string("phone")),
                    ]),
                ),
                (
                    "phone_secret",
                    obj(vec![
                        ("step", Value::string("set")),
                        ("role", Value::string("owner")),
                        ("kind", Value::string("pin")),
                    ]),
                ),
                (
                    "phone_secret_wrong",
                    obj(vec![
                        ("role", Value::string("partner")),
                        ("failures", Value::Int(6)),
                        ("wait_ms", Value::Int(30_000)),
                    ]),
                ),
                ("partner_ready", obj(vec![("step", Value::string("ready"))])),
            ],
            0,
        );
        let entries: Vec<Entry> = lines.iter().map(|l| parse(l).unwrap()).collect();
        let described = describe_all(&entries);
        let texts: Vec<&str> = described.iter().map(|d| d.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "Config change waiting on the phone for approval",
                "Config change approved by the partner with their phone PIN or password",
                "Phone PIN or password set for the owner (PIN)",
                "Wrong phone PIN or password for the partner (6 in a row; next try in 30 s)",
                "Ready for a partner key for 10 minutes (started on the phone)",
            ]
        );
        assert_eq!(described[3].tone, Tone::Alert);
    }

    #[test]
    fn sessions_with_usb_debugging_stand_out() {
        let lines = chain(
            &[
                ("session_open", Value::object([("adb", Value::Bool(true))])),
                ("session_open", Value::object([("adb", Value::Bool(false))])),
                ("session_open", empty()),
            ],
            0,
        );
        let entries: Vec<Entry> = lines.iter().map(|l| parse(l).unwrap()).collect();
        let described = describe_all(&entries);
        let seen: Vec<(&str, Tone)> = described
            .iter()
            .map(|d| (d.text.as_str(), d.tone))
            .collect();
        assert_eq!(
            seen,
            [
                (
                    "Session opened on the phone, with USB debugging on",
                    Tone::Notice
                ),
                ("Session opened on the phone", Tone::Plain),
                ("Session opened on the phone", Tone::Plain),
            ]
        );
    }

    #[test]
    fn tampering_while_debugging_is_described() {
        let obj = |fields: Vec<(&str, Value)>| Value::object(fields);
        let lines = chain(
            &[
                (
                    "tamper",
                    obj(vec![
                        ("what", Value::strings(["adb_install", "something_new"])),
                        ("package", Value::string("org.example.browser")),
                    ]),
                ),
                (
                    "session_close",
                    obj(vec![
                        ("reason", Value::string("tamper")),
                        ("open_ms", Value::Int(2_000)),
                    ]),
                ),
                (
                    "debug_window_close",
                    obj(vec![("reason", Value::string("app_stopped"))]),
                ),
            ],
            0,
        );
        let entries: Vec<Entry> = lines.iter().map(|l| parse(l).unwrap()).collect();
        let described = describe_all(&entries);
        assert_eq!(
            described[0].text,
            "USB debugging ended: a change against policy was made over USB"
        );
        assert_eq!(described[0].tone, Tone::Alert);
        assert_eq!(
            described[0].details,
            [
                "an app was installed over USB",
                "something_new",
                "app: org.example.browser"
            ]
        );
        assert_eq!(
            described[1].text,
            "Session closed: something was changed over USB, open 2 s"
        );
        assert_eq!(
            described[2].text,
            "USB debugging off: QuitLock was stopped meanwhile"
        );
    }

    #[test]
    fn refusals_and_problems_stand_out() {
        let lines = chain(
            &[
                (
                    "bundle",
                    Value::object([
                        ("type", Value::string("config")),
                        ("code", Value::string("bad_signature")),
                        ("via", Value::string("file")),
                    ]),
                ),
                (
                    "self_check",
                    Value::object([(
                        "problems",
                        Value::strings(["A global HTTP proxy was set (re-applied)"]),
                    )]),
                ),
                ("mystery", empty()),
            ],
            7,
        );
        let entries: Vec<Entry> = lines.iter().map(|l| parse(l).unwrap()).collect();
        let d = describe_all(&entries);
        assert_eq!(
            d[0].text,
            "Config change refused (from a file): bad_signature"
        );
        assert_eq!(d[0].tone, Tone::Alert);
        assert_eq!(d[1].tone, Tone::Alert);
        assert_eq!(d[1].details.len(), 1);
        assert_eq!(d[2].tone, Tone::Plain);
        assert_eq!(entries[0].index, 7);
    }

    #[test]
    fn durations_read_naturally() {
        assert_eq!(duration(3 * 3_600_000), "3 h");
        assert_eq!(duration(36 * 3_600_000), "1 d 12 h");
        assert_eq!(duration(5 * 60_000), "5 min");
        assert_eq!(duration(90 * 60_000), "1 h 30 min");
        assert_eq!(duration(1), "1 s");
    }
}
