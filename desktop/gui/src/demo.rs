//! Made-up phones, for the tests and for `quitlock-gui --demo <state>` in
//! debug builds, so the connected pages can be seen with no phone plugged
//! in. Never in a release build, so nothing here can stand in for a real
//! phone there. How to use it:
//! docs/src/dev/testing.md, "The desktop app without a phone".

use std::time::Instant;

use quitlock_core::apps::InstalledApp;
use quitlock_core::cjson::Value;
use quitlock_core::config::Config;
use quitlock_core::eventlog::{self, Chain, Entry};
use quitlock_core::files;
use quitlock_core::rule::Rule;
use quitlock_core::session::Hello;
use quitlock_core::status::{Pending, PhoneStatus, SuspendedApp, Waiting};
use quitlock_core::watch::Snapshot;

/// The states `--demo` can show.
pub const STATES: [&str; 5] = ["unarmed", "armed", "counting", "partners", "wifi"];

/// A phone as the watch would report it, changed by `edit`.
pub fn phone_state(edit: impl FnOnce(&mut Hello, &mut PhoneStatus)) -> Box<Snapshot> {
    let mut hello = Hello {
        app_version: "0.0.1".into(),
        build: "release".into(),
        device_id: "00112233445566778899aabbccddeeff".into(),
        state: "unarmed".into(),
        mode: "solo".into(),
        last_seq: 1,
        pairing: false,
        partner_ready: false,
        apps: true,
        wifi_key: Some([4; 32]),
    };
    let mut status = PhoneStatus {
        state: "unarmed".into(),
        mode: "solo".into(),
        dns_host: Some(Config::default_config().dns_host),
        delay_tier: Some("medium".into()),
        self_check: Some(Vec::new()),
        ..PhoneStatus::default()
    };
    edit(&mut hello, &mut status);
    hello.state = status.state.clone();
    hello.mode = status.mode.clone();
    Box::new(Snapshot {
        hello,
        status,
        raw_status: Value::object::<String>([]),
        config: Some(Config::default_config()),
        lines: Vec::new(),
        history: Vec::new(),
        chain: Chain::Empty,
        at: Instant::now(),
    })
}

const HOUR_MS: u64 = 3_600_000;
const DAY_MS: u64 = 24 * HOUR_MS;

/// Give the phone a past: set up and armed a while ago, and a change that
/// started `started_ago` milliseconds ago, if one did.
fn give_history(snap: &mut Snapshot, started_ago: Option<u64>) {
    let now = files::now_ms().unwrap_or(0);
    let number = |n: u64| Value::Int(n);
    let mut entries = vec![
        (
            now - 9 * DAY_MS,
            "arm",
            vec![
                ("dns_host", Value::string(Config::default_config().dns_host)),
                ("delay_tier", Value::string("long")),
            ],
        ),
        (now - 6 * DAY_MS, "session_open", vec![]),
        (now - 6 * DAY_MS + 60_000, "session_close", vec![]),
    ];
    if let Some(ago) = started_ago {
        let kind = snap.status.pending.as_ref().map_or("", |p| &p.kind);
        let data = vec![("kind", Value::string(kind)), ("delay_ms", number(DAY_MS))];
        entries.push((now - ago, "pending_start", data));
    }
    let entries: Vec<Entry> = entries
        .into_iter()
        .zip(0..)
        .map(|((time_ms, kind, data), index)| Entry {
            index,
            time_ms,
            kind: kind.into(),
            data: Value::object(data),
        })
        .collect();
    snap.lines = entries.iter().map(|e| e.kind.clone()).collect();
    snap.history = eventlog::describe_all(&entries);
    snap.chain = Chain::Intact { from_start: true };
}

/// One of [`STATES`], or None for a name it does not know.
pub fn phone(state: &str) -> Option<Box<Snapshot>> {
    let armed = |s: &mut PhoneStatus| {
        s.state = "armed".into();
        s.owner_keys = vec![[1; 32]];
        s.delay_tier = Some("long".into());
        s.owner_lock = Some("pin".into());
        s.suspended = [
            ("org.mozilla.firefox", "Firefox", "browser"),
            ("com.reddit.frontpage", "Reddit", "blocklist"),
            ("org.example.notes", "Notes", "untrusted_source"),
        ]
        .map(|(package, label, reason)| SuspendedApp {
            package: package.into(),
            reason: reason.into(),
            label: Some(label.into()),
        })
        .into();
    };
    let mut snap = match state {
        "unarmed" => phone_state(|_, s| s.owner_keys = vec![[1; 32]]),
        "armed" => phone_state(|_, s| armed(s)),
        // On, and no computer set up for it.
        "wifi" => {
            let mut snap = phone_state(|_, s| armed(s));
            snap.config = Some(Config {
                wifi: true,
                ..Config::default_config()
            });
            snap
        }
        "counting" => phone_state(|_, s| {
            armed(s);
            s.pending = Some(Pending {
                kind: "exit".into(),
                remaining_ms: Some(14 * HOUR_MS + 40 * 60_000),
                deadline: None,
            });
        }),
        "partners" => phone_state(|_, s| {
            armed(s);
            s.mode = "partner".into();
            s.partner_keys = vec![[7; 32], [8; 32], [9; 32]];
            s.rule = Some(Rule {
                delayed: 2,
                at_once: 3,
                tighten: 0,
            });
            s.waiting = Some(Waiting {
                kind: "config".into(),
                approved: vec!["owner".into(), "partner".into()],
                needs: vec!["partner".into()],
                expires: None,
                approved_partners: vec![[7; 32]],
                partners_needed: 1,
            });
        }),
        _ => return None,
    };
    if snap.status.armed() {
        let left = snap.status.pending.as_ref().and_then(|p| p.remaining_ms);
        give_history(&mut snap, left.map(|left| DAY_MS - left));
    }
    tracing::info!(state, "showing a made-up phone");
    Some(snap)
}

/// Made-up apps on a made-up phone, for Choose apps.
pub fn apps() -> Vec<InstalledApp> {
    let app = |package: &str, title: &str, source: &str| InstalledApp {
        title: Some(title.into()),
        source: source.into(),
        needs_allowlist: false,
        needs_browser_allowlist: false,
        ..InstalledApp::by_id(package)
    };
    let play = |package: &str, title: &str| app(package, title, "Play Store");
    let mut apps = vec![
        play("xyz.blueskyweb.app", "Bluesky"),
        play("com.discord", "Discord"),
        InstalledApp {
            why: Some("browser".into()),
            needs_browser_allowlist: true,
            ..play("org.mozilla.firefox", "Firefox")
        },
        play("com.instagram.android", "Instagram"),
        app("org.schabi.newpipe", "NewPipe", "F-Droid"),
        InstalledApp {
            why: Some("untrusted_source".into()),
            needs_allowlist: true,
            ..app("org.example.notes", "Notes", "A file")
        },
        play("com.example.notes", "Notes"),
        InstalledApp {
            why: Some("blocklist".into()),
            ..play("com.reddit.frontpage", "Reddit")
        },
        InstalledApp {
            blockable: false,
            ..app("com.android.settings", "Settings", "Came with the phone")
        },
        play("org.thoughtcrime.securesms", "Signal"),
        play("com.spotify.music", "Spotify"),
    ];
    apps.extend((1..=30).map(|n| {
        play(
            &format!("com.example.app{n:02}"),
            &format!("Test app {n:02}"),
        )
    }));
    apps
}
