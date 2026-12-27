//! `quitlock status`: the phone's state, people, countdown, waiting change
//! and self-check, in words.

use quitlock_core::eventlog;
use quitlock_core::inspect;
use quitlock_core::keys;
use quitlock_core::keystore::KeyStore;
use quitlock_core::link::Link;
use quitlock_core::phone::roles;

use crate::ui::{self, Paint, paint};
use crate::{AnyError, short_id};

pub(crate) fn status(link: &mut Link, store: &KeyStore) -> Result<(), AnyError> {
    use quitlock_core::status::{PhoneStatus, lock_text, waiting_kind_text};
    let status = PhoneStatus::parse(&link.session.request("status")?);
    let hello = link.session.hello.clone();
    let not_reported = "(not reported)";
    println!();
    println!("  {}", ui::state(&status.state));
    println!();
    ui::field(
        "Mode",
        match status.mode.as_str() {
            "partner" => format!(
                "partner {}",
                paint(Paint::Dim, "(loosening needs a partner too)")
            ),
            "none" => "no keys yet".to_string(),
            "" => not_reported.to_string(),
            other => other.to_string(),
        },
    );
    if status.mode != "none" {
        if !status.owner_keys.is_empty() {
            let local = keys::local_keys(store)?;
            let whose = |k: &[u8; 32]| match local.iter().find(|l| &l.public_key == k) {
                Some(l) => format!("{} {}", short_id(k), paint(Paint::Green, &l.label)),
                None => short_id(k),
            };
            for (i, key) in status.owner_keys.iter().enumerate() {
                ui::field(if i == 0 { "Owner keys" } else { "" }, whose(key));
            }
            for (i, key) in status.partner_keys.iter().enumerate() {
                ui::field(if i == 0 { "Partner keys" } else { "" }, whose(key));
            }
            if let Some(rule) = status.rule_in_force() {
                let delay = status
                    .delay_tier
                    .as_deref()
                    .and_then(quitlock_core::config::tier_duration_of)
                    .unwrap_or("out the delay");
                for (i, line) in rule
                    .describe(Some((status.partner_keys.len() as u64).max(1)), delay)
                    .into_iter()
                    .enumerate()
                {
                    ui::field(if i == 0 { "Rule" } else { "" }, line);
                }
            }
        }
        let lock_name =
            |kind: &Option<String>| lock_text(kind.as_deref()).unwrap_or(paint(Paint::Dim, "none"));
        let owner_lock = lock_name(&status.owner_lock);
        ui::field(
            "Phone PINs",
            if status.partnered() {
                format!(
                    "owner: {owner_lock}; partner: {}",
                    lock_name(&status.partner_lock)
                )
            } else {
                format!("owner: {owner_lock}")
            },
        );
    }
    match &status.dns_host {
        Some(host) => {
            ui::field(
                "Delay",
                status
                    .delay_tier
                    .as_deref()
                    .unwrap_or(not_reported)
                    .replace('_', " "),
            );
            ui::field(
                "DNS filter",
                status.dns_text().unwrap_or_else(|| host.clone()),
            );
            if let Some(on) = status.wifi {
                ui::field("Wi-Fi", if on { "on" } else { "off" });
            }
        }
        None => ui::field(
            "Settings",
            paint(
                Paint::Yellow,
                "none on the phone yet; run `quitlock setup` (or `quitlock enrol --config <file>`)",
            ),
        ),
    }
    ui::field(
        "Device ID",
        if hello.device_id.is_empty() {
            "(not enrolled)"
        } else {
            &hello.device_id
        },
    );
    ui::field(
        "App",
        format!("{} ({} build)", hello.app_version, hello.build),
    );
    let check = match &status.self_check {
        _ if !status.armed() => paint(Paint::Dim, "nothing is enforced (not armed)"),
        Some(problems) if problems.is_empty() => paint(Paint::Green, "✓ all policies in place"),
        Some(problems) => {
            let mut text = paint(Paint::Red, "⚠ problems found");
            for p in problems {
                text.push_str(&format!("\n                - {p}"));
            }
            text
        }
        None => not_reported.to_string(),
    };
    ui::field("Self-check", check);
    if status.armed() && !status.suspended.is_empty() {
        let mut list = format!("{} app(s)", status.suspended.len());
        for app in &status.suspended {
            // The package ID is what the lists take; the name says which app it is.
            let id = if app.name() == app.package {
                String::new()
            } else {
                format!(" [{}]", app.package)
            };
            list.push_str(&format!(
                "\n                - {}{id} ({})",
                app.name(),
                app.why()
            ));
        }
        ui::field("Suspended", list);
        ui::field(
            "",
            paint(
                Paint::Dim,
                "To allow one, add it to allowlist (a browser to browser_allowlist) and config push.",
            ),
        );
    }
    match &status.pending {
        None => ui::field("Pending", paint(Paint::Dim, "nothing")),
        Some(pending) => {
            let when = pending
                .deadline
                .map_or(not_reported.to_string(), inspect::format_time);
            let left = pending.remaining_ms.map_or(String::new(), |ms| {
                format!(" ({} left)", eventlog::duration(ms))
            });
            ui::field(
                "Pending",
                paint(Paint::Magenta, eventlog::pending_kind(&pending.kind)),
            );
            ui::field("", format!("takes effect at about {when}{left}"));
            ui::field(
                "",
                paint(Paint::Dim, "It can be cancelled on the phone until then."),
            );
        }
    }
    if let Some(waiting) = &status.waiting {
        ui::field(
            "Waiting",
            paint(Paint::Magenta, waiting_kind_text(&waiting.kind)),
        );
        ui::field(
            "",
            format!(
                "approved by {}; still needs {}",
                roles(&waiting.approved),
                roles(&waiting.needs)
            ),
        );
        if let Some(expires) = waiting.expires {
            ui::field(
                "",
                format!("expires at about {}", inspect::format_time(expires)),
            );
        }
    }
    if hello.pairing {
        println!();
        ui::info("The phone is waiting to pair a new key: run `quitlock enrol`.");
    }
    if hello.partner_ready {
        println!();
        ui::info(
            "The phone is waiting for a partner key: the partner runs `quitlock partner join` with the phone plugged into their computer.",
        );
    }
    println!();
    Ok(())
}
