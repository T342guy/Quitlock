//! The People page: the keys on this computer, the partner (joining as
//! one, in person or from an invite; inviting one, accepting one, removing
//! one), the phone's owner keys, and a forgotten phone PIN or password
//! (docs/src/design/authorisation.md).

use std::path::Path;

use eframe::egui::{self, RichText, ScrollArea};
use quitlock_core::bundle::{BundleType, ParsedPayload};
use quitlock_core::cjson::Value;
use quitlock_core::files;
use quitlock_core::inspect::{self, fingerprint};
use quitlock_core::invite::Invite;
use quitlock_core::keys::{self, Signer};
use quitlock_core::keystore::{Entry, KeyStore};
use quitlock_core::phone;
use quitlock_core::rule::Rule;

use crate::app::{Banner, Intent, Opening, Shared, Then};
use crate::dialogs::Choice;
use crate::jobs::Deliver;
use crate::keymaker::KeyMaker;
use crate::theme;

/// Choosing a key to act with: one on this computer, or a new one.
struct KeyPick {
    /// An index into the keys offered; their count means a new key.
    choice: usize,
    maker: KeyMaker,
}

enum Picked {
    /// A key on this computer: unlock it next.
    Existing(Entry),
    /// A key just made, still unlocked.
    Made(Box<Signer>),
}

impl KeyPick {
    fn new(store: &KeyStore, name: &str) -> KeyPick {
        KeyPick {
            choice: 0,
            maker: KeyMaker::new(store, false, name),
        }
    }

    fn ui(
        &mut self,
        ui: &mut egui::Ui,
        offered: &[Entry],
        action: &str,
        enabled: bool,
    ) -> Option<Picked> {
        if self.maker.started() {
            return self.maker.ui(ui, action).map(|s| Picked::Made(Box::new(s)));
        }
        if self.choice > offered.len() {
            self.choice = 0;
        }
        for (i, entry) in offered.iter().enumerate() {
            ui.radio_value(
                &mut self.choice,
                i,
                format!("Use my key {}", keys::label(entry)),
            );
        }
        ui.radio_value(&mut self.choice, offered.len(), "Make a new key");
        ui.add_space(6.0);
        if self.choice == offered.len() {
            ui.add_enabled_ui(enabled, |ui| self.maker.ui(ui, action))
                .inner
                .map(|s| Picked::Made(Box::new(s)))
        } else if theme::primary(ui, action, enabled) {
            Some(Picked::Existing(offered[self.choice].clone()))
        } else {
            None
        }
    }
}

/// A reply from a partner far away, opened by the owner.
struct Reply {
    path: String,
    bytes: Vec<u8>,
    partner: [u8; 32],
    payload: ParsedPayload,
    /// The owner says their partner read out this very fingerprint.
    compared: bool,
}

/// An invite from an owner, opened by a partner far away.
struct OpenedInvite {
    path: String,
    invite: Invite,
}

/// Asking "are you sure?" before signing one of these.
#[derive(Clone)]
enum Confirm {
    /// A partner key, or the one partner with only a phone PIN or password.
    RemovePartner(Option<[u8; 32]>),
    SetRule(Rule),
    AddOwner(Entry),
    RemoveOwner([u8; 32]),
    AllowSecret(&'static str),
}

pub struct Page {
    store: KeyStore,
    /// Making or restoring a key, from the keys card.
    maker: Option<KeyMaker>,
    made: Option<String>,
    join: KeyPick,
    invite: Option<OpenedInvite>,
    invite_pick: KeyPick,
    reply: Option<Reply>,
    confirm: Option<Confirm>,
    add_owner: usize,
    /// The rule being edited, until sent.
    pub(crate) rule_edit: Option<Rule>,
}

impl Page {
    pub fn new(store: &KeyStore) -> Page {
        Page {
            store: KeyStore::at(store.dir()),
            maker: None,
            made: None,
            join: KeyPick::new(store, "partner"),
            invite: None,
            invite_pick: KeyPick::new(store, "partner"),
            reply: None,
            confirm: None,
            add_owner: 0,
            rule_edit: None,
        }
    }

