//! Made-up phones, for the tests and for `quitlock-gui --demo <state>` in
//! debug builds, so the connected pages can be seen with no phone plugged
//! in. Never in a release build, so nothing here can stand in for a real
//! phone there. How to use it:
//! docs/src/dev/testing.md, "The desktop app without a phone".

use std::time::Instant;

use quitlock_core::cjson::Value;
use quitlock_core::config::Config;
use quitlock_core::eventlog::Chain;
use quitlock_core::rule::Rule;
use quitlock_core::session::Hello;
use quitlock_core::status::{Pending, PhoneStatus, SuspendedApp, Waiting};
use quitlock_core::watch::Snapshot;

/// The states `--demo` can show.
pub const STATES: [&str; 4] = ["unarmed", "armed", "counting", "partners"];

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

/// One of [`STATES`], or None for a name it does not know.
pub fn phone(state: &str) -> Option<Box<Snapshot>> {
    const HOUR_MS: u64 = 3_600_000;
    let armed = |s: &mut PhoneStatus| {
        s.state = "armed".into();
        s.owner_keys = vec![[1; 32]];
        s.delay_tier = Some("very_long".into());
        s.owner_lock = Some("pin".into());
        s.suspended = vec![SuspendedApp {
            package: "org.mozilla.firefox".into(),
            reason: "browser".into(),
        }];
    };
    let snap = match state {
        "unarmed" => phone_state(|_, s| s.owner_keys = vec![[1; 32]]),
        "armed" => phone_state(|_, s| armed(s)),
        "counting" => phone_state(|_, s| {
            armed(s);
            s.pending = Some(Pending {
                kind: "exit".into(),
                remaining_ms: Some(17 * HOUR_MS + 42 * 60_000),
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
    tracing::info!(state, "showing a made-up phone");
    Some(snap)
}
