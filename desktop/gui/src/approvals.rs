//! The Approvals page: the change waiting on the phone, approved here with
//! the partner key; and a change in a file, approved and saved, or sent to
//! the phone as it is.

use std::path::Path;

use eframe::egui::{self, RichText};
use quitlock_core::bundle::Envelope;
use quitlock_core::keystore::{Entry, KeyStore};
use quitlock_core::phone;
use quitlock_core::status::waiting_kind_text;
use quitlock_core::tally::tally;
use quitlock_core::watch::Snapshot;
use quitlock_core::{files, inspect, keys};

use crate::app::{Banner, Intent, Opening, Shared, Then};
use crate::jobs::{self, WaitingView};
use crate::theme;
use crate::theme::icons::Icon;

/// A change opened from a file: to approve and save, or to send as it is.
struct OpenedFile {
    path: String,
    /// The name to save it under once approved.
    approved_name: String,
    bytes: Vec<u8>,
    summary: String,
    /// The phone it was made for (hex, as the hello names it).
    device_id: String,
    expired: bool,
    /// An update whose APK is not the one signed.
    wrong_apk: bool,
    needs_partner: bool,
    signer_ids: Vec<[u8; 32]>,
    /// Why the phone could not take it as it is, if it could not.
    unsendable: Option<String>,
    /// An index into the keys that can approve it.
    chosen: usize,
}

#[derive(Default)]
pub struct Page {
    /// What identifies the waiting change last read (type and expiry).
    seen: Option<(String, Option<u64>)>,
    asked: bool,
    waiting: Option<Result<Option<WaitingView>, String>>,
    file: Option<OpenedFile>,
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

    /// A change in a file: one the owner sent to approve, or one a partner
    /// approved and sent back, to send to the phone.
    pub fn load_file(&mut self, store: &KeyStore, path: &Path) -> Option<Banner> {
        let fail = |text: String| Some(Banner { good: false, text });
        let bytes = match files::read(path) {
            Ok(b) => b,
            Err(e) => return fail(e.to_string()),
        };
        if let Err(e) = Envelope::decode(&bytes) {
            return fail(format!(
                "{} is not a QuitLock change this app can read: {e}",
                path.display()
            ));
        }
        let local = keys::local_keys(store).unwrap_or_default();
        let now = files::now_ms().unwrap_or(0);
        let summary = match inspect::summarise(&bytes, &local, now) {
            Ok(s) => s,
            Err(e) => return fail(e),
        };
        let approved_name = path
            .file_stem()
            .map(|s| format!("{}-approved.qlb", s.to_string_lossy()))
            .unwrap_or_else(|| "approved.qlb".into());
        self.file = Some(OpenedFile {
            path: path.display().to_string(),
            approved_name,
            unsendable: jobs::split_file(&bytes).err().map(|e| e.to_string()),
            device_id: hex::encode(summary.payload.device_id),
            expired: summary.expired,
            wrong_apk: summary.apk_matches == Some(false),
            needs_partner: summary.needs_partner,
            signer_ids: summary.signer_ids,
            summary: summary.text,
            chosen: 0,
            bytes,
        });
        None
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, shared: &Shared) -> Vec<Intent> {
        let mut intents = Vec::new();
        theme::page(ui, |ui| {
            theme::page_header(ui, "Approvals", |_| {});
            self.on_phone(ui, shared, &mut intents);
            self.file_card(ui, shared, &mut intents);
        });
        intents
    }