    /// Something went to the phone (or a reply was written): start afresh.
    pub fn sent(&mut self) {
        self.join = KeyPick::new(&self.store, "partner");
        self.invite_pick = KeyPick::new(&self.store, "partner");
        self.invite = None;
        self.reply = None;
    }

    pub fn invite_opened(&mut self, path: &Path) -> Option<Banner> {
        let fail = |text: String| Some(Banner { good: false, text });
        let bytes = match files::read(path) {
            Ok(b) => b,
            Err(e) => return fail(e.to_string()),
        };
        let invite = match Invite::parse(&bytes) {
            Ok(i) => i,
            Err(e) => return fail(format!("{} is not an invite: {e}", path.display())),
        };
        if files::now_ms().unwrap_or(0) >= invite.expires {
            return fail("This invite has expired; ask the owner for a new one.".into());
        }
        self.invite = Some(OpenedInvite {
            path: path.display().to_string(),
            invite,
        });
        None
    }

    pub fn reply_opened(&mut self, path: &Path) -> Option<Banner> {
        let fail = |text: String| Some(Banner { good: false, text });
        let bytes = match files::read(path) {
            Ok(b) => b,
            Err(e) => return fail(e.to_string()),
        };
        let (partner, payload) = match phone::check_reply(&bytes) {
            Ok(r) => r,
            Err(e) => return fail(format!("{}: {e}", path.display())),
        };
        if files::now_ms().unwrap_or(0) >= payload.expires {
            return fail("This reply has expired; ask your partner to join again.".into());
        }
        self.reply = Some(Reply {
            path: path.display().to_string(),
            bytes,
            partner,
            payload,
            compared: false,
        });
        None
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, shared: &Shared) -> Vec<Intent> {
        let mut intents = Vec::new();
        ui.heading("People");
        ui.add_space(6.0);
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(860.0);
                self.keys_card(ui, shared, &mut intents);
                ui.add_space(14.0);
                self.partner_card(ui, shared, &mut intents);
                if shared.snap.is_some_and(|s| s.status.partnered()) {
                    ui.add_space(14.0);
                    self.rule_card(ui, shared);
                }
                let connected_owner = shared.connected() && !shared.owner_keys_here().is_empty();
                if connected_owner {
                    ui.add_space(14.0);
                    self.owner_keys_card(ui, shared);
                }
                if shared.connected() && (connected_owner || !shared.partner_keys_here().is_empty())
                {
                    ui.add_space(14.0);
                    self.secret_card(ui, shared);
                }
            });
        self.confirm_dialog(ui, shared, &mut intents);
        intents
    }

    // --- Keys on this computer ---------------------------------------------

    fn keys_card(&mut self, ui: &mut egui::Ui, shared: &Shared, intents: &mut Vec<Intent>) {
        let p = theme::palette(ui.ctx());
        theme::card(ui, |ui| {
            theme::title(ui, "Keys on this computer");
            theme::muted(
                ui,
                "Each key is locked by its own PIN or password. A key signs for a phone only if the phone has it as an owner or partner key.",
            );
            ui.add_space(6.0);
            if let Some(maker) = &mut self.maker {
                let action = if maker.restoring() {
                    "Restore the key"
                } else {
                    "Make the key"
                };
                if let Some(signer) = maker.ui(ui, action) {
                    self.made = Some(format!(
                        "Made the key '{}' ({}).",
                        signer.entry.name,
                        fingerprint(&signer.entry.public_key)
                    ));
                    self.maker = None;
                    intents.push(Intent::KeysChanged);
                    return;
                }
                if !maker.started() && theme::secondary(ui, "Cancel", true) {
                    self.maker = None;
                }
                return;
            }
            if let Some(made) = &self.made {
                ui.label(RichText::new(format!("✔ {made}")).color(p.armed));
            }
            if shared.keys.is_empty() {
                theme::muted(ui, "No keys yet.");
            }
            for entry in shared.keys {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&entry.name).strong());
                    ui.label(RichText::new(fingerprint(&entry.public_key)).monospace());
                    if let Some((role, good)) = role_of(shared, entry) {
                        if good {
                            theme::pill(ui, role, p.armed, p.armed_soft);
                        } else {
                            theme::pill(ui, role, p.idle, p.outline);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button("Save a copy…")
                            .on_hover_text("The key's encrypted file, still locked by its PIN or password: a backup, or for another computer.")
                            .clicked()
                        {
                            intents.push(Intent::ExportKey(entry.clone()));
                        }
                        if ui.button("Recovery phrase…").clicked() {
                            intents.push(Intent::Unlock {
                                keys: vec![entry.clone()],
                                title: "Show the recovery phrase".into(),
                                explain: "The 24 words rebuild this key on any computer. Make sure nobody can see your screen.".into(),
                                then: Then::ShowPhrase,
                            });
                        }
                    });
                });
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if theme::secondary(ui, "Make a key", true) {
                    self.made = None;
                    self.maker = Some(KeyMaker::new(&self.store, false, "my-key"));
                }
                if theme::secondary(ui, "Restore from a recovery phrase", true) {
                    self.made = None;
                    self.maker = Some(KeyMaker::new(&self.store, true, "my-key"));
                }
                if theme::secondary(ui, "Import a key file…", true) {
                    intents.push(Intent::Open(Opening::KeyFile));
                }
            });
            theme::muted(ui, format!("Kept in {}", self.store.dir().display()));
        });
    }

    // --- The partner -------------------------------------------------------

    fn partner_card(&mut self, ui: &mut egui::Ui, shared: &Shared, intents: &mut Vec<Intent>) {
        let p = theme::palette(ui.ctx());
        let mine = shared.owner_keys_here();
        theme::card(ui, |ui| {
            theme::title(ui, "Partners");
            theme::muted(
                ui,
                "A partner is someone else who must approve changes that loosen protection: one person, or up to 10 (a group's leaders, say). Each uses a key of their own, on their own computer or USB stick; a single partner may use a phone PIN or password instead.",
            );
            ui.add_space(6.0);
            let Some(snap) = shared.snap else {
                ui.label("To add a partner to your phone, or to join a phone in person, connect to it first.");
                self.invite_section(ui, shared, intents);
                return;
            };
            let s = &snap.status;
            if !s.has_keys() {
                ui.label("The phone is not set up yet: it has no owner key.");
                self.invite_section(ui, shared, intents);
                return;
            }
            // Ready for a partner key; or a partner with only a phone PIN or
            // password, who may add a key of their own.
            let wants_key =
                snap.hello.partner_ready || (s.partner_keys.is_empty() && s.partner_lock.is_some());
            let can_remove = !mine.is_empty() && shared.connected() && !shared.busy;
            for (i, partner) in s.partner_keys.iter().enumerate() {
                ui.horizontal(|ui| {
                    theme::field(
                        ui,
                        if i == 0 { "Partner keys" } else { "" },
                        whose(shared, partner),
                    );
                    if !mine.is_empty()
                        && ui
                            .add_enabled(can_remove, egui::Button::new("Remove…").small())
                            .clicked()
                    {
                        self.confirm = Some(Confirm::RemovePartner(Some(*partner)));
                    }
                });
            }
            if !shared.partner_keys_here().is_empty() {
                ui.label(RichText::new("You are a partner on this phone. Changes waiting for you show under Approvals.").color(p.armed));
            }
            if s.partnered() && s.partner_keys.is_empty() {
                theme::field(ui, "Partner", "a phone PIN or password, no key");
            }
            if wants_key {
                ui.add_space(6.0);
                theme::notice(ui, p.accent, p.accent.gamma_multiply(0.12), |ui| {
                    ui.label(
                        RichText::new("Join as the partner, in person")
                            .color(p.accent)
                            .strong(),
                    );
                    if snap.hello.partner_ready {
                        ui.label("The phone is waiting for a partner key, for 10 minutes after the owner tapped Add a partner.");
                    } else {
                        ui.label("The partner has a phone PIN or password and can add a key: approve it on the phone with that PIN or password after joining.");
                    }
                    if !mine.is_empty() {
                        ui.label(RichText::new("This computer holds the owner's key. A partner's key belongs on the partner's own computer: plug the phone into theirs and join there. Join here only if this computer is the partner's too.").color(p.unarmed));
                    }
                    let offered: Vec<Entry> = shared
                        .keys
                        .iter()
                        .filter(|e| !s.owner_keys.contains(&e.public_key))
                        .cloned()
                        .collect();
                    let ready = shared.connected() && !shared.busy;
                    match self.join.ui(ui, &offered, "Join as the partner", ready) {
                        Some(Picked::Existing(entry)) => intents.push(Intent::Unlock {
                            keys: vec![entry],
                            title: "Join as the partner".into(),
                            explain: "Your key signs its own enrolment, which proves to the phone that you hold it.".into(),
                            then: Then::JoinInPerson,
                        }),
                        Some(Picked::Made(signer)) => {
                            intents.push(Intent::KeysChanged);
                            intents.push(Intent::Signed {
                                signer,
                                then: Then::JoinInPerson,
                            });
                        }
                        None => {}
                    }
                });
            }
            let another = phone::another_partner_refusal(s);
            if s.partnered() && s.partner_keys.is_empty() && !mine.is_empty() {
                ui.add_space(6.0);
                if theme::secondary(ui, "Remove the partner…", can_remove) {
                    self.confirm = Some(Confirm::RemovePartner(None));
                }
            }
            if s.partnered()
                && !mine.is_empty()
                && let Some(why) = another
            {
                ui.add_space(4.0);
                theme::muted(ui, format!("Another partner cannot join now: {why}"));
            }
            if !mine.is_empty()
                && !snap.hello.partner_ready
                && (!s.partnered() || another.is_none())
            {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(if s.partnered() {
                        "Add another partner"
                    } else {
                        "Add a partner"
                    })
                    .strong(),
                );
                ui.label("•  In person: on the phone, tap Add a partner, then With your partner's computer, in person. Your partner plugs the phone into their computer and joins in QuitLock's People page there.");
                ui.label("•  Far away: write an invite and send it to them. They join from it and send you back a reply, which you accept here.");
                if s.partnered() {
                    ui.label("•  Your partners approve the new one too, as the phone's rule says, and then it waits out the phone's delay.");
                }
                ui.horizontal(|ui| {
                    if theme::secondary(ui, "Write an invite…", shared.connected() && !shared.busy)
                    {
                        intents.push(Intent::Invite(mine[0].public_key));
                    }
                    if theme::secondary(ui, "Open their reply…", true) {
                        intents.push(Intent::Open(Opening::PartnerReply));
                    }
                });
                self.reply_section(ui, shared, snap, &mine, intents);
            } else if mine.is_empty() && !wants_key {
                ui.label("To be this phone's partner in person, its owner first taps Add a partner on it.");
            }
            if mine.is_empty() {
                self.invite_section(ui, shared, intents);
            }
        });
    }

    // --- The partners' rule ----------------------------------------------------

    fn rule_card(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        let Some(snap) = shared.snap else {
            return;
        };
        let s = &snap.status;
        let Some(current) = s.rule_in_force() else {
            return;
        };
        let p = theme::palette(ui.ctx());
        let partners = (s.partner_keys.len() as u64).max(1);
        let delay = snap
            .config
            .as_ref()
            .map(|c| c.delay_text())
            .unwrap_or_else(|| "out the delay".into());
        theme::card(ui, |ui| {
            theme::title(ui, "What your partners decide");
            for line in current.describe(Some(partners), &delay) {
                ui.label(line);
            }
            if current.tighten == 0 {
                theme::muted(ui, "Only you can add protection.");
            }
            let mine = shared.owner_keys_here();
            if mine.is_empty() || partners < 2 && s.partner_keys.is_empty() {
                return;
            }
            ui.add_space(6.0);
            let Some(edit) = &mut self.rule_edit else {
                if theme::secondary(ui, "Change this…", shared.connected() && !shared.busy) {
                    self.rule_edit = Some(current);
                }
                return;
            };
            egui::Grid::new("rule-edit")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Partners who, with you, can loosen protection (then the delay)");
                    ui.add(egui::DragValue::new(&mut edit.delayed).range(1..=partners));
                    ui.end_row();
                    ui.label("Partners who, with you, make it apply at once (0: never)");
                    ui.add(egui::DragValue::new(&mut edit.at_once).range(0..=partners));
                    ui.end_row();
                    ui.label("Partners who can add protection without you (0: none)");
                    ui.add(egui::DragValue::new(&mut edit.tighten).range(0..=partners));
                    ui.end_row();
                });
            // At once can never take fewer partners than the delay does.
            if edit.at_once > 0 && edit.at_once < edit.delayed {
                edit.at_once = edit.delayed;
            }
            let proposed = *edit;
            ui.add_space(4.0);
            for line in proposed.describe(Some(partners), &delay) {
                ui.label(RichText::new(line).color(p.accent));
            }
            let same = proposed == current;
            let stricter = current.is_tightening_to(&proposed);
            if !same {
                theme::muted(
                    ui,
                    if stricter {
                        "This asks no less of your partners, so it applies at once with your key alone."
                    } else {
                        "This asks less of your partners, so they approve it as the present rule says, and it always waits out the delay, however many approve."
                    },
                );
            }
            let mut close = false;
            ui.horizontal(|ui| {
                if theme::primary(
                    ui,
                    "Send the new rule…",
                    !same && shared.connected() && !shared.busy,
                ) {
                    self.confirm = Some(Confirm::SetRule(proposed));
                }
                close = theme::secondary(ui, "Cancel", true);
            });
            if close {
                self.rule_edit = None;
            }
        });
    }

    /// A partner far away: an invite opened, and the reply to write.
    fn invite_section(&mut self, ui: &mut egui::Ui, shared: &Shared, intents: &mut Vec<Intent>) {
        let p = theme::palette(ui.ctx());
        ui.add_space(6.0);
        let Some(opened) = &self.invite else {
            ui.horizontal(|ui| {
                ui.label("Far away from the phone?");
                if theme::secondary(ui, "Join from an invite…", true) {
                    intents.push(Intent::Open(Opening::Invite));
                }
            });
            return;
        };
        let invite = opened.invite.clone();
        theme::notice(ui, p.accent, p.accent.gamma_multiply(0.12), |ui| {
            ui.label(
                RichText::new("Join from an invite")
                    .color(p.accent)
                    .strong(),
            );
            theme::muted(ui, &opened.path);
            theme::field(ui, "For phone", hex_id(&invite.device_id));
            for (i, owner) in invite.owner_fingerprints().into_iter().enumerate() {
                theme::field(
                    ui,
                    if i == 0 { "Owner key" } else { "" },
                    RichText::new(owner).monospace(),
                );
            }
            theme::field(ui, "Expires", inspect::format_time(invite.expires));
            ui.label("Being the partner means a change that loosens the owner's protection needs your approval too. Removing you later needs both of you and waits out the phone's delay.");
            ui.add_space(4.0);
            let offered: Vec<Entry> = shared
                .keys
                .iter()
                .filter(|e| !invite.owner_keys.contains(&e.public_key))
                .cloned()
                .collect();
            match self.invite_pick.ui(ui, &offered, "Write my reply", true) {
                Some(Picked::Existing(entry)) => intents.push(Intent::Unlock {
                    keys: vec![entry],
                    title: "Write your reply".into(),
                    explain:
                        "Your key signs the reply, which proves to the phone that you hold it."
                            .into(),
                    then: Then::JoinFromInvite(Box::new(invite.clone())),
                }),
                Some(Picked::Made(signer)) => {
                    intents.push(Intent::KeysChanged);
                    intents.push(Intent::Signed {
                        signer,
                        then: Then::JoinFromInvite(Box::new(invite.clone())),
                    });
                }
                None => {}
            }
            theme::muted(
                ui,
                "You cannot see the phone from here: only comparing fingerprints with the owner, over a call or in person, proves it is really their phone.",
            );
        });
        if !self.invite_pick.maker.started() && theme::secondary(ui, "Close the invite", true) {
            self.invite = None;
        }
    }

    /// The owner: a partner's reply opened, to compare and accept.
    fn reply_section(
        &mut self,
        ui: &mut egui::Ui,
        shared: &Shared,
        snap: &quitlock_core::watch::Snapshot,
        mine: &[Entry],
        intents: &mut Vec<Intent>,
    ) {
        let p = theme::palette(ui.ctx());
        let Some(reply) = &mut self.reply else {
            return;
        };
        let mut close = false;
        ui.add_space(6.0);
        theme::notice(ui, p.accent, p.accent.gamma_multiply(0.12), |ui| {
            ui.label(
                RichText::new("Your partner's reply")
                    .color(p.accent)
                    .strong(),
            );
            theme::muted(ui, &reply.path);
            let this_phone = hex_id(&reply.payload.device_id) == snap.hello.device_id;
            if !this_phone {
                ui.label(
                    RichText::new("This reply was made for a different phone.").color(p.danger),
                );
            }
            ui.label("Their key's fingerprint:");
            ui.label(
                RichText::new(fingerprint(&reply.partner))
                    .monospace()
                    .size(20.0)
                    .strong(),
            );
            ui.label("From then on, every change that loosens protection, every app update, owner key change and exit needs your partner's approval as well as yours.");
            ui.checkbox(
                &mut reply.compared,
                "My partner read this exact fingerprint out to me",
            );
            ui.horizontal(|ui| {
                let ready = reply.compared && this_phone && shared.connected() && !shared.busy;
                if theme::primary(ui, "Enrol them as the partner", ready) {
                    intents.push(Intent::Unlock {
                        keys: mine.to_vec(),
                        title: "Enrol the partner".into(),
                        explain: "Your key signs your partner's enrolment.".into(),
                        then: Then::AcceptPartner(reply.bytes.clone()),
                    });
                }
                close = theme::secondary(ui, "Close", true);
            });
        });
        if close {
            self.reply = None;
        }
    }

    // --- Owner keys and phone secrets ---------------------------------------

    fn owner_keys_card(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        let Some(snap) = shared.snap else { return };
        let s = &snap.status;
        theme::card(ui, |ui| {
            theme::title(ui, "Owner keys");
            theme::muted(
                ui,
                "Every owner key can sign anything for the phone. A second one, on another computer, is a backup; removing one waits out the delay on an armed phone.",
            );
            for key in &s.owner_keys {
                ui.horizontal(|ui| {
                    ui.label(whose(shared, key));
                    if s.owner_keys.len() > 1 && ui.button("Remove…").clicked() {
                        self.confirm = Some(Confirm::RemoveOwner(*key));
                    }
                });
            }
            let offered: Vec<&Entry> = shared
                .keys
                .iter()
                .filter(|e| {
                    !s.owner_keys.contains(&e.public_key) && !s.partner_keys.contains(&e.public_key)
                })
                .collect();
            if offered.is_empty() {
                theme::muted(
                    ui,
                    "To add another owner key, make or import it above first.",
                );
                return;
            }
            if self.add_owner >= offered.len() {
                self.add_owner = 0;
            }
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("add-owner")
                    .selected_text(keys::label(offered[self.add_owner]))
                    .show_ui(ui, |ui| {
                        for (i, entry) in offered.iter().enumerate() {
                            ui.selectable_value(&mut self.add_owner, i, keys::label(entry));
                        }
                    });
                if ui
                    .add_enabled(!shared.busy, egui::Button::new("Add as an owner key…"))
                    .clicked()
                {
                    self.confirm = Some(Confirm::AddOwner(offered[self.add_owner].clone()));
                }
            });
        });
    }

    fn secret_card(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        let p = theme::palette(ui.ctx());
        theme::card(ui, |ui| {
            theme::title(ui, "A forgotten phone PIN or password");
            ui.label("A key can clear its person's phone PIN or password, so a new one can be set on the phone, under People, within 10 minutes.");
            ui.label(RichText::new("Whoever holds the phone in those 10 minutes could set it: do this only while you are with the phone.").color(p.unarmed));
            ui.horizontal(|ui| {
                if !shared.owner_keys_here().is_empty()
                    && theme::secondary(ui, "Clear the owner's…", !shared.busy)
                {
                    self.confirm = Some(Confirm::AllowSecret("owner"));
                }
                if !shared.partner_keys_here().is_empty()
                    && theme::secondary(ui, "Clear the partner's…", !shared.busy)
                {
                    self.confirm = Some(Confirm::AllowSecret("partner"));
                }
            });
        });
    }

    fn confirm_dialog(&mut self, ui: &mut egui::Ui, shared: &Shared, intents: &mut Vec<Intent>) {
        let Some(confirm) = self.confirm.clone() else {
            return;
        };
        let Some(snap) = shared.snap else {
            self.confirm = None;
            return;
        };
        let s = &snap.status;
        let delay = snap
            .config
            .as_ref()
            .map(|c| c.delay_text())
            .unwrap_or_else(|| "its delay".into());
        let waits = if s.armed() {
            format!(
                " It waits out the phone's delay ({delay}) and can be cancelled on the phone until then."
            )
        } else {
            String::new()
        };
        let partner_too = if s.partner_keys.len() > 1 {
            " Your partners must approve it too, as the phone's rule says."
        } else if s.partnered() {
            " Your partner must approve it too."
        } else {
            ""
        };
        // Enough partners could let it apply at once, if they sign before it is sent.
        let at_once = s.armed() && matches!(s.rule_in_force(), Some(r) if r.at_once > 0);
        let at_once_text = if at_once {
            " With enough of your partners' signatures it applies at once instead: save it for them to sign first."
        } else {
            ""
        };
        let owners = shared.owner_keys_here();
        let (title, text, yes, keys, deliver) = match &confirm {
            Confirm::RemovePartner(key) if s.partner_keys.len() > 1 => (
                "Remove this partner?",
                format!(
                    "This removes the partner key {}. The other partners stay; if the phone's rule asks for more partners than are left, it is brought down to them. Your partners approve it as the rule says.{waits}{at_once_text}",
                    key.as_ref().map(fingerprint).unwrap_or_default()
                ),
                "Remove the partner",
                owners,
                Deliver {
                    bundle_type: BundleType::PartnerRemove,
                    body: match key {
                        Some(key) => Value::object([("public_key", Value::string(hex_id(key)))]),
                        None => Value::object::<String>([]),
                    },
                    needs_partner: true,
                    save: false,
                },
            ),
            Confirm::RemovePartner(_) => (
                "Remove the partner?",
                format!(
                    "This removes the partner's key and phone PIN or password, and returns the phone to solo mode, where you alone approve every change. It needs your partner's approval.{waits}{at_once_text}"
                ),
                "Remove the partner",
                owners,
                Deliver {
                    bundle_type: BundleType::PartnerRemove,
                    body: Value::object::<String>([]),
                    needs_partner: true,
                    save: false,
                },
            ),
            Confirm::SetRule(rule) => {
                let stricter = s.rule_in_force().is_some_and(|c| c.is_tightening_to(rule));
                (
                    "Change what your partners decide?",
                    if stricter {
                        "The new rule asks no less of your partners, so it applies as soon as the phone checks your signature.".to_string()
                    } else {
                        format!(
                            "The new rule asks less of your partners, so they approve it as the present rule says, and it always waits out the delay.{waits}"
                        )
                    },
                    "Send the new rule",
                    owners,
                    Deliver {
                        bundle_type: BundleType::Rule,
                        body: Value::object([("rule", rule.to_value())]),
                        needs_partner: !stricter,
                        save: false,
                    },
                )
            }
            Confirm::AddOwner(entry) => (
                "Add an owner key?",
                format!(
                    "The key '{}' ({}) can then sign anything your key can.{}{partner_too}",
                    entry.name,
                    fingerprint(&entry.public_key),
                    if s.armed() {
                        format!(
                            " That counts as loosening, so it waits out the phone's delay ({delay})."
                        )
                    } else {
                        String::new()
                    }
                ),
                "Add it",
                owners,
                Deliver {
                    bundle_type: BundleType::KeyAdd,
                    body: phone::key_body(&entry.public_key, "owner"),
                    needs_partner: s.partnered(),
                    save: false,
                },
            ),
            Confirm::RemoveOwner(key) => (
                "Remove this owner key?",
                format!(
                    "The key {} will no longer be able to sign anything for this phone.{waits}{partner_too}{at_once_text}",
                    fingerprint(key)
                ),
                "Remove it",
                owners,
                Deliver {
                    bundle_type: BundleType::KeyRemove,
                    body: phone::key_body(key, "owner"),
                    needs_partner: s.partnered(),
                    save: false,
                },
            ),
            Confirm::AllowSecret(role) => (
                "Clear the phone PIN or password?",
                format!(
                    "The {role}'s phone PIN or password, if there is one, is cleared at once, and for the next 10 minutes a new one can be set on the phone. Be with the phone now."
                ),
                "Clear it",
                if *role == "owner" {
                    owners
                } else {
                    shared.partner_keys_here()
                },
                Deliver {
                    bundle_type: BundleType::PhoneSecretAllow,
                    body: Value::object([("role", Value::string(*role))]),
                    needs_partner: false,
                    save: false,
                },
            ),
        };
        // A weaker rule never applies at once, and clearing a phone secret needs no partner.
        let offer_save = at_once
            && deliver.needs_partner
            && !matches!(confirm, Confirm::SetRule(_) | Confirm::AllowSecret(_));
        let other = offer_save.then_some(crate::dialogs::SAVE_FOR_PARTNERS);
        match crate::dialogs::confirm_or(ui.ctx(), "people-confirm", title, &text, yes, other) {
            Some(choice @ (Choice::Yes | Choice::Other)) => {
                self.confirm = None;
                if matches!(confirm, Confirm::SetRule(_)) {
                    self.rule_edit = None;
                }
                intents.push(Intent::Unlock {
                    keys,
                    title: title.trim_end_matches('?').into(),
                    explain: "Your key signs it; the phone checks the signature.".into(),
                    then: Then::Deliver(Deliver {
                        save: choice == Choice::Other,
                        ..deliver
                    }),
                });
            }
            Some(Choice::No) => self.confirm = None,
            None => {}
        }
    }
}

/// What a key on this computer is on the connected phone, and whether
/// that is good to show (green) or plain.
fn role_of(shared: &Shared, entry: &Entry) -> Option<(&'static str, bool)> {
    let s = &shared.snap?.status;
    Some(if s.owner_keys.contains(&entry.public_key) {
        ("owner key on this phone", true)
    } else if s.partner_keys.contains(&entry.public_key) {
        ("partner key on this phone", true)
    } else {
        ("not on this phone", false)
    })
}

/// A key's fingerprint, and its name if it is on this computer.
fn whose(shared: &Shared, key: &[u8; 32]) -> RichText {
    let p_text = fingerprint(key);
    match shared.keys.iter().find(|e| &e.public_key == key) {
        Some(e) => RichText::new(format!("{p_text}   on this computer as '{}'", e.name)),
        None => RichText::new(p_text),
    }
}

fn hex_id(id: &[u8]) -> String {
    id.iter().map(|b| format!("{b:02x}")).collect()
}
