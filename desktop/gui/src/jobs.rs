//! Work done on the open connection, in the connection's thread
//! ([`quitlock_core::watch`]); what comes back is an [`Answer`].

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;
use quitlock_core::apps::{self, InstalledApp};
use quitlock_core::bundle::{self, Body, BundleType, Envelope, Role};
use quitlock_core::change;
use quitlock_core::cjson::Value;
use quitlock_core::config::Config;
use quitlock_core::files;
use quitlock_core::inspect::{KnownKey, fingerprint};
use quitlock_core::invite::{self, Invite};
use quitlock_core::keys::Signer;
use quitlock_core::link::Link;
use quitlock_core::phone::{self, DAY_MS, Effect, PARTNER_DAYS, device_id_of};
use quitlock_core::phone_secret::Hashed;
use quitlock_core::status::PhoneStatus;
use quitlock_core::wifi::{self, links::Links};

use crate::dialogs::PhoneHash;
use crate::people::HeldSecret;

/// What a job found.
pub enum Answer {
    /// Something was sent; the text says what became of it.
    Sent(Result<Sent, String>),
    /// The change waiting on the phone, read for the Approvals page.
    Waiting(Result<Option<WaitingView>, String>),
    /// A file to save, made from what the phone said.
    File(Result<FileOut, String>),
    /// A partner joined in person.
    Joined(Result<Joined, String>),
    /// This computer was set up for the phone over Wi-Fi, or why not.
    Linked(Result<(), String>),
    /// The apps on the phone, for Choose apps.
    Apps(Result<Vec<InstalledApp>, String>),
    /// Icons of apps, by package ID; an app with none to show is left out.
    Icons(HashMap<String, egui::ColorImage>),
}

/// Set this computer up to reach the phone over Wi-Fi.
pub fn link_wifi(link: &mut Link, links: &Links, signer: &Signer) -> Answer {
    Answer::Linked(wifi::set_up(link, links, signer).map_err(|e| e.to_string()))
}

/// The apps on the phone ([`crate::choose_apps`]).
pub fn list_apps(link: &mut Link) -> Answer {
    Answer::Apps(apps::fetch(&mut link.session).map_err(|e| e.to_string()))
}

/// The icons of `packages`. A failure means letters instead, no more.
pub fn app_icons(link: &mut Link, packages: &[String]) -> Answer {
    let got = apps::icons(&mut link.session, packages).unwrap_or_else(|e| {
        tracing::warn!(error = %e, "no icons came; letters stand in for them");
        Default::default()
    });
    let pictures = got
        .into_iter()
        .filter_map(|(package, png)| Some((package, crate::choose_apps::icon_image(&png)?)));
    Answer::Icons(pictures.collect())
}

/// A partner key sent in person, and the partner's phone PIN or password,
/// sealed, to send once the owner has confirmed the key.
pub struct Joined {
    pub sent: Sent,
    /// The partner key sent.
    pub key: [u8; 32],
    pub held: Option<HeldSecret>,
}

/// A file for the person to save, and what to tell them once it is saved.
pub struct FileOut {
    pub purpose: String,
    pub name: String,
    pub bytes: Vec<u8>,
    pub note: String,
}

/// A change to sign (or not: a draft) and send, as the CLI's commands do.
#[derive(Clone)]
pub struct Deliver {
    pub bundle_type: BundleType,
    pub body: Value,
    /// The phone is in partner mode and this needs the partner too: it
    /// lasts a week, and a copy is offered for a partner far away.
    pub needs_partner: bool,
    /// Save it for the partners to sign, instead of sending it: enough of
    /// them may make it apply at once, and sending starts the delay.
    pub save: bool,
    /// An update's APK, sent (or saved) after the bundle.
    pub apk: Option<Arc<Vec<u8>>>,
}

/// The note for a change saved for partners to sign.
const SAVED_FOR_PARTNERS: &str = "Send it to your partners. Each opens it under Approvals, Open a change file, approves it and sends it back (or passes it on to the next). With enough signatures, open it the same way and send it to the phone. It lasts 7 days.";

