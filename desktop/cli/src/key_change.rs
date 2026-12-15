//! Changes to who may approve, on the phone: `key add`, `key remove`,
//! `partner remove` and `partner rule` (docs/src/design/authorisation.md).

use std::path::PathBuf;

use quitlock_core::bundle::BundleType;
use quitlock_core::cjson::Value;
use quitlock_core::keys;
use quitlock_core::keystore::KeyStore;
use quitlock_core::link::Reach;
use quitlock_core::phone::{Outgoing, enrolled_keys, pull_config};

use crate::ui::{self, Paint, paint};
use crate::{AnyError, connect, short_id, sign_and_deliver, signer, with_link};

/// What a key change does to the phone, for `key add`, `key remove` and `partner remove`.
pub(crate) enum KeyChange {
    AddOwner(String),
    RemoveOwner(String),
    RemovePartner(Option<String>),
    /// New values for the rule; each None keeps the phone's.
    SetRule {
        delayed: Option<u64>,
        at_once: Option<u64>,
        tighten: Option<u64>,
    },
}

pub(crate) fn key_change(
    reach: &Reach,
    store: &KeyStore,
    change: KeyChange,
    key: Option<&str>,
    to_file: Option<PathBuf>,
    draft: bool,
) -> Result<(), AnyError> {
    let owner = signer(store, key, draft)?;
    let given = match &change {
        KeyChange::AddOwner(text)
        | KeyChange::RemoveOwner(text)
        | KeyChange::RemovePartner(Some(text)) => Some(keys::public_key_of(store, text)?),
        KeyChange::RemovePartner(None) | KeyChange::SetRule { .. } => None,
    };
    let local = keys::local_keys(store)?;
    let whose = |k: &[u8; 32]| {
        let id = short_id(k);
        match local.iter().find(|l| &l.public_key == k) {
            Some(l) => format!("{id} ({})", l.label),
            None => id,
        }
    };

    with_link(connect(reach)?, |link| {
        let hello = link.session.hello.clone();
        if hello.state == "not_owner" || hello.mode == "none" {
            return Err(
                "this phone has no keys enrolled yet; enrol it first with `quitlock enrol`".into(),
            );
        }
        let (owners, partner) = enrolled_keys(link)?;
        let armed = hello.state == "armed";
        let partnered = hello.mode == "partner";
        let enrolled = |k: &[u8; 32]| owners.contains(k) || partner.contains(k);
        let mut delay = || -> Result<String, AnyError> { Ok(pull_config(link)?.delay_text()) };

        let (bundle_type, body) = match change {
            KeyChange::AddOwner(_) => {
                let key = given.expect("parsed above");
                if enrolled(&key) {
                    return Err("that key is already enrolled on the phone".into());
                }
                ui::heading("Add an owner key");
                ui::field("New key", whose(&key));
                println!("The new key can sign anything your key can.");
                if armed {
                    ui::info(format!(
                        "That counts as loosening, so it waits out the phone's delay: {}.",
                        paint(Paint::Yellow, delay()?)
                    ));
                }
                (
                    BundleType::KeyAdd,
                    quitlock_core::phone::key_body(&key, "owner"),
                )
            }
            KeyChange::RemoveOwner(_) => {
                let key = given.expect("parsed above");
                if !owners.contains(&key) {
                    return Err("that key is not an owner key on this phone".into());
                }
                if owners.len() == 1 {
                    return Err("that is the phone's only owner key, which cannot be removed. To move to a new key, tap \"Pair a new key\" on the phone.".into());
                }
                ui::heading("Remove an owner key");
                ui::field("Key", whose(&key));
                println!("That key will no longer be able to sign anything for this phone.");
                if armed {
                    ui::info(format!(
                        "It waits out the phone's delay: {}.",
                        paint(Paint::Yellow, delay()?)
                    ));
                    println!("  It can be cancelled on the phone until then.");
                }
                (
                    BundleType::KeyRemove,
                    quitlock_core::phone::key_body(&key, "owner"),
                )
            }
            KeyChange::RemovePartner(_) => {
                if !partnered {
                    return Err("this phone has no partner".into());
                }
                let named = match given {
                    Some(key) if !partner.contains(&key) => {
                        return Err("that key is not a partner key on this phone".into())
                    }
                    Some(key) => Some(key),
                    None if partner.len() > 1 => {
                        return Err(format!(
                            "this phone has {} partners: say which with --partner (`quitlock partner list` shows them)",
                            partner.len()
                        )
                        .into())
                    }
                    None => None,
                };
                let last = partner.len() <= 1;
                ui::heading(if last {
                    "Remove the partner"
                } else {
                    "Remove a partner"
                });
                if let Some(key) = named.or(partner.first().copied()) {
                    ui::field("Partner key", whose(&key));
                }
                if last {
                    println!(
                        "This removes the partner's key and phone PIN or password, and returns the phone"
                    );
                    println!("to solo mode, where you alone approve every change.");
                } else {
                    println!(
                        "That partner will no longer be able to approve anything for this phone. The"
                    );
                    println!("phone's rule is lowered as far as it must be for the partners left.");
                }
                println!(
                    "It needs the partners' approval the phone's rule asks for, as well as yours."
                );
                if armed {
                    ui::info(format!(
                        "It waits out the phone's delay: {}.",
                        paint(Paint::Yellow, delay()?)
                    ));
                    println!("  It can be cancelled on the phone until then.");
                }
                let body = match named {
                    Some(key) if !last => {
                        Value::object([("public_key", Value::string(hex::encode(key)))])
                    }
                    _ => Value::object::<String>([]),
                };
                (BundleType::PartnerRemove, body)
            }
            KeyChange::SetRule {
                delayed,
                at_once,
                tighten,
            } => {
                if !partnered {
                    return Err("this phone has no partner, so it has no rule".into());
                }
                let status =
                    quitlock_core::status::PhoneStatus::parse(&link.session.request("status")?);
                let current = status.rule_in_force().unwrap_or_default();
                let proposed = quitlock_core::rule::Rule {
                    delayed: delayed.unwrap_or(current.delayed),
                    at_once: at_once.unwrap_or(current.at_once),
                    tighten: tighten.unwrap_or(current.tighten),
                };
                let count = (partner.len() as u64).max(1);
                if !proposed.fits(count) {
                    return Err(format!("that rule does not fit the phone's {count} partner(s): loosening needs 1 to {count}; at once is 0 or from that number to {count}; tightening 0 to {count}").into());
                }
                if proposed == current {
                    ui::ok("That is the phone's rule already.");
                    return Ok(());
                }
                ui::heading("Change the partners' rule");
                let delay_text = pull_config(link)?.tier_duration();
                println!("Now:");
                for line in current.describe(Some(count), delay_text) {
                    println!("  {line}");
                }
                println!("After:");
                for line in proposed.describe(Some(count), delay_text) {
                    println!("  {}", paint(Paint::Bold, line));
                }
                if current.is_tightening_to(&proposed) {
                    println!(
                        "It asks no less of the partners, so it takes effect at once with your approval."
                    );
                } else {
                    println!(
                        "It asks less of the partners, so it needs their approval as the current rule says,"
                    );
                    println!("and waits out the phone's delay however many approve.");
                }
                (
                    BundleType::Rule,
                    Value::object([("rule", proposed.to_value())]),
                )
            }
        };
        sign_and_deliver(
            link,
            owner.as_ref(),
            Outgoing {
                bundle_type,
                body,
                apk: None,
                needs_partner: partnered,
                ask_first: armed
                    || bundle_type == BundleType::PartnerRemove
                    || bundle_type == BundleType::Rule,
            },
            to_file.as_deref(),
        )?;
        Ok(())
    })
}
