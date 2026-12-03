//! The Approvals page: the change waiting on the phone, approved here with
//! the partner key; and changes sent as a file, approved and saved.

use std::path::Path;

use eframe::egui::{self, RichText, ScrollArea};
use quitlock_core::bundle::Envelope;
use quitlock_core::keystore::{Entry, KeyStore};
use quitlock_core::phone::{self, roles};
use quitlock_core::status::waiting_kind_text;
use quitlock_core::watch::Snapshot;
use quitlock_core::{files, inspect, keys};

use crate::app::{Banner, Intent, Opening, Shared};
use crate::jobs::WaitingView;
use crate::theme;

/// A change opened from a file, to approve.
struct FileChange {
    name: String,
    bytes: Vec<u8>,
    summary: String,
    needs_partner: bool,
    signer_ids: Vec<[u8; 32]>,
    chosen: usize,
}

#[derive(Default)]
pub struct Page {
    /// What identifies the waiting change last read (type and expiry).
    seen: Option<(String, Option<u64>)>,
    asked: bool,
    waiting: Option<Result<Option<WaitingView>, String>>,
    file: Option<FileChange>,
}

impl Page {
    pub fn phone_read(&mut self, snap: &Snapshot) {
        let now = snap
            .status
            .waiting
            .as_ref()
            .map(|w| (w.kind.clone(), w.expires));
        if now != self.seen {
            self.seen = now;
            self.asked = false;
            self.waiting = None;
        }
    }

    pub fn waiting_read(&mut self, result: Result<Option<WaitingView>, String>) {
        self.waiting = Some(result);
    }

    pub fn sent(&mut self) {
        self.asked = false;
        self.waiting = None;
        self.file = None;
    }

