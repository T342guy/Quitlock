//! On Linux, letting this computer open the phone over USB, which the USB
//! accessory needs (docs/src/guide/desktop-app.md, "USB access on Linux").
//! Shown when a connection fails for that reason: the udev rule is shown
//! first, and written with pkexec only after the person agrees
//! (docs/src/dev/decisions.md, "Made for the first release (2026-12-15)").

use eframe::egui::{self, RichText};
use quitlock_core::aoa::{self, Access};
use quitlock_core::udev::{self, Elevate, UDEV_RULES_PATH};

use crate::task::Task;
use crate::theme;

/// What the USB check found.
enum Found {
    /// The phone can be opened now: plugging it in again is enough.
    Fine,
    /// The rule this computer needs, and whether pkexec can write it.
    Rules { rules: String, pkexec: bool },
}

/// The "USB access" card, from checking what may be opened to the rule
/// written.
#[derive(Default)]
pub struct Card {
    checking: Option<Task<Result<Access, String>>>,
    found: Option<Found>,
    /// Asking whether to write the rule.
    asking: bool,
    writing: Option<Task<Result<Vec<String>, String>>>,
    outcome: Option<Result<String, String>>,
}

impl Card {
    /// Whether the card has started: it starts over when shown again.
    pub fn started(&self) -> bool {
        self.checking.is_some() || self.found.is_some()
    }

    /// The check's answer, as if USB had been looked at. For tests: the
    /// real check depends on what is plugged in.
    #[cfg(test)]
    pub fn checked(&mut self, access: Access, pkexec: bool) {
        self.checking = None;
        self.found = Some(found(Ok(access), pkexec));
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        self.poll(ui.ctx());
        let p = theme::palette(ui.ctx());
        theme::island(ui, |ui| {
            theme::title(ui, "Allow USB access");
            match &self.found {
                None => {
                    ui.horizontal(|ui| {
                        theme::spinner(ui);
                        theme::muted(ui, "Checking what this computer may open over USB…");
                    });
                }
                Some(Found::Fine) => {
                    theme::prose(
                        ui,
                        "This computer can open the phone over USB now. Unplug the phone and plug it in again.",
                    );
                }
                Some(Found::Rules { rules, pkexec }) => {
                    ui.label(format!(
                        "Linux does not let this program open the phone over USB yet. An armed phone talks to this computer over USB without adb, so it needs this udev rule, in {UDEV_RULES_PATH}:"
                    ));
                    ui.add_space(4.0);
                    ui.label(RichText::new(rules.trim_end()).monospace());
                    ui.add_space(6.0);
                    match &self.outcome {
                        Some(Ok(text)) => {
                            ui.label(RichText::new(text).color(p.held.text));
                        }
                        Some(Err(text)) => {
                            ui.label(RichText::new(text).color(p.loosening.text));
                        }
                        None => {}
                    }
                    if self.writing.is_some() {
                        ui.horizontal(|ui| {
                            theme::spinner(ui);
                            theme::muted(ui, "Waiting for the password window…");
                        });
                    } else if *pkexec {
                        if theme::primary(ui, "Allow USB access…", true) {
                            self.asking = true;
                        }
                    } else {
                        theme::muted(
                            ui,
                            "This computer has no pkexec, so the app cannot write it. Run these commands in a terminal:",
                        );
                    }
                    let commands = udev::commands(rules);
                    if *pkexec {
                        egui::CollapsingHeader::new("Or run these commands in a terminal")
                            .id_salt("udev-commands")
                            .show(ui, |ui| {
                                ui.label(RichText::new(commands.trim_end()).monospace());
                            });
                    } else {
                        ui.label(RichText::new(commands.trim_end()).monospace());
                    }
                }
            }
        });
        self.ask(ui.ctx());
    }

    fn ask(&mut self, ctx: &egui::Context) {
        if !self.asking {
            return;
        }
        let Some(Found::Rules { rules, .. }) = &self.found else {
            self.asking = false;
            return;
        };
        let answer = crate::dialogs::confirm(
            ctx,
            "write-udev-rule",
            "Write the udev rule?",
            &format!(
                "This writes the rule shown to {UDEV_RULES_PATH} and reloads udev, as an administrator. Your computer asks for your password in a window of its own."
            ),
            "Write the rule",
        );
        match answer {
            Some(true) => {
                self.asking = false;
                self.outcome = None;
                let rules = rules.clone();
                tracing::info!("writing the udev rule with pkexec");
                self.writing = Some(Task::spawn(ctx, move || {
                    udev::install(&rules, Elevate::Pkexec)
                }));
            }
            Some(false) => self.asking = false,
            None => {}
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        if self.checking.is_none() && self.found.is_none() {
            self.checking = Some(Task::spawn(ctx, aoa::access));
        }
        if let Some(result) = self.checking.as_ref().and_then(Task::poll) {
            self.checking = None;
            self.found = Some(found(result, udev::pkexec_found()));
        }
        if let Some(result) = self.writing.as_ref().and_then(Task::poll) {
            self.writing = None;
            self.outcome = Some(match result {
                Ok(warnings) => {
                    let mut text = format!(
                        "Wrote {UDEV_RULES_PATH}. Unplug the phone and plug it in again; the app connects by itself."
                    );
                    for warning in warnings {
                        text.push_str(&format!(" Note: {warning}."));
                    }
                    Ok(text)
                }
                Err(why) => Err(format!(
                    "Not written: {why}. You can run the commands below in a terminal instead."
                )),
            });
        }
    }
}

fn found(access: Result<Access, String>, pkexec: bool) -> Found {
    let vendors = match access {
        Ok(Access::Fine) => return Found::Fine,
        Ok(Access::Denied(vendors)) => vendors,
        Ok(Access::NoPhone) => Vec::new(),
        Err(why) => {
            // The rule for the accessory still helps; say what went wrong in the log.
            tracing::warn!(%why, "could not check USB access");
            Vec::new()
        }
    };
    Found::Rules {
        rules: udev::udev_rules(&vendors),
        pkexec,
    }
}