/// Sign the settings `proposed` with `signer` and save them for the partners
/// to sign, instead of sending them.
pub fn save_config(link: &mut Link, signer: Signer, proposed: Config) -> Answer {
    Answer::File(
        (|| {
            let (_, sealed) = change::prepare_config(link, Some(&signer.key), &proposed)?;
            let Some(sealed) = sealed else {
                return Err("the phone already has exactly these settings".into());
            };
            Ok::<_, quitlock_core::Error>(FileOut {
                purpose: "Save the change for your partners".into(),
                name: phone::bundle_file_name(BundleType::Config, sealed.created)
                    .display()
                    .to_string(),
                bytes: sealed.bytes,
                note: SAVED_FOR_PARTNERS.into(),
            })
        })()
        .map_err(|e| e.to_string()),
    )
}

pub struct Sent {
    pub text: String,
    /// A copy for a partner who approves from a file: a name and the bytes.
    pub partner_copy: Option<(PathBuf, Vec<u8>)>,
}

/// The change waiting for approval, described.
#[derive(Clone)]
pub struct WaitingView {
    pub bytes: Vec<u8>,
    pub needs: Vec<String>,
    pub summary: String,
}

/// Send the settings `proposed`, signed by `signer` (none: a draft).
pub fn send_config(link: &mut Link, signer: Option<Signer>, proposed: Config) -> Answer {
    Answer::Sent(
        (|| {
            let sent = change::send_config(link, signer.as_ref().map(|s| &s.key), &proposed)?;
            let Some(effect) = &sent.effect else {
                return Ok(Sent {
                    text: "The phone already has exactly these settings. Nothing was sent.".into(),
                    partner_copy: None,
                });
            };
            let mut text = phone::effect_text(effect);
            if sent.verified {
                text.push_str(" Checked: the phone reports exactly these settings.");
            }
            if signer.is_none() {
                text.push_str(" Approve it on the phone with your phone PIN or password.");
            }
            let partner_copy = match (effect, &sent.sealed, &signer) {
                (Effect::Waiting { needs }, Some(sealed), Some(_))
                    if needs.iter().any(|r| r == "partner") =>
                {
                    Some((
                        phone::bundle_file_name(bundle::BundleType::Config, sealed.created),
                        sealed.bytes.clone(),
                    ))
                }
                _ => None,
            };
            Ok::<_, quitlock_core::Error>(Sent { text, partner_copy })
        })()
        .map_err(|e| e.to_string()),
    )
}

/// Read the change waiting for approval and describe it.
pub fn read_waiting(link: &mut Link, local: Vec<KnownKey>) -> Answer {
    Answer::Waiting(
        (|| {
            let Some(waiting) = phone::fetch_waiting(link)? else {
                return Ok(None);
            };
            let (owners, _) = phone::enrolled_keys(link)?;
            let summary = phone::summarise_for_approval(&waiting.bytes, local, &owners)?;
            Ok::<_, quitlock_core::Error>(Some(WaitingView {
                bytes: waiting.bytes,
                needs: waiting.needs,
                summary: summary.text,
            }))
        })()
        .map_err(|e| e.to_string()),
    )
}

/// Approve the waiting change `bytes` as the partner: check it is still the
/// one waiting, sign it and send it back.
pub fn approve(link: &mut Link, signer: Signer, bytes: Vec<u8>, local: Vec<KnownKey>) -> Answer {
    Answer::Sent(
        (|| {
            let Some(waiting) = phone::fetch_waiting(link)? else {
                return Err("nothing is waiting for approval any more".into());
            };
            if waiting.bytes != bytes {
                return Err(
                    "the change waiting on the phone is not the one shown; look again".into(),
                );
            }
            let (owners, partner) = phone::enrolled_keys(link)?;
            if !partner.contains(&signer.entry.public_key) {
                return Err(format!(
                    "your key '{}' is not a partner key on this phone",
                    signer.entry.name
                )
                .into());
            }
            let summary = phone::summarise_for_approval(&bytes, local, &owners)?;
            if let Some(why) = phone::approval_refusal(&summary, &signer.entry) {
                return Err(why.into());
            }
            let signed = bundle::add_signature(&bytes, &signer.key)?;
            let effect = phone::effect(&link.session.send_bundle(&signed, None)?)?;
            Ok::<_, quitlock_core::Error>(Sent {
                text: format!("Approved. {}", phone::effect_text(&effect)),
                partner_copy: None,
            })
        })()
        .map_err(|e| e.to_string()),
    )
}

