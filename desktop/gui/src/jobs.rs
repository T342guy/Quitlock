//! Work done on the open connection, in the connection's thread
//! ([`quitlock_core::watch`]); what comes back is an [`Answer`].

use std::path::PathBuf;

use quitlock_core::bundle;
use quitlock_core::change;
use quitlock_core::config::Config;
use quitlock_core::files;
use quitlock_core::inspect::KnownKey;
use quitlock_core::keys::Signer;
use quitlock_core::link::Link;
use quitlock_core::phone::{self, Effect};

/// What a job found.
pub enum Answer {
    /// Something was sent; the text says what became of it.
    Sent(Result<Sent, String>),
    /// The change waiting on the phone, read for the Approvals page.
    Waiting(Result<Option<WaitingView>, String>),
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
            if partner != Some(signer.entry.public_key) {
                return Err(format!(
                    "your key '{}' is not the partner key on this phone",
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

/// Save `bytes` to a new file.
pub fn save(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    files::write_new(path, bytes).map_err(|e| e.to_string())
}
