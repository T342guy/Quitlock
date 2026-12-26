//! Unlocking a key and doing what it was unlocked for: sign and send,
//! enrol, set a phone PIN or password; and importing a key file.

use super::*;

impl App {
    pub(super) fn unlock(&mut self, keys: Vec<Entry>, title: &str, explain: &str, then: Then) {
        if keys.is_empty() {
            return;
        }
        let mut dialog = KeyDialog::new(&self.store, keys, title, explain.into()).verb(then.verb());
        // Setup sends the owner's phone PIN or password right after enrolling,
        // and a partner joining in person may send theirs.
        if matches!(
            then,
            Then::PhoneSecret(_) | Then::Setup | Then::JoinInPerson { phone_pin: true }
        ) {
            dialog = dialog.hashing_for_phone();
        }
        self.key_dialog = Some((dialog, then));
    }

    /// A key is unlocked: use it as asked. It is dropped (and wiped) after.
    /// [hashed] is its PIN or password hashed for the phone, when asked for.
    pub(super) fn unlocked(
        &mut self,
        ctx: &egui::Context,
        signer: Signer,
        then: Then,
        hashed: Option<PhoneHash>,
    ) {
        match then {
            Then::SendConfig(config, false) => {
                self.run(move |link| jobs::send_config(link, Some(signer), config));
            }
            Then::SendConfig(config, true) => {
                self.run(move |link| jobs::save_config(link, signer, config));
            }
            Then::Approve(bytes) => {
                let local = keys::local_keys(&self.store).unwrap_or_default();
                self.run(move |link| jobs::approve(link, signer, bytes, local));
            }
            Then::SignFile(bytes, name) => {
                match quitlock_core::bundle::add_signature(&bytes, &signer.key) {
                    Ok(signed) => {
                        self.file_picker = Some((
                            FilePicker::save("Save the approved change", &name, &["qlb"]),
                            FileUse::Save {
                                bytes: signed,
                                note: Some("Send it back to the owner, who sends it to the phone (Approvals, Open a change file).".into()),
                            },
                        ));
                    }
                    Err(e) => {
                        self.banner = Some(Banner {
                            good: false,
                            text: format!("Could not sign it: {e}"),
                        })
                    }
                }
            }
            Then::Setup => self.setup.unlocked(ctx, signer, hashed),
            Then::PhoneSecret(role) => match hashed {
                Some(Ok(hashed)) => {
                    self.run(move |link| jobs::phone_secret(link, signer, role, hashed))
                }
                Some(Err(why)) => {
                    self.banner = Some(Banner {
                        good: false,
                        text: format!(
                            "Not sent: {why}. Rebuild the key from its recovery phrase under a new PIN or password (People, Restore from a recovery phrase), then send it again."
                        ),
                    })
                }
                None => {}
            },
            Then::LinkWifi => {
                let links = Links::beside(&self.store);
                self.run(move |link| jobs::link_wifi(link, &links, &signer));
            }
            Then::Deliver(deliver) => {
                self.run(move |link| jobs::deliver(link, Some(signer), deliver));
            }
            Then::AcceptPartner(reply) => {
                self.run(move |link| jobs::accept_partner(link, signer, reply));
            }
            Then::JoinInPerson { .. } => {
                self.run(move |link| jobs::join_in_person(link, signer, hashed))
            }
            Then::JoinFromInvite(invite) => match jobs::reply_to_invite(&signer, &invite) {
                Ok(out) => {
                    self.people.sent();
                    self.offer_save(out);
                }
                Err(why) => {
                    self.banner = Some(Banner {
                        good: false,
                        text: format!("Not done: {why}"),
                    })
                }
            },
            Then::ShowPhrase => {
                self.phrase = Some((signer.entry.name.clone(), phrase::of(&signer.key)));
            }
        }
    }

    pub(super) fn import_key(&mut self, path: &Path) -> Banner {
        let fail = |text: String| Banner { good: false, text };
        let base = key_name_from(path);
        let name = (1..100)
            .map(|i| {
                if i == 1 {
                    base.clone()
                } else {
                    format!("{base}-{i}")
                }
            })
            .find(|n| keys::name_is_free(&self.store, n).is_ok())
            .unwrap_or(base);
        // Read it first, to refuse a file that is no key or a key already here.
        let header = match std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                quitlock_core::keyfile::Header::parse(&bytes).map_err(|e| e.to_string())
            }) {
            Ok(header) => header,
            Err(e) => return fail(format!("Not imported: {}: {e}", path.display())),
        };
        if let Ok(Some(existing)) = keys::find(&self.store, &header.public_key) {
            return fail(format!(
                "That key is on this computer already, as '{}'.",
                existing.name
            ));
        }
        match self.store.import(&name, path) {
            Ok(entry) => {
                self.reload_keys();
                Banner {
                    good: true,
                    text: format!(
                        "Imported the key as '{}' ({}). It keeps its PIN or password.",
                        entry.name,
                        quitlock_core::inspect::fingerprint(&entry.public_key)
                    ),
                }
            }
            Err(e) => fail(format!("Not imported: {e}")),
        }
    }
}