/// Sign `deliver` with `signer` (none: a draft, approved on the phone with
/// the owner's phone PIN or password) and send it.
pub fn deliver(link: &mut Link, signer: Option<Signer>, deliver: Deliver) -> Answer {
    let apk = deliver.apk.as_deref().map(Vec::as_slice);
    if deliver.save {
        return Answer::File(
            (|| {
                let Some(signer) = &signer else {
                    return Err("a change for partners to sign needs your key".into());
                };
                let sealed = phone::seal(
                    device_id_of(&link.session.hello)?,
                    Some(&signer.key),
                    deliver.bundle_type,
                    deliver.body,
                    true,
                )?;
                Ok::<_, quitlock_core::Error>(FileOut {
                    purpose: "Save the change for your partners".into(),
                    name: phone::bundle_file_name(deliver.bundle_type, sealed.created)
                        .display()
                        .to_string(),
                    bytes: sealed.with_apk(apk),
                    note: SAVED_FOR_PARTNERS.into(),
                })
            })()
            .map_err(|e| e.to_string()),
        );
    }
    Answer::Sent(
        (|| {
            let status = link.session.request("status")?;
            if signer.is_none() {
                phone::check_draft_allowed(&status)?;
            }
            let sealed = phone::seal(
                device_id_of(&link.session.hello)?,
                signer.as_ref().map(|s| &s.key),
                deliver.bundle_type,
                deliver.body,
                deliver.needs_partner,
            )?;
            let effect = phone::effect(&phone::send(link, &sealed, apk)?)?;
            let mut text = phone::effect_text(&effect);
            if signer.is_none() {
                text.push_str(" Approve it on the phone with your phone PIN or password.");
            }
            let partner_copy = match &effect {
                Effect::Waiting { needs } if signer.is_some() && needs.iter().any(|r| r == "partner") => {
                    text.push_str(" A partner far away can approve it from a file: save it next and send it to them.");
                    Some((
                        phone::bundle_file_name(deliver.bundle_type, sealed.created),
                        sealed.with_apk(apk),
                    ))
                }
                _ => None,
            };
            Ok::<_, quitlock_core::Error>(Sent { text, partner_copy })
        })()
        .map_err(|e| e.to_string()),
    )
}

/// Make `signer`'s PIN or password, already `hashed`, `role`'s phone PIN or password.
pub fn phone_secret(link: &mut Link, signer: Signer, role: Role, hashed: Hashed) -> Answer {
    Answer::Sent(
        (|| {
            let device_id = device_id_of(&link.session.hello)?;
            phone::send_phone_secret(link, &signer.key, device_id, role, &hashed)?;
            Ok::<_, quitlock_core::Error>(Sent {
                text: format!(
                    "The {}'s phone PIN or password is now the same as the key's.",
                    role.as_str()
                ),
                partner_copy: None,
            })
        })()
        .map_err(|e| e.to_string()),
    )
}

