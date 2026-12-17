//! The Phone page: connect in one click, then the phone's state, any
//! countdown or change waiting for approval, its self-check and its people.

use eframe::egui::{self, RichText};
use quitlock_core::bundle::BundleType;
use quitlock_core::cjson::Value;
use quitlock_core::eventlog;
use quitlock_core::inspect::{self, fingerprint};
use quitlock_core::status::{self, Stage, lock_text, waiting_kind_text};
use quitlock_core::tally::tally;

use crate::app::{Conn, Intent, Page as Nav, Shared, Then};
use crate::dialogs::Choice;
use crate::jobs::Deliver;
use crate::theme::icons::Icon;
use crate::theme::{self, Weight};

#[derive(Default)]
pub struct Page {
    /// Asking "request exit?": Some(true) as a draft to approve on the phone.
    confirm_exit: Option<bool>,
    /// The app's version, and its updates.
    update: crate::update::Card,
    /// The udev rule, offered when a connection fails for want of it.
    #[cfg(target_os = "linux")]
    usb: crate::usb::Card,
}

impl Page {
    /// An APK was chosen to update the phone with.
    pub fn update_apk_chosen(&mut self, path: std::path::PathBuf) {
        self.update.file_chosen(path);
    }

    /// An update's APK is being fetched or read.
    pub fn busy(
        &mut self,
        ctx: &egui::Context,
        snap: Option<&quitlock_core::watch::Snapshot>,
    ) -> bool {
        self.update.running(ctx, snap)
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, shared: &Shared) -> Vec<Intent> {
        let mut intents = Vec::new();
        theme::page(ui, |ui| {
            theme::page_header(ui, "Phone", None, |_| {});
            match shared.snap {
                None => {
                    connect_card(ui, shared, &mut intents);
                    self.usb_card(ui, shared);
                }
                Some(snap) => {
                    if !shared.connected() {
                        connect_card(ui, shared, &mut intents);
                        self.usb_card(ui, shared);
                        ui.add_space(12.0);
                        theme::muted(ui, "Last read from the phone:");
                    }
                    overview(ui, shared, snap, &mut intents);
                    if snap.status.has_keys() {
                        ui.add_space(12.0);
                        self.update.ui(ui, shared, snap, &mut intents);
                        ui.add_space(12.0);
                        self.leave_card(ui, shared, snap, &mut intents);
                    }
                }
            }
        });
        intents
    }

