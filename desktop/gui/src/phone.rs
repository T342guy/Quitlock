//! The Phone page: connect in one click, then the phone's state, any
//! countdown or change waiting for approval, its self-check and its people.

use eframe::egui::{self, RichText};
use quitlock_core::bundle::BundleType;
use quitlock_core::cjson::Value;
use quitlock_core::eventlog;
use quitlock_core::inspect::{self, fingerprint};
use quitlock_core::status::{self, Stage, lock_text, waiting_kind_text};
use quitlock_core::tally::tally;
use quitlock_core::watch::Snapshot;

use crate::app::{Conn, Intent, Page as Nav, Shared, Then, logo, protections};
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
    /// A phone set up for Wi-Fi, by its address.
    finder: crate::wifi::Finder,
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
    pub fn busy(&mut self, ctx: &egui::Context, snap: Option<&Snapshot>) -> bool {
        self.update.running(ctx, snap)
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, shared: &Shared) -> Vec<Intent> {
        let mut intents = Vec::new();
        let height = ui.available_height();
        theme::page(ui, |ui| {
            // Where the last islands end when the page is shorter than the window.
            let bottom = ui.max_rect().top() + height;
            let Some(snap) = shared.snap else {
                connect_card(ui, shared, &mut self.finder, &mut intents);
                self.usb_card(ui, shared);
                return;
            };
            if !shared.connected() {
                connect_card(ui, shared, &mut self.finder, &mut intents);
                self.usb_card(ui, shared);
                theme::muted(ui, "Last read from the phone:");
            }
            let right = (ui.available_width() * 0.36).clamp(332.0, 420.0);
            theme::beside(ui, right, |left, right| {
                self.state_column(left, shared, snap, bottom, &mut intents);
                self.side_column(right, shared, snap, bottom, &mut intents);
            });
        });
        intents
    }

    /// The phone's state, the apps it holds back, and the way out.
    fn state_column(
        &mut self,
        ui: &mut egui::Ui,
        shared: &Shared,
        snap: &Snapshot,
        bottom: f32,
        intents: &mut Vec<Intent>,
    ) {
        let s = &snap.status;
        let keyed = s.has_keys();
        let until = if keyed { f32::NEG_INFINITY } else { bottom };
        theme::island_to(ui, until, |ui| state(ui, snap, intents));
        if s.armed() {
            suspended_card(ui, shared, s, intents);
        }
        if keyed {
            self.leave_card(ui, shared, snap, bottom, intents);
        }
    }

    /// What counts down or waits, who holds the phone's keys, and its app.
    fn side_column(
        &mut self,
        ui: &mut egui::Ui,
        shared: &Shared,
        snap: &Snapshot,
        bottom: f32,
        intents: &mut Vec<Intent>,
    ) {
        let s = &snap.status;
        if let Some(pending) = &s.pending {
            theme::island(ui, |ui| countdown(ui, snap, pending));
        }
        if let Some(waiting) = &s.waiting {
            theme::island(ui, |ui| waiting_card(ui, s, waiting, intents));
        }
        if s.has_keys() {
            theme::island(ui, |ui| people(ui, shared, snap, intents));
            crate::wifi::card(ui, shared, intents);
            self.update.ui(ui, shared, snap, bottom, intents);
        } else {
            theme::island_to(ui, bottom, |ui| {
                theme::title(ui, "QuitLock app");
                about(ui, snap);
            });
        }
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
        snap: &Snapshot,
        bottom: f32,
        intents: &mut Vec<Intent>,
    ) {
        let p = theme::palette(ui.ctx());
        let s = &snap.status;
        let mine = shared.owner_keys_here();
        let delay = snap
            .config
            .as_ref()
            .map(|c| c.tier_duration().to_string())
            .unwrap_or_else(|| "its delay".into());
        theme::island_to(ui, bottom, |ui| {
            theme::title(ui, "Leave QuitLock");
            let what = if s.armed() {
                format!(
                    "QuitLock undoes all of its settings and stops being the device owner. The phone is armed, so this waits out its delay ({delay}); it can be cancelled on the phone until then, and protection stays on meanwhile."
                )
            } else {
                "QuitLock undoes all of its settings and stops being the device owner. The phone is not armed, so this happens at once (Remove now, on the phone, does the same).".to_string()
            };
            theme::prose(ui, what);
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
                ui.label(RichText::new(why).color(p.waiting.text));
            }
            let ready = shared.connected() && !shared.busy && refusal.is_none();
            ui.horizontal(|ui| {
                if !mine.is_empty() && theme::loosening(ui, "Request exit…", ready) {
                    self.confirm_exit = Some(false);
                }
                if s.owner_lock.is_some()
                    && theme::loosening(ui, "Request exit, to approve on the phone…", ready)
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

/// How to connect, the logo beside it, and how connecting goes.
fn connect_card(
    ui: &mut egui::Ui,
    shared: &Shared,
    finder: &mut crate::wifi::Finder,
    intents: &mut Vec<Intent>,
) {
    theme::island(ui, |ui| {
        const LOGO: f32 = 168.0;
        theme::beside(ui, LOGO, |steps, right| {
            connecting(steps, shared, finder, intents);
            logo(right, LOGO);
        });
    });
}

fn connecting(
    ui: &mut egui::Ui,
    shared: &Shared,
    finder: &mut crate::wifi::Finder,
    intents: &mut Vec<Intent>,
) {
    let p = theme::palette(ui.ctx());
    ui.label(RichText::new("Connect to your phone").display(28.0));
    ui.add_space(4.0);
    theme::prose(
        ui,
        "1.  Plug the phone into this computer with a USB cable.",
    );
    theme::prose(ui, "2.  Unlock it.");
    theme::muted(
        ui,
        "On an armed phone, a computer without the USB accessory (Windows) needs Allow USB debugging (5 min), tapped in QuitLock on the phone.",
    );
    if shared.wifi.any {
        theme::prose(
            ui,
            "Or without the cable: open QuitLock on the phone, on the same network as this computer.",
        );
    }
    ui.add_space(10.0);
    match shared.conn {
        Conn::Idle => {
            if let Some(why) = shared.stopped {
                theme::notice(ui, p.waiting, |ui| {
                    ui.label(
                        RichText::new("Stopped looking for the phone after 2 minutes")
                            .color(p.waiting.text)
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
                theme::spinner(ui);
                ui.label(
                    RichText::new(waiting.as_deref().unwrap_or("Looking for the phone…"))
                        .color(p.waiting.text)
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
            theme::notice(ui, p.waiting, |ui| {
                ui.label(
                    RichText::new("Not connected yet")
                        .color(p.waiting.text)
                        .semibold(),
                );
                ui.add(egui::Label::new(capitalised(&why)).wrap());
                ui.horizontal(|ui| {
                    theme::spinner(ui);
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
            ui.label(RichText::new(format!("Connected over {via}.")).color(p.held.text));
        }
    }
    if !shared.connected() {
        finder.ui(ui, shared, intents);
    }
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
pub fn capitalised(text: &str) -> String {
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

/// The phone's state in large type, what it is set to, and its self-check.
fn state(ui: &mut egui::Ui, snap: &Snapshot, intents: &mut Vec<Intent>) {
    let p = theme::palette(ui.ctx());
    let s = &snap.status;
    let stage = s.stage();
    // Only armed is in colour; every other stage is grey, with its word
    // and icon to tell them apart.
    let (icon, tone) = match stage {
        Stage::Armed => (Icon::Lock, p.held),
        _ => (Icon::Unlock, p.idle),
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
            .map(|c| c.tier_duration().to_string())
            .or_else(|| s.delay_tier.clone())
            .unwrap_or_default();
        facts.push(("Mode", mode));
        facts.push(("Delay", delay));
        facts.push(("DNS filter", s.dns_text().unwrap_or_default()));
    }
    let tag = (snap.hello.build != "release").then(|| {
        format!(
            "{} build · not for real use",
            capitalised_word(&snap.hello.build)
        )
    });
    theme::state_header(
        ui,
        theme::StateHeader {
            icon,
            title: stage.title(),
            sentence: stage.sentence(),
            tone,
            tag,
            facts,
        },
    );
    if s.armed() {
        self_check(ui, s);
    }
    if !s.has_settings() && stage != Stage::NotSetUp {
        ui.label(
            RichText::new("No settings on the phone yet: finish setting it up.")
                .color(p.waiting.text),
        );
    }
    if snap.hello.pairing {
        theme::notice(ui, p.held, |ui| {
            theme::prose(
                ui,
                "The phone is waiting to pair a new key: run Set up with your new key (the phone keeps its settings).",
            );
        });
    }
    if snap.partner_ready() {
        theme::notice(ui, p.held, |ui| {
            theme::prose(
                ui,
                "The phone is waiting for a partner key. Your partner plugs it into their computer and joins there, in QuitLock's People page (or with `quitlock partner join`).",
            );
            if theme::secondary(ui, "Join as the partner, on this computer…", true) {
                intents.push(Intent::Go(Nav::People));
            }
        });
    }
    if matches!(stage, Stage::NotSetUp | Stage::AlmostSetUp) {
        ui.add_space(4.0);
        if theme::primary(ui, "Set the phone up", true) {
            intents.push(Intent::Go(Nav::Setup));
        }
    }
}

/// What the phone's own check of its protections last found.
fn self_check(ui: &mut egui::Ui, s: &status::PhoneStatus) {
    let p = theme::palette(ui.ctx());
    let Some((text, good)) = protections(s) else {
        theme::muted(ui, "The phone did not report its self-check.");
        return;
    };
    ui.add_space(4.0);
    if good {
        theme::icon_line(ui, Icon::Check, &text, p.held.text);
        return;
    }
    theme::notice(ui, p.loosening, |ui| {
        ui.label(RichText::new(text).color(p.loosening.text).semibold());
        for problem in s.self_check.iter().flatten() {
            ui.label(format!("•  {problem}"));
        }
        theme::muted(
            ui,
            "Open Checks and apps on the phone for what each means and how to fix it.",
        );
    });
}

/// The ring, and how to stop what it counts to.
fn countdown(ui: &mut egui::Ui, snap: &Snapshot, pending: &status::Pending) {
    let p = theme::palette(ui.ctx());
    let remaining = snap.remaining_ms().unwrap_or(0);
    let total = status::countdown_total(&snap.history, pending.remaining_ms.unwrap_or(0));
    let done = 1.0 - remaining as f32 / total.max(1) as f32;
    let what = capitalised_word(eventlog::pending_kind(&pending.kind));
    let left = eventlog::duration(remaining);
    ui.vertical_centered(|ui| {
        ui.add_space(6.0);
        let said = format!("Counting down. {what}: takes effect in {left}.");
        theme::ring(ui, done, remaining, &what, &said);
        ui.add_space(10.0);
    });
    if let Some(deadline) = pending.deadline {
        theme::field(ui, "Takes effect", inspect::format_time(deadline));
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let quiet = |text: &str| RichText::new(text).color(p.ink_soft);
        ui.label(quiet("To stop it, tap "));
        ui.label(RichText::new("Cancel this change").semibold());
        ui.label(quiet(" on the phone: it needs nothing else."));
    });
}

/// A change waiting for approval, and who has given theirs.
fn waiting_card(
    ui: &mut egui::Ui,
    s: &status::PhoneStatus,
    waiting: &status::Waiting,
    intents: &mut Vec<Intent>,
) {
    let p = theme::palette(ui.ctx());
    theme::icon_line(ui, Icon::Hourglass, "Waiting for approval", p.waiting.text);
    theme::title(ui, &capitalised_word(waiting_kind_text(&waiting.kind)));
    if let Some(expires) = waiting.expires {
        theme::muted(ui, format!("Expires {}", inspect::format_time(expires)));
    }
    theme::approvals(ui, &tally(waiting, &s.partner_keys));
    ui.add_space(4.0);
    if theme::secondary(ui, "Review it", true) {
        intents.push(Intent::Go(Nav::Approvals));
    }
}

/// Whose keys the phone has, and whether each can approve on the phone.
fn people(ui: &mut egui::Ui, shared: &Shared, snap: &Snapshot, intents: &mut Vec<Intent>) {
    let p = theme::palette(ui.ctx());
    let s = &snap.status;
    theme::title(ui, "People");
    for (role, heading, keys, lock) in [
        ("Owner", "Owner", &s.owner_keys, &s.owner_lock),
        ("Partner", "Partners", &s.partner_keys, &s.partner_lock),
    ] {
        if role == "Partner" && !s.partnered() {
            continue;
        }
        let heading = if keys.len() > 1 { heading } else { role };
        ui.label(RichText::new(heading).semibold());
        for key in keys {
            let code = RichText::new(fingerprint(key)).monospace().size(13.0);
            ui.label(code.color(p.ink_soft));
            if let Some(entry) = shared.keys.iter().find(|e| &e.public_key == key) {
                theme::muted(ui, format!("On this computer as '{}'", entry.name));
            }
        }
        let how = match lock_text(lock.as_deref()) {
            Some(lock) => format!("Can approve on the phone, with a {lock}"),
            None => "Approves from a computer only".into(),
        };
        theme::muted(ui, how);
        ui.add_space(4.0);
    }
    if !s.partnered()
        && !shared.owner_keys_here().is_empty()
        && !snap.partner_ready()
        && theme::secondary(ui, "Add a partner…", true)
    {
        intents.push(Intent::Guide(crate::people::Guide::AddPartner));
    }
}

/// The app's version on the phone, and which phone this is.
pub fn about(ui: &mut egui::Ui, snap: &Snapshot) {
    let build = &snap.hello.build;
    theme::field(
        ui,
        "On the phone",
        format!("{} ({build} build)", snap.hello.app_version),
    );
    if !snap.hello.device_id.is_empty() {
        let p = theme::palette(ui.ctx());
        let id = RichText::new(&snap.hello.device_id).monospace().size(12.0);
        ui.label(RichText::new("Device ID").size(15.0).color(p.ink_muted));
        ui.add(egui::Label::new(id.color(p.ink_soft)).wrap());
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
    theme::island(ui, |ui| {
        ui.horizontal(|ui| {
            theme::title(ui, "Suspended apps");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::secondary(ui, "Choose apps…", shared.connected()) {
                    intents.push(Intent::ChooseApps);
                }
            });
        });
        theme::muted(
            ui,
            if s.suspended.is_empty() {
                "No apps are suspended."
            } else {
                "Installed, but kept from running. Allowing one is a loosening change: it waits out the delay."
            },
        );
        for app in &s.suspended {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                theme::app_tile(ui, app.name(), &app.package, 40.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new(app.name()).semibold());
                    theme::muted(ui, capitalised(app.why()));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if app.reason != "blocklist"
                        && theme::loosening(ui, "Allow…", shared.snap.is_some())
                    {
                        intents.push(Intent::Allow(app.clone()));
                    }
                });
            });
        }
    });
}

/// The connection fails because this user may not open the phone over USB.
pub fn no_usb_access(conn: &Conn) -> bool {
    matches!(conn, Conn::Lost(why) if why.contains(quitlock_core::udev::NO_ACCESS))
}
