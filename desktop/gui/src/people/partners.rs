//! The People page's partner cards: the partners and their rule, inviting
//! a partner, and answering an invite or reading a partner's reply.

use super::*;

impl Page {
    pub(super) fn partner_card(
        &mut self,
        ui: &mut egui::Ui,
        shared: &Shared,
        intents: &mut Vec<Intent>,
    ) {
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

    pub(super) fn rule_card(&mut self, ui: &mut egui::Ui, shared: &Shared) {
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
    pub(super) fn invite_section(
        &mut self,
        ui: &mut egui::Ui,
        shared: &Shared,
        intents: &mut Vec<Intent>,
    ) {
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
    pub(super) fn reply_section(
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
}