/// In person, as the partner: give the phone `signer`'s key, signed by
/// that key to prove it is held. The phone must be waiting for one. With
/// `hashed`, the key's PIN or password hashed for the phone, the first
/// partner's phone PIN or password is sealed too, for the app to send once
/// the key is enrolled: the phone takes it only from a partner key.
pub fn join_in_person(link: &mut Link, signer: Signer, hashed: Option<PhoneHash>) -> Answer {
    Answer::Joined(
        (|| {
            let hello = link.session.hello.clone();
            if hello.state == "not_owner" || hello.mode == "none" {
                return Err("this phone has no owner enrolled yet, so it cannot take a partner".into());
            }
            let raw = link.session.request("status")?;
            let status = PhoneStatus::parse(&raw);
            if status.partner_keys.contains(&signer.entry.public_key) {
                return Err(format!("your key '{}' is already a partner key on this phone", signer.entry.name).into());
            }
            if let Some(why) = phone::another_partner_refusal(&status) {
                return Err(why.into());
            }
            // A partner with only a phone PIN or password may add a key of their own.
            let partner_lock = status.partner_keys.is_empty() && status.partner_lock.is_some();
            // The status, not the hello: the owner may have tapped Add a
            // partner after this computer connected.
            if !status.partner_ready_or(hello.partner_ready) && !partner_lock {
                return Err("the phone is not waiting for a partner key. On the phone, the owner taps Add a partner, then \"With your partner's computer, in person\"; then join again within 10 minutes.".into());
            }
            let (owners, _) = phone::enrolled_keys(link)?;
            if owners.contains(&signer.entry.public_key) {
                return Err(format!("your key '{}' is an owner key on this phone; the partner needs a key of their own", signer.entry.name).into());
            }
            let created = files::now_ms()?;
            let bytes = phone::partner_key_add(
                &signer.key,
                device_id_of(&hello)?,
                created,
                created + DAY_MS,
            )?;
            let result = link.session.send_bundle(&bytes, None)?;
            let effect = phone::effect(&result)?;
            let print = fingerprint(&signer.entry.public_key);
            let text = match &effect {
                Effect::Waiting { needs } if needs.iter().any(|r| r == "partner") => format!(
                    "Sent your key, fingerprint {print}. On the phone, check it shows the same fingerprint, then tap Approve as the partner and type your phone PIN or password."
                ),
                Effect::Waiting { .. } if !status.partner_keys.is_empty() => format!(
                    "Sent your key, fingerprint {print}. The phone now shows a fingerprint: check together that it is the same, then the owner confirms it on the phone. The phone's partners approve you too, under Approvals on their computers, and then it waits out the delay."
                ),
                Effect::Waiting { .. } => format!(
                    "Sent your key, fingerprint {print}. The phone now shows a fingerprint: check together that it is the same, then the owner confirms it on the phone. If they differ, cancel it there."
                ),
                Effect::Delayed { .. } => format!("Your key, fingerprint {print}, is accepted and joins after the phone's delay."),
                _ => format!("You are now a partner on this phone. Your key's fingerprint: {print}."),
            };
            // A phone PIN or password is for a single partner only.
            let first = status.partner_keys.is_empty() && status.partner_lock.is_none();
            let (text, held) = match hashed {
                // The key went already: a failure here must not hide that.
                Some(Ok(hashed)) if first => match HeldSecret::seal(&signer.key, &hello.device_id, &hashed) {
                    Ok(held) => (
                        format!("{text} Once your key is confirmed, this computer sends your phone PIN or password too: keep the phone connected until it says so."),
                        Some(held),
                    ),
                    Err(e) => (
                        format!("{text} Your phone PIN or password could not be prepared ({e}): once you are the partner, send it from People, Send the partner's…"),
                        None,
                    ),
                },
                Some(Err(why)) => (
                    format!("{text} Your key's PIN or password cannot be the phone's ({why}), so you approve from your computer, under Approvals."),
                    None,
                ),
                _ => (text, None),
            };
            Ok::<_, quitlock_core::Error>(Joined {
                sent: Sent {
                    text,
                    partner_copy: None,
                },
                key: signer.entry.public_key,
                held,
            })
        })()
        .map_err(|e| e.to_string()),
    )
}

/// Send the partner's phone PIN or password held since they joined in
/// person ([`join_in_person`]), now their key is enrolled.
pub fn send_held_secret(link: &mut Link, bytes: Vec<u8>) -> Answer {
    Answer::Sent(
        (|| {
            let result = link.session.send_bundle(&bytes, None)?;
            phone::effect(&result)?;
            Ok::<_, quitlock_core::Error>(Sent {
                text: "Your key is confirmed, and its PIN or password is now the partner's phone PIN or password: you can approve on the phone itself too.".into(),
                partner_copy: None,
            })
        })()
        .map_err(|e| {
            format!("your phone PIN or password was not sent ({e}). Send it from People, Send the partner's…")
        }),
    )
}

/// As the owner: enrol the partner whose reply is `reply`, by adding the
/// owner's signature to it. The person has compared fingerprints already.
pub fn accept_partner(link: &mut Link, signer: Signer, reply: Vec<u8>) -> Answer {
    Answer::Sent(
        (|| {
            let (_, parsed) = phone::check_reply(&reply)?;
            if files::now_ms()? >= parsed.expires {
                return Err("this reply has expired; ask your partner to join again".into());
            }
            if device_id_of(&link.session.hello)? != parsed.device_id {
                return Err("this reply was made for a different phone".into());
            }
            let status = PhoneStatus::parse(&link.session.request("status")?);
            if let Some(why) = phone::another_partner_refusal(&status) {
                return Err(why.into());
            }
            let signed = bundle::add_signature(&reply, &signer.key)?;
            let effect = phone::effect(&link.session.send_bundle(&signed, None)?)?;
            Ok::<_, quitlock_core::Error>(Sent {
                text: format!("Partner enrolled. {}", phone::effect_text(&effect)),
                partner_copy: None,
            })
        })()
        .map_err(|e| e.to_string()),
    )
}