    /// On Linux, the udev rule, while the connection fails for want of it.
    fn usb_card(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        #[cfg(target_os = "linux")]
        {
            if no_usb_access(shared.conn) {
                ui.add_space(12.0);
                self.usb.ui(ui);
            } else if self.usb.started() && !matches!(shared.conn, Conn::Connecting(_)) {
                // Connected, stopped or failing for another reason: check
                // afresh next time. A retry's brief "connecting" keeps it,
                // so a question on show stays.
                self.usb = crate::usb::Card::default();
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = (ui, shared);
    }

    /// The USB access card, for tests.
    #[cfg(all(test, target_os = "linux"))]
    pub fn usb(&mut self) -> &mut crate::usb::Card {
        &mut self.usb
    }

    fn leave_card(
        &mut self,
        ui: &mut egui::Ui,
        shared: &Shared,
        snap: &quitlock_core::watch::Snapshot,
        intents: &mut Vec<Intent>,
    ) {
        let p = theme::palette(ui.ctx());
        let s = &snap.status;
        let mine = shared.owner_keys_here();
        let delay = snap
            .config
            .as_ref()
            .map(|c| c.delay_text())
            .unwrap_or_else(|| "its delay".into());
        theme::card(ui, |ui| {
            theme::title(ui, "Leave QuitLock");
            let what = if s.armed() {
                format!(
                    "QuitLock undoes all of its settings and stops being the device owner. The phone is armed, so this waits out its delay ({delay}); it can be cancelled on the phone until then, and protection stays on meanwhile."
                )
            } else {
                "QuitLock undoes all of its settings and stops being the device owner. The phone is not armed, so this happens at once (Remove now, on the phone, does the same).".to_string()
            };
            ui.label(what);
            if s.partnered() {
                theme::muted(ui, "In partner mode your partner must approve it too.");
            }
            let refusal = if s.waiting.is_some() {
                Some(
                    "A change is waiting for approval on the phone: approve or cancel it there first.",
                )
            } else if s.pending.is_some() {
                Some(
                    "Another change is counting down: cancel it on the phone or let it finish first.",
                )
            } else {
                None
            };
            if let Some(why) = refusal {
                ui.label(RichText::new(why).color(p.unarmed));
            }
            let ready = shared.connected() && !shared.busy && refusal.is_none();
            ui.horizontal(|ui| {
                if !mine.is_empty() && theme::secondary(ui, "Request exit…", ready) {
                    self.confirm_exit = Some(false);
                }
                if s.owner_lock.is_some()
                    && theme::secondary(ui, "Request exit, to approve on the phone…", ready)
                {
                    self.confirm_exit = Some(true);
                }
            });
            if mine.is_empty() && s.owner_lock.is_none() {
                theme::muted(
                    ui,
                    "None of the phone's owner keys is on this computer, and the phone has no owner PIN or password. Import your key (People), or restore it from its recovery phrase. Lost it? On the phone: Leave or recover, Pair a new key.",
                );
            } else if mine.is_empty() {
                theme::muted(
                    ui,
                    "None of the phone's owner keys is on this computer: send it to approve on the phone with your phone PIN or password, or tap Request exit on the phone itself.",
                );
            }
        });
        if let Some(draft) = self.confirm_exit {
            let mut text = if s.armed() {
                format!(
                    "After the phone's delay ({delay}), QuitLock removes every restriction and stops being the device owner. You can cancel it on the phone until then."
                )
            } else {
                "QuitLock removes every restriction and stops being the device owner, at once."
                    .to_string()
            };
            // Enough partners could let it apply at once, if they sign before it is sent.
            let at_once =
                s.armed() && !draft && matches!(s.rule_in_force(), Some(r) if r.at_once > 0);
            if at_once {
                text.push_str(" With enough of your partners' signatures it applies at once instead: save it for them to sign first.");
            }
            let other = at_once.then_some(crate::dialogs::SAVE_FOR_PARTNERS);
            match crate::dialogs::confirm_or(
                ui.ctx(),
                "confirm-exit",
                "Request exit?",
                &text,
                "Request exit",
                other,
            ) {
                Some(choice @ (Choice::Yes | Choice::Other)) => {
                    self.confirm_exit = None;
                    let deliver = Deliver {
                        bundle_type: BundleType::Exit,
                        body: Value::object::<String>([]),
                        needs_partner: s.partnered(),
                        save: choice == Choice::Other,
                        apk: None,
                    };
                    intents.push(if draft {
                        Intent::Draft(deliver)
                    } else {
                        Intent::Unlock {
                            keys: mine,
                            title: "Sign the exit".into(),
                            explain: "Your key signs the exit; the phone checks it, then waits out its delay.".into(),
                            then: Then::Deliver(deliver),
                        }
                    });
                }
                Some(Choice::No) => self.confirm_exit = None,
                None => {}
            }
        }
    }
}

fn connect_card(ui: &mut egui::Ui, shared: &Shared, intents: &mut Vec<Intent>) {
    let p = theme::palette(ui.ctx());
    theme::card(ui, |ui| {
        ui.add_space(4.0);
        ui.label(RichText::new("Connect to your phone").size(24.0).semibold());
        ui.add_space(4.0);
        ui.label("1.  Plug the phone into this computer with a USB cable.");
        ui.label("2.  Unlock it.");
        theme::muted(
            ui,
            "On an armed phone, a computer without the USB accessory (Windows) needs Allow USB debugging (5 min), tapped in QuitLock on the phone.",
        );
        ui.add_space(10.0);
        match shared.conn {
            Conn::Idle => {
                if let Some(why) = shared.stopped {
                    theme::notice(ui, p.unarmed, p.unarmed_soft, |ui| {
                        ui.label(
                            RichText::new("Stopped looking for the phone after 2 minutes")
                                .color(p.unarmed)
                                .semibold(),
                        );
                        ui.add(egui::Label::new(capitalised(why)).wrap());
                        theme::muted(
                            ui,
                            "Check the cable and that the phone is unlocked, then connect again.",
                        );
                    });
                }
                if theme::primary(ui, "  Connect to phone  ", true) {
                    intents.push(Intent::Connect);
                }
            }
            Conn::Connecting(waiting) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(
                        RichText::new(waiting.as_deref().unwrap_or("Looking for the phone…"))
                            .color(p.unarmed)
                            .semibold(),
                    );
                });
                if theme::secondary(ui, "Stop", true) {
                    intents.push(Intent::Disconnect);
                }
            }
            Conn::Lost(why) => {
                // The card below shows the rule and can write it.
                let why = if cfg!(target_os = "linux") && no_usb_access(shared.conn) {
                    format!(
                        "{}: allow it below, then plug the phone in again.",
                        quitlock_core::udev::NO_ACCESS
                    )
                } else {
                    why.clone()
                };
                theme::notice(ui, p.unarmed, p.unarmed_soft, |ui| {
                    ui.label(
                        RichText::new("Not connected yet")
                            .color(p.unarmed)
                            .semibold(),
                    );
                    ui.add(egui::Label::new(capitalised(&why)).wrap());
                    ui.horizontal(|ui| {
                        ui.spinner();
                        theme::muted(ui, "Trying again by itself every few seconds.");
                    });
                });
                ui.horizontal(|ui| {
                    if theme::primary(ui, "Try again now", true) {
                        intents.push(Intent::Connect);
                    }
                    if theme::secondary(ui, "Stop", true) {
                        intents.push(Intent::Disconnect);
                    }
                });
            }
            Conn::Connected(via) => {
                ui.label(RichText::new(format!("Connected over {via}.")).color(p.armed));
            }
        }
    });
}