    pub fn load_file(&mut self, store: &KeyStore, path: &Path) -> Option<Banner> {
        let fail = |text: String| Some(Banner { good: false, text });
        let bytes = match files::read(path) {
            Ok(b) => b,
            Err(e) => return fail(e.to_string()),
        };
        match Envelope::decode(&bytes) {
            Ok((envelope, _)) if envelope.signatures.is_empty() => {
                return fail("This change carries no signature yet. The owner signs it first, then sends it to you.".into());
            }
            Ok(_) => {}
            Err(e) => {
                return fail(format!(
                    "{} is not a QuitLock change this app can read: {e}",
                    path.display()
                ))
            }
        }
        let local = keys::local_keys(store).unwrap_or_default();
        let now = files::now_ms().unwrap_or(0);
        let summary = match inspect::summarise(&bytes, &local, now) {
            Ok(s) => s,
            Err(e) => return fail(e),
        };
        let name = path
            .file_stem()
            .map(|s| format!("{}-approved.qlb", s.to_string_lossy()))
            .unwrap_or_else(|| "approved.qlb".into());
        self.file = Some(FileChange {
            name,
            needs_partner: summary.needs_partner,
            signer_ids: summary.signer_ids.clone(),
            summary: summary.text.clone(),
            chosen: 0,
            bytes,
        });
        None
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, shared: &Shared) -> Vec<Intent> {
        let mut intents = Vec::new();
        ui.heading("Approvals");
        ui.add_space(6.0);
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(860.0);
                self.on_phone(ui, shared, &mut intents);
                ui.add_space(14.0);
                self.file_card(ui, shared, &mut intents);
            });
        intents
    }

    fn on_phone(&mut self, ui: &mut egui::Ui, shared: &Shared, intents: &mut Vec<Intent>) {
        let p = theme::palette(ui.ctx());
        theme::card(ui, |ui| {
            theme::title(ui, "Waiting on the phone");
            let Some(snap) = shared.snap else {
                ui.label("Connect to the phone to see what waits for approval.");
                return;
            };
            let Some(waiting) = &snap.status.waiting else {
                theme::muted(ui, "Nothing is waiting for approval.");
                return;
            };
            ui.label(
                RichText::new(capital(waiting_kind_text(&waiting.kind)))
                    .size(16.0)
                    .strong(),
            );
            theme::field(ui, "Approved by", roles(&waiting.approved));
            theme::field(ui, "Still needs", roles(&waiting.needs));
            if let Some(expires) = waiting.expires {
                theme::field(ui, "Expires", inspect::format_time(expires));
            }
            if !self.asked && shared.connected() && !shared.busy {
                self.asked = true;
                intents.push(Intent::ReadWaiting);
            }
            match &self.waiting {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        theme::muted(ui, "Reading the change…");
                    });
                }
                Some(Err(why)) => {
                    ui.label(RichText::new(format!("Could not read it: {why}")).color(p.danger));
                }
                Some(Ok(None)) => theme::muted(ui, "Nothing is waiting any more."),
                Some(Ok(Some(view))) => {
                    ui.add_space(6.0);
                    summary(ui, &view.summary);
                    ui.add_space(6.0);
                    let partner_key = snap.status.partner_key;
                    let mine =
                        partner_key.and_then(|k| shared.keys.iter().find(|e| e.public_key == k));
                    let needs_partner = view.needs.iter().any(|r| r == "partner");
                    let needs_owner = view.needs.iter().any(|r| r == "owner");
                    if needs_partner {
                        match mine {
                            Some(entry) => {
                                if theme::primary(
                                    ui,
                                    &format!("Approve as the partner, with '{}'", entry.name),
                                    !shared.busy,
                                ) {
                                    intents.push(Intent::Approve {
                                        bytes: view.bytes.clone(),
                                        key: entry.clone(),
                                    });
                                }
                            }
                            None => {
                                ui.label("The partner approves it in one of these ways:");
                                if snap.status.partner_lock.is_some() {
                                    ui.label("•  On the phone: tap Approve as the partner and type their phone PIN or password.");
                                }
                                if partner_key.is_some() {
                                    ui.label("•  In person: plug the phone into their computer and approve it there.");
                                    ui.label("•  Remotely: send them the change as a file (Settings saves one when you send).");
                                }
                            }
                        }
                    }
                    if needs_owner {
                        ui.label("You: on the phone, tap Approve as the owner and type your phone PIN or password.");
                    }
                }
            }
            ui.add_space(4.0);
            theme::muted(
                ui,
                "Until it is approved nothing changes. To drop it, tap Cancel on the phone.",
            );
        });
    }

    fn file_card(&mut self, ui: &mut egui::Ui, shared: &Shared, intents: &mut Vec<Intent>) {
        let p = theme::palette(ui.ctx());
        theme::card(ui, |ui| {
            theme::title(ui, "Approve a change sent as a file");
            theme::muted(ui, "For a partner far away: the owner sends you a .qlb file; approve it here and send the file back.");
            if theme::secondary(ui, "Open a change…", true) {
                intents.push(Intent::Open(Opening::BundleToSign));
            }
            let Some(file) = &mut self.file else {
                return;
            };
            ui.add_space(6.0);
            summary(ui, &file.summary);
            if !file.needs_partner {
                theme::muted(ui, "This change does not need a partner's approval: the owner's alone is enough. Signing it does no harm.");
            }
            let keys: Vec<&Entry> = shared.keys.iter().collect();
            if keys.is_empty() {
                ui.label("There is no key on this computer to approve with.");
                return;
            }
            if file.chosen >= keys.len() {
                file.chosen = 0;
            }
            if keys.len() > 1 {
                egui::ComboBox::from_id_salt("approve-key")
                    .selected_text(keys::label(keys[file.chosen]))
                    .show_ui(ui, |ui| {
                        for (i, key) in keys.iter().enumerate() {
                            ui.selectable_value(&mut file.chosen, i, keys::label(key));
                        }
                    });
            }
            let key = keys[file.chosen];
            let refusal = if file
                .signer_ids
                .contains(&quitlock_core::bundle::key_id(&key.public_key))
            {
                Some(format!(
                    "This already carries the signature of your key '{}'.",
                    key.name
                ))
            } else {
                phone::summarise_for_approval(&file.bytes, Vec::new(), &[])
                    .ok()
                    .and_then(|s| phone::approval_refusal(&s, key))
            };
            if let Some(why) = &refusal {
                ui.label(RichText::new(why).color(p.danger));
            }
            if theme::primary(
                ui,
                &format!("Approve with '{}'", key.name),
                refusal.is_none(),
            ) {
                intents.push(Intent::SignFile {
                    bytes: file.bytes.clone(),
                    key: key.clone(),
                    name: file.name.clone(),
                });
            }
        });
    }
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

/// A bundle's description, as the library writes it.
fn summary(ui: &mut egui::Ui, text: &str) {
    let p = theme::palette(ui.ctx());
    egui::Frame::new()
        .fill(p.bg)
        .corner_radius(8)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text.trim_end()).monospace());
        });
}
