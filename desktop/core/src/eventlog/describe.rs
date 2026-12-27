//! The event log in plain words: one sentence per entry, with details,
//! for the history in both programs (docs/src/protocol/event-log.md).

use crate::cjson::Value;
use crate::config::{self, Config};
use crate::rule::Rule;

use super::{Described, Entry, Tone};

/// A sentence and how it should look.
type Words = (String, Tone);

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
        "phone_secret" => "Phone PIN or password from a key",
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

/// One entry in words. Each group of events has a function of its own,
/// which answers None for kinds outside its group.
fn describe(
    entry: &Entry,
    previous_config: Option<&Config>,
    had_partner: Option<usize>,
) -> Described {
    let mut details = Vec::new();
    let (text, tone) = lifecycle(entry)
        .or_else(|| connection(entry))
        .or_else(|| change(entry))
        .or_else(|| group(entry))
        .or_else(|| people(entry, previous_config, had_partner, &mut details))
        .or_else(|| guard(entry, &mut details))
        .unwrap_or_else(|| {
            (
                format!("{} (an event this tool does not know)", entry.kind),
                Tone::Plain,
            )
        });
    Described {
        entry: entry.clone(),
        text,
        details,
        tone,
    }
}

/// Arming, removal, tester mode and the phone's own state.
fn lifecycle(entry: &Entry) -> Option<Words> {
    let data = &entry.data;
    let s = |key: &str| str_of(data, key);
    Some(match entry.kind.as_str() {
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
        _ => return None,
    })
}

/// Sessions and the debugging window.
fn connection(entry: &Entry) -> Option<Words> {
    let data = &entry.data;
    let s = |key: &str| str_of(data, key);
    Some(match entry.kind.as_str() {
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
        _ => return None,
    })
}

/// Bundles, countdowns, approvals and re-pairing.
fn change(entry: &Entry) -> Option<Words> {
    let data = &entry.data;
    let s = |key: &str| str_of(data, key);
    Some(match entry.kind.as_str() {
        "bundle" => {
            let what = bundle_type(s("type"));
            let via = match s("via") {
                "session" => "",
                "group" => " (from the group)",
                _ => " (from a file)",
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
                        // Android's own dialog, in place of the phone PIN or password.
                        "phone" if s("with") == "screen_lock" => "with the phone's screen lock",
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
        _ => return None,
    })
}

/// A group's own server: joining, leaving, and what the holder made of what it
/// sent (docs/src/protocol/group-server.md).
fn group(entry: &Entry) -> Option<Words> {
    let data = &entry.data;
    if entry.kind != "group" {
        return None;
    }
    let what = match str_of(data, "item") {
        "add_leader" => "a leader as a partner",
        "suggestion" => "a suggested change",
        "log_request" => "a request for the app log",
        _ => "something",
    };
    Some(match str_of(data, "step") {
        "asked" => ("Asked to join a group".to_string(), Tone::Plain),
        "joined" => ("Joined a group".to_string(), Tone::Notice),
        "left" => ("Left the group".to_string(), Tone::Notice),
        "ended" => (
            "The group declined or removed this phone".to_string(),
            Tone::Notice,
        ),
        "lost" => (
            "The phone's link with its group was damaged and is gone".to_string(),
            Tone::Notice,
        ),
        "accepted" => (format!("Accepted from the group: {what}"), Tone::Notice),
        "declined" => (format!("Declined from the group: {what}"), Tone::Plain),
        step => (format!("Group: {step}"), Tone::Plain),
    })
}

/// The config, keys, partners and phone PINs or passwords.
fn people(
    entry: &Entry,
    previous_config: Option<&Config>,
    had_partner: Option<usize>,
    details: &mut Vec<String>,
) -> Option<Words> {
    let data = &entry.data;
    let s = |key: &str| str_of(data, key);
    Some(match entry.kind.as_str() {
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
                ("key_remove", Some(before), 0) if before > 0 => {
                    "Partner removed: back to solo mode"
                }
                ("key_remove", Some(_), _) => "Owner key removed",
                _ => "Key removed",
            };
            (text.to_string(), Tone::Notice)
        }
        "rule" => match data.get("rule").and_then(Rule::parse) {
            Some(rule) => {
                details.extend(rule.describe(None, "out the delay"));
                ("Partners' rule changed".to_string(), Tone::Notice)
            }
            None => (
                "Partners' rule changed (not readable by this tool)".to_string(),
                Tone::Notice,
            ),
        },
        "phone_secret" => {
            let who = if s("role") == "partner" {
                "the partner"
            } else {
                "the owner"
            };
            let kind = match s("kind") {
                "pin" => " (PIN)",
                "password" => " (password)",
                _ => "",
            };
            let text = match s("step") {
                "set" => format!("Phone PIN or password set for {who} from their key{kind}"),
                "changed" => {
                    format!("Phone PIN or password changed for {who} from their key{kind}")
                }
                "removed" => format!("Phone PIN or password removed for {who}"),
                _ => format!("Phone PIN or password cleared for {who}"),
            };
            (text, Tone::Notice)
        }
        "screen_lock" => match (s("step"), s("why")) {
            ("on", _) => (
                "The phone's screen lock can now approve for the owner".to_string(),
                Tone::Notice,
            ),
            (_, "lock_removed") => (
                "The phone's screen lock was removed, so it no longer approves for the owner"
                    .to_string(),
                Tone::Notice,
            ),
            _ => (
                "The phone's screen lock no longer approves for the owner".to_string(),
                Tone::Notice,
            ),
        },
        "wifi" => (
            format!(
                "Connecting over Wi-Fi turned {} on the phone",
                if s("step") == "on" { "on" } else { "off" }
            ),
            Tone::Notice,
        ),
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
        _ => return None,
    })
}