/// "dev" → "Dev".
fn capitalised_word(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// "the phone is locked" → "The phone is locked."
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    let mut out: String = chars
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    out.push_str(chars.as_str());
    if !out.ends_with('.') {
        out.push('.');
    }
    out
}

fn overview(
    ui: &mut egui::Ui,
    shared: &Shared,
    snap: &quitlock_core::watch::Snapshot,
    intents: &mut Vec<Intent>,
) {
    let p = theme::palette(ui.ctx());
    let s = &snap.status;
    let stage = s.stage();
    // Only armed is in colour; every other stage is grey, with its word
    // and icon to tell them apart.
    let (icon, fg, bg, on_fg) = match stage {
        Stage::Armed => (Icon::Lock, p.armed, p.armed_soft, p.on_accent),
        _ => (Icon::Unlock, p.idle, p.sunken, p.bg),
    };
    let mut facts = Vec::new();
    if s.has_settings() {
        let mode = match s.mode.as_str() {
            "partner" => "Partner: loosening needs a partner too".to_string(),
            "solo" => "Solo: you approve every change".to_string(),
            other => other.to_string(),
        };
        let delay = snap
            .config
            .as_ref()
            .map(|c| c.delay_text())
            .or_else(|| s.delay_tier.clone())
            .unwrap_or_default();
        facts.push(("Mode", mode));
        facts.push(("Delay", delay));
        facts.push(("DNS filter", s.dns_host.clone().unwrap_or_default()));
    }
    // With keys, the QuitLock app card below shows the version.
    if !s.has_keys() {
        let app = format!("{} ({} build)", snap.hello.app_version, snap.hello.build);
        facts.push(("App", app));
    }
    let tag = (snap.hello.build != "release").then(|| {
        format!(
            "{} build · not for real use",
            capitalised_word(&snap.hello.build)
        )
    });
    let header = theme::StateHeader {
        icon,
        title: stage.title(),
        sentence: stage.sentence(),
        fg,
        bg,
        on_fg,
        tag,
        facts,
    };
    theme::state_header(ui, header, |ui| {
        if !s.has_settings() && stage != Stage::NotSetUp {
            ui.add_space(12.0);
            ui.label(
                RichText::new("No settings on the phone yet: finish setting it up.")
                    .color(p.unarmed),
            );
        }
        if snap.hello.pairing {
            ui.add_space(12.0);
            ui.label(
                RichText::new(
                    "The phone is waiting to pair a new key: run Set up with your new key (the phone keeps its settings).",
                )
                .color(p.accent),
            );
        }
        if snap.hello.partner_ready {
            ui.add_space(12.0);
            ui.label(
                RichText::new("The phone is waiting for a partner key. Your partner plugs it into their computer and joins there, in QuitLock's People page (or with `quitlock partner join`).")
                    .color(p.accent),
            );
            if theme::secondary(ui, "Join as the partner, on this computer…", true) {
                intents.push(Intent::Go(Nav::People));
            }
        }
        if matches!(stage, Stage::NotSetUp | Stage::AlmostSetUp) {
            ui.add_space(12.0);
            if theme::primary(ui, "Set the phone up", true) {
                intents.push(Intent::Go(Nav::Setup));
            }
        }
    });

    if let Some(pending) = &s.pending {
        ui.add_space(16.0);
        theme::banded_card(
            ui,
            Icon::Hourglass,
            "Counting down",
            p.pending,
            p.pending_soft,
            |ui| {
                let remaining = snap.remaining_ms().unwrap_or(0);
                let total =
                    status::countdown_total(&snap.history, pending.remaining_ms.unwrap_or(0));
                let done = 1.0 - remaining as f32 / total.max(1) as f32;
                let what = |ui: &mut egui::Ui| {
                    theme::title(ui, &capitalised_word(eventlog::pending_kind(&pending.kind)));
                    if let Some(deadline) = pending.deadline {
                        theme::muted(ui, format!("At about {}.", inspect::format_time(deadline)));
                    }
                    theme::muted(
                        ui,
                        "To stop it, tap Cancel this change on the phone: it needs nothing else.",
                    );
                };
                theme::countdown(
                    ui,
                    what,
                    "Takes effect in",
                    &eventlog::duration(remaining),
                    done,
                );
            },
        );
    }

    if let Some(waiting) = &s.waiting {
        ui.add_space(16.0);
        theme::banded_card(
            ui,
            Icon::Approvals,
            "Waiting for approval",
            p.pending,
            p.pending_soft,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    theme::title(ui, &capitalised_word(waiting_kind_text(&waiting.kind)));
                    if let Some(expires) = waiting.expires {
                        theme::muted(ui, format!("Expires {}", inspect::format_time(expires)));
                    }
                });
                theme::approval_bar(ui, &tally(waiting, &s.partner_keys));
                if theme::secondary(ui, "Review it", true) {
                    intents.push(Intent::Go(Nav::Approvals));
                }
            },
        );
    }

    if s.armed() {
        ui.add_space(12.0);
        theme::card(ui, |ui| {
            theme::title(ui, "Self-check");
            match &s.self_check {
                Some(problems) if problems.is_empty() => {
                    ui.label(RichText::new("✔ All policies in place.").color(p.armed));
                }
                Some(problems) => {
                    ui.label(RichText::new("⚠ Problems found").color(p.danger).semibold());
                    for problem in problems {
                        ui.label(format!("•  {problem}"));
                    }
                    theme::muted(
                        ui,
                        "Open Checks and apps on the phone for what each means and how to fix it.",
                    );
                }
                None => theme::muted(ui, "Not reported."),
            }
        });
        if !s.suspended.is_empty() {
            ui.add_space(12.0);
            suspended_card(ui, shared, s, intents);
        }
    }

    if s.has_keys() {
        ui.add_space(12.0);
        theme::card(ui, |ui| {
            theme::title(ui, "People");
            let whose = |key: &[u8; 32]| -> RichText {
                match shared.keys.iter().find(|e| &e.public_key == key) {
                    Some(e) => RichText::new(format!(
                        "{}   on this computer as '{}'",
                        fingerprint(key),
                        e.name
                    ))
                    .color(p.armed),
                    None => RichText::new(fingerprint(key)),
                }
            };
            for (i, key) in s.owner_keys.iter().enumerate() {
                theme::field(ui, if i == 0 { "Owner keys" } else { "" }, whose(key));
            }
            for (i, key) in s.partner_keys.iter().enumerate() {
                theme::field(ui, if i == 0 { "Partner keys" } else { "" }, whose(key));
            }
            let lock = |kind: &Option<String>| lock_text(kind.as_deref()).unwrap_or("none".into());
            theme::field(ui, "Owner's phone lock", lock(&s.owner_lock));
            if s.partnered() {
                theme::field(ui, "Partner's phone lock", lock(&s.partner_lock));
            } else if !shared.owner_keys_here().is_empty() && !snap.hello.partner_ready {
                ui.add_space(6.0);
                if theme::secondary(ui, "Add a partner…", true) {
                    intents.push(Intent::Guide(crate::people::Guide::AddPartner));
                }
            }
        });
    }
    ui.add_space(8.0);
    if !snap.hello.device_id.is_empty() {
        theme::muted(ui, format!("Device ID {}", snap.hello.device_id));
    }
}

/// The apps QuitLock keeps suspended, each with why, and Allow… where a
/// list can allow it (a blocklisted app is taken off the blocklist in
/// Settings instead).
fn suspended_card(
    ui: &mut egui::Ui,
    shared: &Shared,
    s: &status::PhoneStatus,
    intents: &mut Vec<Intent>,
) {
    theme::card(ui, |ui| {
        theme::title(ui, "Suspended apps");
        theme::muted(
            ui,
            "Installed, but kept from running. Allowing one is a loosening change: it waits out the delay.",
        );
        for app in &s.suspended {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&app.package).semibold());
                theme::muted(ui, app.why());
                if app.reason != "blocklist"
                    && theme::secondary(ui, "Allow…", shared.snap.is_some())
                {
                    intents.push(Intent::Allow(app.clone()));
                }
            });
        }
    });
}

/// The connection fails because this user may not open the phone over USB.
pub fn no_usb_access(conn: &Conn) -> bool {
    matches!(conn, Conn::Lost(why) if why.contains(quitlock_core::udev::NO_ACCESS))
}