    fn on_phone(&mut self, ui: &mut egui::Ui, shared: &Shared, intents: &mut Vec<Intent>) {
        let p = theme::palette(ui.ctx());
        let waiting = shared
            .snap
            .and_then(|s| Some((s, s.status.waiting.as_ref()?)));
        let Some((snap, waiting)) = waiting else {
            theme::island(ui, |ui| {
                theme::title(ui, "Waiting on the phone");
                if shared.snap.is_none() {
                    theme::prose(ui, "Connect to the phone to see what waits for approval.");
                } else {
                    theme::muted(ui, "Nothing is waiting for approval.");
                }
            });
            return;
        };
        theme::island(ui, |ui| {
            theme::icon_line(ui, Icon::Hourglass, "Waiting on the phone", p.waiting.text);
            ui.horizontal_wrapped(|ui| {
                theme::title(ui, &capital(waiting_kind_text(&waiting.kind)));
                if let Some(expires) = waiting.expires {
                    theme::muted(ui, format!("Expires {}", inspect::format_time(expires)));
                }
            });
            theme::approvals(ui, &tally(waiting, &snap.status.partner_keys));
            if !self.asked && shared.connected() && !shared.busy {
                self.asked = true;
                intents.push(Intent::ReadWaiting);
            }
            match &self.waiting {
                None => {
                    ui.horizontal(|ui| {
                        theme::spinner(ui);
                        theme::muted(ui, "Reading the change…");
                    });
                }
                Some(Err(why)) => {
                    ui.label(
                        RichText::new(format!("Could not read it: {why}")).color(p.loosening.text),
                    );
                    if theme::secondary(ui, "Try again", shared.connected() && !shared.busy) {
                        self.waiting = None;
                        self.asked = false;
                    }
                }
                Some(Ok(None)) => theme::muted(ui, "Nothing is waiting any more."),
                Some(Ok(Some(view))) => {
                    ui.add_space(6.0);
                    summary(ui, &view.summary);
                    ui.add_space(6.0);
                    let partner_keys = &snap.status.partner_keys;
                    // Partner keys on this computer that have not signed it yet.
                    let signed: Vec<[u8; 32]> = Envelope::decode(&view.bytes)
                        .map(|(e, _)| e.signatures.iter().map(|s| s.key_id).collect())
                        .unwrap_or_default();
                    let mine: Vec<&Entry> = shared
                        .keys
                        .iter()
                        .filter(|e| {
                            partner_keys.contains(&e.public_key)
                                && !signed.contains(&quitlock_core::bundle::key_id(&e.public_key))
                        })
                        .collect();
                    let needs_partner = view.needs.iter().any(|r| r == "partner");
                    let needs_owner = view.needs.iter().any(|r| r == "owner");
                    if needs_partner {
                        if mine.is_empty() {
                            theme::prose(ui, "The partners approve it in one of these ways:");
                            if snap.status.partner_lock.is_some() {
                                theme::prose(
                                    ui,
                                    "•  On the phone: tap Approve as the partner and type their phone PIN or password.",
                                );
                            }
                            if !partner_keys.is_empty() {
                                theme::prose(
                                    ui,
                                    "•  In person: plug the phone into their computer and approve it there.",
                                );
                                theme::prose(
                                    ui,
                                    "•  Remotely: send them the change as a file (offered when you send it). They approve it in Approvals on their computer and send it back; you send it from here.",
                                );
                            }
                        }
                        for entry in mine {
                            if theme::primary(
                                ui,
                                &format!("Approve as a partner, with '{}'", entry.name),
                                !shared.busy,
                            ) {
                                intents.push(Intent::Unlock {
                                    keys: vec![entry.clone()],
                                    title: "Approve as a partner".into(),
                                    explain: "Approving adds your signature. Unless the phone's rule lets enough approvals apply it at once, it still waits out the phone's delay and can be cancelled on the phone.".into(),
                                    then: Then::Approve(view.bytes.clone()),
                                });
                            }
                        }
                    }
                    if needs_owner {
                        theme::prose(
                            ui,
                            "You: on the phone, tap Approve as the owner and type your phone PIN or password.",
                        );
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

    /// A change in a file, and what can be done with it here: approve it
    /// with a key that has not yet, send it to the phone, or both.
    fn file_card(&mut self, ui: &mut egui::Ui, shared: &Shared, intents: &mut Vec<Intent>) {
        let p = theme::palette(ui.ctx());
        theme::island(ui, |ui| {
            theme::title(ui, "A change in a file");
            theme::muted(
                ui,
                "A .qlb file: for a partner far away, a change the owner sent you to approve and send back; for the owner, one your partner approved and sent back, to send to the phone.",
            );
            if theme::secondary(ui, "Open a change file…", true) {
                intents.push(Intent::Open(Opening::Bundle));
            }
            let Some(file) = &mut self.file else {
                return;
            };
            ui.add_space(6.0);
            theme::muted(ui, &file.path);
            summary(ui, &file.summary);
            if file.expired {
                ui.label(
                    RichText::new(
                        "This has expired, and the phone would refuse it. Make it again.",
                    )
                    .color(p.loosening.text),
                );
            }
            if file.wrong_apk {
                ui.label(
                    RichText::new("The APK in this file is not the one that was signed: do not approve it or send it.")
                        .color(p.loosening.text),
                );
            }
            ui.add_space(4.0);
            if file.signer_ids.is_empty() && !shared.keys.is_empty() {
                theme::muted(
                    ui,
                    "It carries no signature yet, so there is nothing to approve: the owner signs a change before sending it to a partner.",
                );
            }
            let approve = approvable(file, shared.keys);
            if !approve.is_empty() && !file.expired && !file.wrong_apk {
                approve_section(ui, file, &approve, intents);
            }
            let close = send_section(ui, file, shared, intents);
            if close {
                self.file = None;
            }
        });
    }
}

/// The keys on this computer that could add their approval to `file`.
/// Unsigned, it is nobody's change yet: the owner signs first.
fn approvable<'a>(file: &OpenedFile, keys: &'a [Entry]) -> Vec<&'a Entry> {
    if file.signer_ids.is_empty() {
        return Vec::new();
    }
    let approval = phone::summarise_for_approval(&file.bytes, Vec::new(), &[]).ok();
    keys.iter()
        .filter(|key| {
            !file
                .signer_ids
                .contains(&quitlock_core::bundle::key_id(&key.public_key))
        })
        .filter(|key| {
            approval
                .as_ref()
                .is_some_and(|s| phone::approval_refusal(s, key).is_none())
        })
        .collect()
}

fn approve_section(
    ui: &mut egui::Ui,
    file: &mut OpenedFile,
    keys: &[&Entry],
    intents: &mut Vec<Intent>,
) {
    if !file.needs_partner {
        theme::muted(
            ui,
            "This change does not need a partner's approval: the owner's alone is enough. Approving it does no harm.",
        );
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
    if theme::primary(ui, &format!("Approve with '{}'", key.name), true) {
        intents.push(Intent::Unlock {
            keys: vec![key.clone()],
            title: "Approve this file".into(),
            explain: "Your signature is added to the file; save it and send it back to the owner, who sends it to the phone.".into(),
            then: Then::SignFile(file.bytes.clone(), file.approved_name.clone()),
        });
    }
    ui.add_space(4.0);
}

/// Sending `file` to the connected phone, when it could take it; and the
/// card's Close. Returns whether Close was pressed.
fn send_section(
    ui: &mut egui::Ui,
    file: &OpenedFile,
    shared: &Shared,
    intents: &mut Vec<Intent>,
) -> bool {
    let p = theme::palette(ui.ctx());
    let phone = shared.snap.map(|s| s.hello.device_id.as_str());
    let why_not = if file.wrong_apk {
        Some("Not to send: the APK is not the one that was signed.".to_string())
    } else if let Some(why) = &file.unsendable {
        Some(format!("The phone could not take it as it is: {why}"))
    } else if phone.is_some_and(|id| id != file.device_id) {
        Some("It was made for a different phone from the one connected.".into())
    } else {
        None
    };
    if let Some(why) = &why_not {
        ui.label(RichText::new(why).color(p.loosening.text));
    }
    let mut close = false;
    ui.horizontal(|ui| {
        if why_not.is_none()
            && phone.is_some()
            && theme::primary(
                ui,
                "Send it to the phone",
                shared.connected() && !shared.busy && !file.expired,
            )
        {
            intents.push(Intent::SendFile(file.bytes.clone()));
        }
        close = theme::secondary(ui, "Close", true);
    });
    if why_not.is_none() && phone.is_none() {
        theme::muted(ui, "To send it to the phone, connect to it.");
    }
    close
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

/// A bundle's description, as the library writes it. Its marks for a
/// valid and an invalid signature are in none of the fonts here, so they
/// are swapped for ones that are.
fn summary(ui: &mut egui::Ui, text: &str) {
    let text = text.replace('✓', "✔").replace('✗', "×");
    theme::well(ui, |ui| {
        ui.label(RichText::new(text.trim_end()).monospace());
    });
}
