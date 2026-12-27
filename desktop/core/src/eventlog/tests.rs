//! Tests for the event log: parsing, the hash chain and the words.

use super::*;
use crate::config::Config;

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
            "Phone PIN or password set for the owner from their key (PIN)",
            "Wrong phone PIN or password for the partner (6 in a row; next try in 30 s)",
            "Ready for a partner key for 10 minutes (started on the phone)",
        ]
    );
    assert_eq!(described[3].tone, Tone::Alert);
}

#[test]
fn approvals_with_the_screen_lock_are_described() {
    let obj = |fields: &[(&str, &str)]| {
        Value::object(
            fields
                .iter()
                .map(|(key, value)| (*key, Value::string(*value))),
        )
    };
    let approved = [
        ("step", "approved"),
        ("type", "exit"),
        ("role", "owner"),
        ("via", "phone"),
        ("with", "screen_lock"),
    ];
    let lines = chain(
        &[
            ("screen_lock", obj(&[("step", "on")])),
            ("waiting", obj(&approved)),
            (
                "screen_lock",
                obj(&[("step", "off"), ("why", "turned_off")]),
            ),
            (
                "screen_lock",
                obj(&[("step", "off"), ("why", "lock_removed")]),
            ),
        ],
        0,
    );
    let entries: Vec<Entry> = lines.iter().map(|l| parse(l).unwrap()).collect();
    let described = describe_all(&entries);
    let texts: Vec<&str> = described.iter().map(|d| d.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "The phone's screen lock can now approve for the owner",
            "Exit request approved by the owner with the phone's screen lock",
            "The phone's screen lock no longer approves for the owner",
            "The phone's screen lock was removed, so it no longer approves for the owner",
        ]
    );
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
fn what_a_group_does_is_described() {
    let step = |step: &str| Value::object([("step", Value::string(step))]);
    let lines = chain(
        &[
            ("group", step("asked")),
            ("group", step("joined")),
            (
                "bundle",
                Value::object([
                    ("type", Value::string("config")),
                    ("code", Value::string("ok")),
                    ("effect", Value::string("delayed")),
                    ("via", Value::string("group")),
                ]),
            ),
            (
                "group",
                Value::object([
                    ("step", Value::string("accepted")),
                    ("item", Value::string("suggestion")),
                ]),
            ),
            ("group", step("left")),
        ],
        0,
    );
    let entries: Vec<Entry> = lines.iter().map(|l| parse(l).unwrap()).collect();
    let texts: Vec<String> = describe_all(&entries).into_iter().map(|d| d.text).collect();
    assert_eq!(
        texts,
        [
            "Asked to join a group",
            "Joined a group",
            "Config change accepted (from the group); waiting out the delay",
            "Accepted from the group: a suggested change",
            "Left the group",
        ]
    );
}

#[test]
fn an_app_replaced_outside_its_own_update_stands_out() {
    let update = |step: &str| {
        (
            "update",
            Value::object([
                ("step", Value::string(step)),
                ("version", Value::string("1.0.1")),
            ]),
        )
    };
    let lines = chain(&[update("installed"), update("outside")], 0);
    let entries: Vec<Entry> = lines.iter().map(|l| parse(l).unwrap()).collect();
    let d = describe_all(&entries);
    assert_eq!(d[0].text, "Updated to version 1.0.1");
    assert_eq!(d[0].tone, Tone::Notice);
    assert_eq!(
        d[1].text,
        "Replaced by version 1.0.1 outside QuitLock's own update"
    );
    assert_eq!(d[1].tone, Tone::Alert);
}

#[test]
fn moves_to_and_from_the_dns_fallback_are_described() {
    let entry = |step: &str, host: &str, why: &str| {
        (
            "dns_fallback",
            Value::object([
                ("step", Value::string(step)),
                ("host", Value::string(host)),
                ("why", Value::string(why)),
            ]),
        )
    };
    let lines = chain(
        &[
            entry("on", "adult-filter-dns.cleanbrowsing.org", "no_answer"),
            entry("off", "family.cloudflare-dns.com", "answers"),
            entry("off", "family.cloudflare-dns.com", "fallback_no_help"),
            (
                "dns_migration",
                Value::object([
                    ("from", Value::string("family-filter-dns.cleanbrowsing.org")),
                    ("to", Value::string("family.cloudflare-dns.com")),
                    (
                        "fallback",
                        Value::string("adult-filter-dns.cleanbrowsing.org"),
                    ),
                    ("countdown", Value::Bool(false)),
                ]),
            ),
        ],
        0,
    );
    let entries: Vec<Entry> = lines.iter().map(|l| parse(l).unwrap()).collect();
    let d = describe_all(&entries);
    assert_eq!(
        d[0].text,
        "Switched to the fallback DNS filter, adult-filter-dns.cleanbrowsing.org: the DNS filter did not answer"
    );
    assert_eq!(d[0].tone, Tone::Notice);
    assert_eq!(
        d[1].text,
        "Back on the DNS filter, family.cloudflare-dns.com: it answers again"
    );
    assert!(d[2].text.contains("the fallback did not answer either"));
    assert!(d[3].text.starts_with(
        "Moved to the new default DNS filter, family.cloudflare-dns.com, with adult-filter-dns.cleanbrowsing.org as the fallback"
    ));
    assert_eq!(d[3].tone, Tone::Notice);
}

#[test]
fn durations_read_naturally() {
    assert_eq!(duration(3 * 3_600_000), "3 h");
    assert_eq!(duration(36 * 3_600_000), "1 d 12 h");
    assert_eq!(duration(5 * 60_000), "5 min");
    assert_eq!(duration(90 * 60_000), "1 h 30 min");
    assert_eq!(duration(1), "1 s");
}

#[test]
fn the_phones_wifi_switch_is_described() {
    let turned = |to: &str| Value::object([("step", Value::string(to))]);
    let lines = chain(&[("wifi", turned("on")), ("wifi", turned("off"))], 0);
    let entries: Vec<Entry> = lines.iter().map(|l| parse(l).unwrap()).collect();
    let texts: Vec<String> = describe_all(&entries).into_iter().map(|d| d.text).collect();
    assert_eq!(
        texts,
        [
            "Connecting over Wi-Fi turned on on the phone",
            "Connecting over Wi-Fi turned off on the phone"
        ]
    );
}