/// As the owner: an invite for a partner far away. It holds no secrets:
/// which phone it is for and the owner keys.
pub fn invite(link: &mut Link, owner: [u8; 32]) -> Answer {
    Answer::File(
        (|| {
            let hello = link.session.hello.clone();
            if hello.state == "not_owner" || hello.mode == "none" {
                return Err("this phone has no keys enrolled yet".into());
            }
            let status = PhoneStatus::parse(&link.session.request("status")?);
            if let Some(why) = phone::another_partner_refusal(&status) {
                return Err(why.into());
            }
            let (owners, _) = phone::enrolled_keys(link)?;
            if !owners.contains(&owner) {
                return Err("your key is not an owner key on this phone".into());
            }
            let created = files::now_ms()?;
            let invite = Invite {
                device_id: device_id_of(&hello)?,
                owner_keys: owners,
                created,
                expires: created + invite::LIFETIME_MS,
            };
            Ok::<_, quitlock_core::Error>(FileOut {
                purpose: "Save the invite for your partner".into(),
                name: format!("quitlock-invite-{}.json", files::compact_time(created)),
                bytes: invite.encode(),
                note: format!(
                    "Send it to your partner; it holds no secrets. In QuitLock on their computer, they open People, then Join from an invite, and send you back their reply. It expires in 7 days. Your key's fingerprint, to compare over a call: {}.",
                    fingerprint(&owner)
                ),
            })
        })()
        .map_err(|e| e.to_string()),
    )
}

/// As the partner, far away: the reply to `invite`, a key_add signed by
/// the partner's own key.
pub fn reply_to_invite(signer: &Signer, invite: &Invite) -> Result<FileOut, String> {
    (|| {
        let now = files::now_ms()?;
        if now >= invite.expires {
            return Err("this invite has expired; ask the owner for a new one".into());
        }
        let expires = invite.expires.min(now + PARTNER_DAYS * DAY_MS);
        let bytes = phone::partner_key_add(&signer.key, invite.device_id, now, expires)?;
        Ok::<_, quitlock_core::Error>(FileOut {
            purpose: "Save your reply for the owner".into(),
            name: format!("quitlock-partner-reply-{}.qlb", files::compact_time(now)),
            bytes,
            note: format!(
                "Send it back to the owner; it holds no secrets. In the QuitLock desktop app they open People, Open my partner's reply, and accept it. Over a call, read out your fingerprint: {}.",
                fingerprint(&signer.entry.public_key)
            ),
        })
    })()
    .map_err(|e| e.to_string())
}

/// Split a bundle file into the envelope and an update's APK, checking it
/// is one the phone could take. An error for anything else.
pub fn split_file(bytes: &[u8]) -> Result<(usize, bool), String> {
    let (envelope, rest) = Envelope::decode(bytes).map_err(|e| e.to_string())?;
    let parsed = bundle::parse_payload(&envelope.payload).map_err(|e| e.to_string())?;
    let is_update = matches!(parsed.body, Body::Update { .. });
    if !rest.is_empty() && !is_update {
        return Err("the file has extra data after the bundle".into());
    }
    Ok((bytes.len() - rest.len(), is_update))
}

/// Send a bundle from a file as it is: one a partner approved and sent
/// back, or one made for this phone elsewhere.
pub fn send_file(link: &mut Link, bytes: Vec<u8>) -> Answer {
    Answer::Sent(
        (|| {
            let (end, is_update) = split_file(&bytes)?;
            let apk = is_update.then(|| &bytes[end..]);
            let effect = phone::effect(&link.session.send_bundle(&bytes[..end], apk)?)?;
            Ok::<_, quitlock_core::Error>(Sent {
                text: phone::effect_text(&effect),
                partner_copy: None,
            })
        })()
        .map_err(|e| e.to_string()),
    )
}

/// Save `bytes` to a new file.
pub fn save(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    files::write_new(path, bytes).map_err(|e| e.to_string())
}
