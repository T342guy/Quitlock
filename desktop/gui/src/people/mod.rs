//! The People page: the keys on this computer, the partner (joining as
//! one, in person or from an invite; inviting one, accepting one, removing
//! one), the phone's owner keys, and a forgotten phone PIN or password
//! (docs/src/design/authorisation.md).

use std::path::Path;

use eframe::egui::{self, RichText};
use quitlock_core::bundle::{BundleType, ParsedPayload, Role};
use quitlock_core::cjson::Value;
use quitlock_core::files;
use quitlock_core::inspect::{self, fingerprint};
use quitlock_core::invite::Invite;
use quitlock_core::keys::{self, Signer};
use quitlock_core::keystore::{Entry, KeyStore};
use quitlock_core::phone;
use quitlock_core::rule::Rule;

use crate::app::{Banner, Intent, Opening, Shared, Then};
use crate::dialogs::{Choice, PhoneHash};
use crate::jobs::Deliver;
use crate::keymaker::KeyMaker;
use crate::theme::{self, Weight};

mod confirm;
mod guide;
mod join;
mod partners;

pub use guide::Guide;
use join::Due;
pub use join::HeldSecret;

/// Choosing a key to act with: one on this computer, or a new one.
struct KeyPick {
    /// An index into the keys offered; their count means a new key.
    choice: usize,
    maker: KeyMaker,
}

enum Picked {
    /// A key on this computer: unlock it next.
    Existing(Entry),
    /// A key just made, still unlocked, and its PIN or password hashed for the phone.
    Made(Box<Signer>, Option<PhoneHash>),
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
            let made = self.maker.ui(ui, action);
            return made.map(|s| Picked::Made(Box::new(s), self.maker.take_phone_secret()));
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
            let made = ui
                .add_enabled_ui(enabled, |ui| self.maker.ui(ui, action))
                .inner;
            made.map(|s| Picked::Made(Box::new(s), self.maker.take_phone_secret()))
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
}

pub struct Page {
    store: KeyStore,
    /// Making or restoring a key, from the keys card.
    maker: Option<KeyMaker>,
    made: Option<String>,
    join: KeyPick,
    /// Joining in person also sends the key's PIN or password as the
    /// partner's phone PIN or password.
    join_pin: bool,
    /// That PIN or password, sealed, until the owner confirms the key.
    held: Option<HeldSecret>,
    /// The key last sent to join in person.
    joined: Option<[u8; 32]>,
    invite: Option<OpenedInvite>,
    invite_pick: KeyPick,
    reply: Option<Reply>,
    confirm: Option<Confirm>,
    add_owner: usize,
    /// The rule being edited, until sent.
    pub(crate) rule_edit: Option<Rule>,
    /// The partner guide showing, and where in it.
    guide: Option<(Guide, guide::Way)>,
}

impl Page {
    pub fn new(store: &KeyStore) -> Page {
        Page {
            store: KeyStore::at(store.dir()),
            maker: None,
            made: None,
            join: KeyPick::new(store, "partner"),
            join_pin: true,
            held: None,
            joined: None,
            invite: None,
            invite_pick: KeyPick::new(store, "partner"),
            reply: None,
            confirm: None,
            add_owner: 0,
            rule_edit: None,
            guide: None,
        }
    }

    /// Something went to the phone (or a reply was written): start afresh.
    pub fn sent(&mut self) {
        self.join = KeyPick::new(&self.store, "partner");
        self.invite_pick = KeyPick::new(&self.store, "partner");
        self.invite = None;
        self.reply = None;
    }

    /// A partner key went to the phone in person; hold their phone PIN or
    /// password, if any, until the key is enrolled.
    pub fn joined(&mut self, key: [u8; 32], held: Option<HeldSecret>) {
        self.joined = Some(key);
        self.held = held;
    }

