//! The guides to adding a partner and to being one: which way suits, in
//! person or far away, and the steps of each (docs/src/guide/partner.md).
//! They explain and point at what already does the work: the phone's Add a
//! partner, Join as the partner on this page, the invite and the reply.

use super::*;

/// A guide the People page can show.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Guide {
    /// The owner adds a partner to their phone.
    AddPartner,
    /// Someone becomes the partner on another person's phone.
    BePartner,
}

/// The part of a guide on screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Way {
    Choose,
    InPerson,
    FarAway,
}

impl Page {
    /// Show `guide` from its start.
    pub fn open_guide(&mut self, guide: Guide) {
        tracing::info!(?guide, "partner guide opened");
        self.guide = Some((guide, Way::Choose));
    }

    pub(super) fn guide_dialog(
        &mut self,
        ui: &mut egui::Ui,
        shared: &Shared,
        intents: &mut Vec<Intent>,
    ) {
        let Some((guide, way)) = self.guide else {
            return;
        };
        let mut next = Some((guide, way));
        let modal = egui::Modal::new(egui::Id::unique("partner-guide")).show(ui.ctx(), |ui| {
            ui.set_width(560.0);
            let go = |next: &mut Option<(Guide, Way)>, way: Way| {
                tracing::info!(?guide, ?way, "partner guide way chosen");
                *next = Some((guide, way));
            };
            match (guide, way) {
                (Guide::AddPartner, Way::Choose) => {
                    theme::title(ui, "Add a partner");
                    ui.label("A partner is someone you trust, such as a friend, sponsor or group leader. Once they join, any change that loosens protection needs their approval as well as yours. They need a computer with the QuitLock desktop app, which makes them a key of their own.");
                    ui.add_space(8.0);
                    ui.label(RichText::new("Is your partner with you?").semibold());
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if theme::primary(ui, "My partner is here", true) {
                            go(&mut next, Way::InPerson);
                        }
                        if theme::secondary(ui, "My partner is far away", true) {
                            go(&mut next, Way::FarAway);
                        }
                        if theme::secondary(ui, "Cancel", true) {
                            next = None;
                        }
                    });
                }
                (Guide::AddPartner, Way::InPerson) => {
                    theme::title(ui, "Add a partner in person");
                    steps(ui, &[
                        "On your phone, tap Add a partner, then With your partner's computer, in person. The phone waits 10 minutes for their key.",
                        "Unplug the phone from this computer and plug it into your partner's computer.",
                        "On their computer, in the QuitLock desktop app, they open People and tap Join as the partner. It makes their key, with its recovery phrase.",
                        "The phone and their computer show the same fingerprint, such as 266B 5A11 059C 338D. Check that they match, then confirm on the phone.",
                    ]);
                    footer(ui, &mut next, guide, "Done");
                }
                (Guide::AddPartner, Way::FarAway) => {
                    theme::title(ui, "Add a partner far away");
                    let mine = shared.owner_keys_here();
                    step(ui, 1, "Write an invite: a file for your partner. It holds no secrets.");
                    if let Some(owner) = mine.first() {
                        ui.indent("invite", |ui| {
                            if theme::secondary(ui, "Write an invite…", shared.connected() && !shared.busy) {
                                intents.push(Intent::Invite(owner.public_key));
                            }
                        });
                    } else {
                        ui.indent("invite", |ui| {
                            theme::muted(ui, "Connect to your phone first: the invite names it, and this computer needs its owner key.");
                        });
                    }
                    step(ui, 2, "Send the file to your partner, by email or a chat app.");
                    step(ui, 3, "They open it in the QuitLock desktop app (People, Be someone's partner), which makes their key and writes a reply file. They send the reply back to you.");
                    step(ui, 4, "Open their reply here. Before it goes to the phone, compare fingerprints with them over a call.");
                    ui.indent("reply", |ui| {
                        if theme::secondary(ui, "Open their reply…", true) {
                            intents.push(Intent::Open(Opening::PartnerReply));
                            // The reply shows on the page, for the fingerprints.
                            next = None;
                        }
                    });
                    footer(ui, &mut next, guide, "Close");
                }
                (Guide::BePartner, Way::Choose) => {
                    theme::title(ui, "Be someone's partner");
                    ui.label("As their partner you get a key of your own, kept on this computer. Changes that loosen protection on their phone then need your approval too, on this computer or on their phone.");
                    ui.add_space(8.0);
                    ui.label(RichText::new("Are you with them and their phone?").semibold());
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if theme::primary(ui, "We are together", true) {
                            go(&mut next, Way::InPerson);
                        }
                        if theme::secondary(ui, "They are far away", true) {
                            go(&mut next, Way::FarAway);
                        }
                        if theme::secondary(ui, "Cancel", true) {
                            next = None;
                        }
                    });
                }
                (Guide::BePartner, Way::InPerson) => {
                    theme::title(ui, "Join in person");
                    steps(ui, &[
                        "On their phone, they tap Add a partner, then With your partner's computer, in person.",
                        "They plug the phone into this computer and unlock it. QuitLock connects to it.",
                        "This page then shows Join as the partner: use a key on this computer or make a new one, and join.",
                        "The phone and this computer show the same fingerprint. Check that they match; they confirm on the phone.",
                    ]);
                    footer(ui, &mut next, guide, "Done");
                }
                (Guide::BePartner, Way::FarAway) => {
                    theme::title(ui, "Join from far away");
                    step(ui, 1, "They write an invite in the QuitLock desktop app and send you the file.");
                    step(ui, 2, "Open it here, then use a key on this computer or make a new one. QuitLock writes a reply file.");
                    ui.indent("invite", |ui| {
                        if theme::secondary(ui, "Open their invite…", true) {
                            intents.push(Intent::Open(Opening::Invite));
                            // The invite shows on the page, to choose the key.
                            next = None;
                        }
                    });
                    step(ui, 3, "Send the reply back to them.");
                    step(ui, 4, "Compare fingerprints with them over a call before they send it to their phone.");
                    footer(ui, &mut next, guide, "Close");
                }
            }
        });
        if modal.should_close() {
            next = None;
        }
        self.guide = next;
    }
}

/// One numbered step.
fn step(ui: &mut egui::Ui, n: usize, text: &str) {
    ui.add_space(4.0);
    ui.horizontal_top(|ui| {
        ui.label(RichText::new(format!("{n}.")).semibold());
        ui.add(egui::Label::new(text).wrap());
    });
}

/// Numbered steps, from 1.
fn steps(ui: &mut egui::Ui, texts: &[&str]) {
    for (i, text) in texts.iter().enumerate() {
        step(ui, i + 1, text);
    }
}

/// Back to the choice, or close with `done`.
fn footer(ui: &mut egui::Ui, next: &mut Option<(Guide, Way)>, guide: Guide, done: &str) {
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if theme::primary(ui, done, true) {
            *next = None;
        }
        if theme::secondary(ui, "Back", true) {
            *next = Some((guide, Way::Choose));
        }
    });
}