/// Tampering, the self-check, the DNS fallback, app rules and updates.
fn guard(entry: &Entry, details: &mut Vec<String>) -> Option<Words> {
    let data = &entry.data;
    let s = |key: &str| str_of(data, key);
    Some(match entry.kind.as_str() {
        "dns_migration" => {
            let clean =
                |key: &str| -> String { s(key).chars().filter(|c| !c.is_control()).collect() };
            (
                format!(
                    "Moved to the new default DNS filter, {}, with {} as the fallback: CleanBrowsing's Family filter, the default before, blocked more than adult sites. A one-time change with this update",
                    clean("to"),
                    clean("fallback")
                ),
                Tone::Notice,
            )
        }
        "dns_fallback" => {
            let host: String = s("host").chars().filter(|c| !c.is_control()).collect();
            match (s("step"), s("why")) {
                ("on", _) => (
                    format!(
                        "Switched to the fallback DNS filter, {host}: the DNS filter did not answer"
                    ),
                    Tone::Notice,
                ),
                (_, "fallback_no_help") => (
                    format!(
                        "Back on the DNS filter, {host}: the fallback did not answer either, so the network itself may be down"
                    ),
                    Tone::Plain,
                ),
                _ => (
                    format!("Back on the DNS filter, {host}: it answers again"),
                    Tone::Plain,
                ),
            }
        }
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
                    crate::status::suspension_text(s("reason"))
                ),
                Tone::Good,
            ),
        },
        "update" => match s("step") {
            "installed" => (format!("Updated to version {}", s("version")), Tone::Notice),
            // Not through QuitLock's own update, so not signed by its owner: for
            // example `adb install -r` while USB debugging was allowed.
            "outside" => (
                format!(
                    "Replaced by version {} outside QuitLock's own update",
                    s("version")
                ),
                Tone::Alert,
            ),
            "failed" => {
                details.push(s("error").to_string());
                ("An app update did not install".to_string(), Tone::Alert)
            }
            _ => (
                format!("Installing app version {}", s("version")),
                Tone::Notice,
            ),
        },
        _ => return None,
    })
}