    /// The held phone PIN or password, once it is time to send it; or why
    /// it was given up. None while it waits, or when nothing is held.
    pub fn take_held(
        &mut self,
        device_id: &str,
        status: &quitlock_core::status::PhoneStatus,
        now: u64,
    ) -> Option<Result<Vec<u8>, &'static str>> {
        match self.held.as_ref()?.due(device_id, status, now) {
            Due::Wait => None,
            Due::Send => self.held.take().map(|held| Ok(held.bytes)),
            Due::Drop(why) => {
                self.held = None;
                Some(Err(why))
            }
        }
    }

    pub fn invite_opened(&mut self, path: &Path) -> Option<Banner> {
        let fail = |text: String| Some(Banner { good: false, text });
        let bytes = match files::read(path) {
            Ok(b) => b,
            Err(e) => return fail(e.to_string()),
        };
        let invite = match Invite::parse(&bytes) {
            Ok(i) => i,
            Err(e) => {
                tracing::warn!(%e, "not an invite");
                return fail(format!("{} is not an invite: {e}", path.display()));
            }
        };
        if files::now_ms().unwrap_or(0) >= invite.expires {
            tracing::info!("invite expired");
            return fail("This invite has expired; ask the owner for a new one.".into());
        }
        tracing::info!(owners = invite.owner_keys.len(), "invite opened");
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
            Err(e) => {
                tracing::warn!(%e, "not a partner's reply");
                return fail(format!("{}: {e}", path.display()));
            }
        };
        if files::now_ms().unwrap_or(0) >= payload.expires {
            tracing::info!("partner's reply expired");
            return fail("This reply has expired; ask your partner to join again.".into());
        }
        tracing::info!("partner's reply opened");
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
        theme::page(ui, |ui| {
            theme::page_header(ui, "People", None, |_| {});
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
            if shared.connected() && (connected_owner || !shared.partner_keys_here().is_empty()) {
                ui.add_space(14.0);
                self.secret_card(ui, shared, &mut intents);
            }
        });
        self.confirm_dialog(ui, shared, &mut intents);
        self.guide_dialog(ui, shared, &mut intents);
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
                    ui.label(RichText::new(&entry.name).semibold());
                    ui.label(RichText::new(fingerprint(&entry.public_key)).monospace());
                    if let Some((role, good)) = role_of(shared, entry) {
                        if good {
                            theme::pill(ui, role, p.armed, p.armed_soft);
                        } else {
                            theme::pill(ui, role, p.idle, p.sunken);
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

    /// The phone PIN or password is the key's own (docs/src/design/authorisation.md):
    /// sending it again is how it is set after a key is rebuilt under a new one.
    fn secret_card(&mut self, ui: &mut egui::Ui, shared: &Shared, intents: &mut Vec<Intent>) {
        let status = shared.snap.map(|s| &s.status);
        let one_partner = status.is_some_and(|s| s.partner_keys.len() == 1);
        theme::card(ui, |ui| {
            theme::title(ui, "Phone PIN or password");
            ui.label("On the phone, each person approves with the same PIN or password that unlocks their key here. Setting up the phone sends the owner's, and joining in person can send the partner's. Send it again after rebuilding a key under a new PIN or password.");
            if let Some(s) = status {
                theme::field(ui, "Owner's", lock_text(s.owner_lock.as_deref()));
                if s.partnered() {
                    theme::field(ui, "Partner's", lock_text(s.partner_lock.as_deref()));
                }
            }
            let mut send = |role: Role, keys: Vec<Entry>| {
                intents.push(Intent::Unlock {
                    keys,
                    title: format!("Send the {}'s phone PIN or password", role.as_str()),
                    explain: "Type the key's PIN or password. The phone gets only a hash of it, signed by the key, and from then on accepts the same PIN or password.".into(),
                    then: Then::PhoneSecret(role),
                });
            };
            ui.horizontal(|ui| {
                let owners = shared.owner_keys_here();
                if !owners.is_empty() && theme::secondary(ui, "Send the owner's…", !shared.busy) {
                    send(Role::Owner, owners);
                }
                let partners = shared.partner_keys_here();
                if one_partner
                    && !partners.is_empty()
                    && theme::secondary(ui, "Send the partner's…", !shared.busy)
                {
                    send(Role::Partner, partners);
                }
            });
        });
    }
}

/// Whether a role's phone PIN or password is on the phone, in words.
fn lock_text(kind: Option<&str>) -> &'static str {
    match kind {
        Some("pin") => "on the phone (a PIN)",
        Some(_) => "on the phone (a password)",
        None => "not on the phone: approved from a computer only",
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
