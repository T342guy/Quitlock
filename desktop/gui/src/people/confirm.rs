//! The People page's confirmations: what a change to keys or partners
//! will do, asked before it is signed.

use super::*;

impl Page {
    pub(super) fn confirm_dialog(
        &mut self,
        ui: &mut egui::Ui,
        shared: &Shared,
        intents: &mut Vec<Intent>,
    ) {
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
            .map(|c| c.tier_duration().to_string())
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
                    apk: None,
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
                    apk: None,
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
                        apk: None,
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
                    apk: None,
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
                    apk: None,
                },
            ),
        };
        // A weaker rule never applies at once.
        let offer_save =
            at_once && deliver.needs_partner && !matches!(confirm, Confirm::SetRule(_));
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
