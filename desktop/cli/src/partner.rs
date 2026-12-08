//! Becoming a partner and approving as one (docs/src/design/authorisation.md): `partner invite`,
//! `join`, `accept`, `review` and `sign`, and `phone-secret allow`.

use std::path::{Path, PathBuf};

use crate::ui::{self, Paint, paint};
use quitlock_core::bundle::{self, BundleType, Envelope};
use quitlock_core::cjson::Value;
use quitlock_core::inspect::{self, fingerprint};
use quitlock_core::invite::{self, Invite};
use quitlock_core::keystore::{Entry, KeyStore};
use quitlock_core::link::Reach;
use quitlock_core::status::PhoneStatus;

use quitlock_core::files::{compact_time, now_ms, replace_file, write_new};
use quitlock_core::keys;
use quitlock_core::phone::{
    self, DAY_MS, Outgoing, PARTNER_DAYS, device_id_of, enrolled_keys, phone_lock_kind,
};

use crate::{
    AnyError, confirm, connect, create_key, pick_key, report, sign_and_deliver, unlock, unlocked,
    with_link,
};

/// `quitlock partner invite`: the owner writes an invite for a remote partner.
pub fn invite(
    reach: &Reach,
    store: &KeyStore,
    key: Option<&str>,
    out: Option<PathBuf>,
) -> Result<(), AnyError> {
    let owner = pick_key(store, key)?;
    with_link(connect(reach)?, |link| {
        let hello = link.session.hello.clone();
        if hello.state == "not_owner" || hello.mode == "none" {
            return Err(
                "this phone has no keys enrolled yet; enrol it first with `quitlock enrol`".into(),
            );
        }
        let status = PhoneStatus::parse(&link.session.request("status")?);
        another_partner_possible(&status)?;
        let (owners, _) = enrolled_keys(link)?;
        if !owners.contains(&owner.public_key) {
            return Err(format!(
                "your key '{}' is not an owner key on this phone",
                owner.name
            )
            .into());
        }
        let created = now_ms()?;
        let invite = Invite {
            device_id: device_id_of(&link.session.hello)?,
            owner_keys: owners,
            created,
            expires: created + invite::LIFETIME_MS,
        };
        let path = out.unwrap_or_else(|| {
            PathBuf::from(format!("quitlock-invite-{}.json", compact_time(created)))
        });
        write_new(&path, &invite.encode())?;
        let file = path.display();
        ui::ok(format!("Wrote the invite {}.", paint(Paint::Bold, &file)));
        println!("  It holds no secrets: only which phone it is for and your key's fingerprint.");
        ui::field(
            "Your key",
            paint(Paint::Bold, fingerprint(&owner.public_key)),
        );
        println!();
        ui::heading("Next");
        println!("  1. Send {file} to your partner.");
        println!("  2. They run:  quitlock partner join {file}");
        println!("     It makes their key and writes a reply file for them to send back.");
        println!("  3. You run:   quitlock partner accept <their reply file>");
        println!("  4. Over a call, compare fingerprints: theirs, and yours above.");
        println!("  The invite expires in 7 days.");
        Ok(())
    })
}

/// The partner's key: the one named, or a new one by that name.
fn partner_key(store: &KeyStore, name: &str) -> Result<Entry, AnyError> {
    match store.list()?.into_iter().find(|e| e.name == name) {
        Some(entry) => {
            println!(
                "Joining with your key '{}' (fingerprint {}).",
                paint(Paint::Bold, &entry.name),
                fingerprint(&entry.public_key)
            );
            Ok(entry)
        }
        None => {
            ui::heading("Your partner key");
            println!("This makes the key you approve changes with. It stays on this computer.");
            create_key(store, name)
        }
    }
}

/// A `key_add` for `entry` as the partner, signed by that key itself to prove it is held.
fn key_add(
    store: &KeyStore,
    entry: &Entry,
    device_id: [u8; bundle::DEVICE_ID_LEN],
    created: u64,
    expires: u64,
) -> Result<Vec<u8>, AnyError> {
    let signing_key = unlock(store, &entry.name)?;
    phone::partner_key_add(&signing_key, device_id, created, expires)
}

fn show_fingerprint(public_key: &[u8; 32]) {
    println!();
    ui::field("Fingerprint", paint(Paint::Bold, fingerprint(public_key)));
    println!();
}

/// `quitlock partner join`: in person over USB, or from an invite file.
pub fn join(
    reach: &Reach,
    store: &KeyStore,
    invite_file: Option<&Path>,
    key: &str,
    out: Option<PathBuf>,
) -> Result<(), AnyError> {
    match invite_file {
        Some(file) => join_remote(store, file, key, out),
        None => join_in_person(reach, store, key),
    }
}

fn join_in_person(reach: &Reach, store: &KeyStore, key: &str) -> Result<(), AnyError> {
    // The key comes first: making it takes a while, and over adb an armed
    // phone allows USB debugging for 5 minutes only.
    let entry = partner_key(store, key)?;
    with_link(connect(reach)?, |link| {
        let hello = link.session.hello.clone();
        if hello.state == "not_owner" || hello.mode == "none" {
            return Err("this phone has no owner enrolled yet, so it cannot take a partner".into());
        }
        let raw = link.session.request("status")?;
        let status = PhoneStatus::parse(&raw);
        if status.partner_keys.contains(&entry.public_key) {
            return Err("your key is already a partner key on this phone".into());
        }
        if status.owner_keys.contains(&entry.public_key) {
            return Err(
                "that key is an owner key on this phone; a partner uses a key of their own".into(),
            );
        }
        // A partner with a phone PIN or password and no key may add their key without the window.
        let partner_lock =
            status.partner_keys.is_empty() && phone_lock_kind(&raw, "partner").is_some();
        if !hello.partner_ready && !partner_lock {
            return Err("the phone is not waiting for a partner key. On the phone, the owner taps Add a partner, then \"With your partner's computer, in person\"; then run this again within 10 minutes.".into());
        }
        let created = now_ms()?;
        let bytes = key_add(
            store,
            &entry,
            device_id_of(&link.session.hello)?,
            created,
            created + DAY_MS,
        )?;
        let result = link.session.send_bundle(&bytes, None)?;
        report(&result)?;
        show_fingerprint(&entry.public_key);
        if result.effect.as_deref() != Some("waiting") {
            ui::ok("You are now a partner on this phone.");
        } else if partner_lock && result.needs.iter().any(|r| r == "partner") {
            println!(
                "  On the phone, tap Approve as the partner and type your phone PIN or password."
            );
            println!("  The phone shows the same fingerprint as above; check it first.");
        } else {
            println!(
                "  The phone now shows a fingerprint. Check together that it is the same as the"
            );
            println!(
                "  one above; then the owner confirms it on the phone. If they differ, cancel it there."
            );
            if !status.partner_keys.is_empty() {
                println!(
                    "  The phone has partners already: as its rule says, they approve you too, with"
                );
                println!(
                    "  `quitlock partner review` on their computer, and then it waits out the delay."
                );
            }
        }
        Ok(())
    })
}

fn join_remote(
    store: &KeyStore,
    file: &Path,
    key: &str,
    out: Option<PathBuf>,
) -> Result<(), AnyError> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let invite = Invite::parse(&bytes).map_err(|e| format!("{}: {e}", file.display()))?;
    let now = now_ms()?;
    if now >= invite.expires {
        return Err("this invite has expired; ask the owner for a new one".into());
    }
    ui::heading("Invite");
    ui::field("For phone", hex::encode(invite.device_id));
    for (i, owner) in invite.owner_fingerprints().into_iter().enumerate() {
        ui::field(if i == 0 { "Owner key" } else { "" }, owner);
    }
    println!("  Being the partner means a change that loosens the owner's protection needs your");
    println!(
        "  approval too. Removing you later needs both of you and waits out the phone's delay."
    );
    println!();
    let entry = partner_key(store, key)?;
    let expires = invite.expires.min(now + PARTNER_DAYS * DAY_MS);
    let reply = key_add(store, &entry, invite.device_id, now, expires)?;
    let path = out.unwrap_or_else(|| {
        PathBuf::from(format!("quitlock-partner-reply-{}.qlb", compact_time(now)))
    });
    write_new(&path, &reply)?;
    let reply_file = path.display();
    ui::ok(format!(
        "Wrote your reply {}.",
        paint(Paint::Bold, &reply_file)
    ));
    show_fingerprint(&entry.public_key);
    ui::heading("Next");
    println!("  1. Send {reply_file} back to the owner. It holds no secrets.");
    println!("  2. They run:  quitlock partner accept {reply_file}");
    println!("  3. Over a call, compare fingerprints: yours above, and the owner key above.");
    println!(
        "  {}",
        paint(
            Paint::Dim,
            "You cannot see the phone from here: only checking it in person once proves it\n  is really the owner's phone and that you are its partner."
        )
    );
    Ok(())
}

/// `quitlock partner accept`: the owner enrols a remote partner from their reply.
pub fn accept(
    reach: &Reach,
    store: &KeyStore,
    file: &Path,
    key: Option<&str>,
) -> Result<(), AnyError> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let (partner, parsed) = phone::check_reply(&bytes)?;
    if now_ms()? >= parsed.expires {
        return Err(
            "this reply has expired; ask your partner to run `quitlock partner join` again".into(),
        );
    }
    let owner = pick_key(store, key)?;
    with_link(connect(reach)?, |link| {
        if device_id_of(&link.session.hello)? != parsed.device_id {
            return Err("this reply was made for a different phone".into());
        }
        let status = PhoneStatus::parse(&link.session.request("status")?);
        another_partner_possible(&status)?;
        if status.partner_keys.contains(&partner) {
            return Err("that key is already a partner key on this phone".into());
        }
        ui::heading("Enrol a partner");
        ui::field("Partner key", paint(Paint::Bold, fingerprint(&partner)));
        println!(
            "  From then on, every change that loosens protection, every app update, owner key"
        );
        println!("  change and exit needs your partner's approval as well as yours. Removing the");
        println!("  partner later needs both of you and waits out the phone's delay.");
        println!();
        println!("  Before you go on, ask your partner to read out their fingerprint.");
        if !confirm("Is it exactly the fingerprint above? Type yes to enrol them:")? {
            return Err("not enrolled; nothing was signed".into());
        }
        if !status.partner_keys.is_empty() {
            println!(
                "  The phone has partners already: as its rule says, they approve this too, and it"
            );
            println!("  waits out the phone's delay.");
        }
        let signing_key = unlock(store, &owner.name)?;
        let signed = bundle::add_signature(&bytes, &signing_key)?;
        report(&link.session.send_bundle(&signed, None)?)?;
        Ok(())
    })
}

/// Whether the phone can take another partner key; why not, when it cannot.
fn another_partner_possible(status: &PhoneStatus) -> Result<(), AnyError> {
    if status.partner_keys.len() as u64 >= quitlock_core::rule::MAX_PARTNERS {
        return Err("this phone has 10 partners, the most it can have. Remove one first with `quitlock partner remove`.".into());
    }
    if !status.partner_keys.is_empty() && status.partner_lock.is_some() {
        return Err("the phone's partner has a phone PIN or password. A phone PIN or password belongs to one partner, so it must be cleared before another partner joins: `quitlock phone-secret allow --partner` clears it; then leave it unset.".into());
    }
    Ok(())
}

/// `quitlock partner list`: the phone's partners and its rule.
pub fn list(link: &mut quitlock_core::link::Link, store: &KeyStore) -> Result<(), AnyError> {
    let status = PhoneStatus::parse(&link.session.request("status")?);
    if !status.has_keys() {
        return Err("this phone has no keys enrolled yet".into());
    }
    let local = keys::local_keys(store)?;
    ui::heading("Partners");
    if !status.partnered() {
        println!(
            "  None: solo mode. To add one, see `quitlock partner invite` and `quitlock partner join`."
        );
        return Ok(());
    }
    for key in &status.partner_keys {
        let name = local
            .iter()
            .find(|l| &l.public_key == key)
            .map(|l| format!("  {}", paint(Paint::Green, &l.label)))
            .unwrap_or_default();
        println!("  {}{name}", fingerprint(key));
    }
    if status.partner_keys.is_empty() {
        println!("  One partner, with a phone PIN or password and no key.");
    } else if status.partner_lock.is_some() {
        println!("  The partner also has a phone PIN or password.");
    }
    if let Some(rule) = status.rule_in_force() {
        let delay = status
            .delay_tier
            .as_deref()
            .and_then(quitlock_core::config::tier_duration_of)
            .unwrap_or("out the delay");
        println!();
        for line in rule.describe(Some((status.partner_keys.len() as u64).max(1)), delay) {
            println!("  {line}");
        }
        println!(
            "  {}",
            paint(Paint::Dim, "Change it with `quitlock partner rule`.")
        );
    }
    Ok(())
}

/// Show the bundle `bytes`, ask the partner to approve it, and return it
/// with their signature added. An error when they do not.
fn approve(
    store: &KeyStore,
    bytes: &[u8],
    partner: &Entry,
    phone_owners: &[[u8; 32]],
) -> Result<Vec<u8>, AnyError> {
    let summary = phone::summarise_for_approval(bytes, keys::local_keys(store)?, phone_owners)?;
    println!("{}", paint(Paint::Dim, "You are asked to approve this:"));
    println!();
    print!("{}", summary.text);
    println!();
    if let Some(why) = phone::approval_refusal(&summary, partner) {
        return Err(why.into());
    }
    if !summary.needs_partner {
        ui::info(
            "This change does not need your approval: the owner's alone is enough. Signing it does no harm.",
        );
    }
    println!(
        "You would sign with your key '{}' (fingerprint {}).",
        paint(Paint::Bold, &partner.name),
        fingerprint(&partner.public_key)
    );
    println!(
        "Approving does not skip the phone's delay unless the phone's rule lets enough approvals"
    );
    println!("apply it at once; until then, the change can be cancelled on the phone.");
    if !confirm("Approve this change? Type yes to sign:")? {
        return Err("not approved; nothing was signed".into());
    }
    let signing_key = unlock(store, &partner.name)?;
    Ok(bundle::add_signature(bytes, &signing_key)?)
}

/// `quitlock partner review`: in person, approve the change waiting on the phone.
pub fn review(reach: &Reach, store: &KeyStore, key: Option<&str>) -> Result<(), AnyError> {
    let partner = pick_key(store, key)?;
    with_link(connect(reach)?, |link| {
        let (owners, enrolled) = enrolled_keys(link)?;
        if enrolled.is_empty() {
            return Err("this phone has no partner key. If you have a phone PIN or password, approve on the phone; or add a key with `quitlock partner join`.".into());
        }
        if !enrolled.contains(&partner.public_key) {
            return Err(format!(
                "your key '{}' is not a partner key on this phone",
                partner.name
            )
            .into());
        }
        let Some(waiting) = phone::fetch_waiting(link)? else {
            ui::ok("Nothing is waiting for approval on the phone.");
            return Ok(());
        };
        let bytes = waiting.bytes;
        if !waiting.needs.iter().any(|r| r == "partner") {
            let summary = inspect::summarise(&bytes, &keys::local_keys(store)?, now_ms()?)?;
            print!("{}", summary.text);
            println!();
            ui::info(
                "This change does not wait for you: the owner still has to approve it on the phone.",
            );
            return Ok(());
        }
        let signed = approve(store, &bytes, &partner, &owners)?;
        report(&link.session.send_bundle(&signed, None)?)?;
        Ok(())
    })
}

/// `quitlock partner sign`: remotely, add the partner's signature to a file.
pub fn sign(
    store: &KeyStore,
    file: &Path,
    key: Option<&str>,
    out: Option<PathBuf>,
) -> Result<(), AnyError> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let partner = pick_key(store, key)?;
    let (envelope, _) = Envelope::decode(&bytes).map_err(|e| {
        format!(
            "{} is not a QuitLock bundle QuitLock can read: {e}",
            file.display()
        )
    })?;
    if envelope.signatures.is_empty() {
        return Err(
            "this bundle carries no signature yet. The owner signs it first, then sends it to you."
                .into(),
        );
    }
    let signed = approve(store, &bytes, &partner, &[])?;
    let target = match out {
        Some(path) => {
            write_new(&path, &signed)?;
            path
        }
        None => {
            replace_file(file, &signed)?;
            file.to_path_buf()
        }
    };
    ui::ok(format!(
        "Approved: added your signature to {}.",
        paint(Paint::Bold, target.display())
    ));
    println!(
        "  Send it back to the owner. They run:  quitlock send {}",
        target.display()
    );
    Ok(())
}

/// `quitlock phone-secret allow`: a key of a role clears that role's phone
/// secret, so a new one can be set on the phone within 10 minutes.
pub fn allow_phone_secret(
    reach: &Reach,
    store: &KeyStore,
    partner: bool,
    key: Option<&str>,
    to_file: Option<PathBuf>,
) -> Result<(), AnyError> {
    let signer = unlocked(store, key)?;
    let role = if partner { "partner" } else { "owner" };
    with_link(connect(reach)?, |link| {
        let hello = link.session.hello.clone();
        if hello.state == "not_owner" || hello.mode == "none" {
            return Err("this phone has no keys enrolled yet".into());
        }
        let (owners, partner_key) = enrolled_keys(link)?;
        let holds = if partner {
            partner_key.contains(&signer.entry.public_key)
        } else {
            owners.contains(&signer.entry.public_key)
        };
        if !holds {
            return Err(format!(
                "your key '{}' is not the {role} key on this phone; this must be signed by a {role} key",
                signer.entry.name
            )
            .into());
        }
        ui::heading("Replace a forgotten phone PIN or password");
        println!("  This clears the {role}'s phone PIN or password, if there is one, at once. For");
        println!("  the next 10 minutes a new one can be set on the phone, under People.");
        println!(
            "  {}",
            paint(
                Paint::Yellow,
                "Whoever holds the phone in those 10 minutes could set it: do this only while\n  you are with the phone."
            )
        );
        sign_and_deliver(
            link,
            Some(&signer),
            Outgoing {
                bundle_type: BundleType::PhoneSecretAllow,
                body: Value::object([("role", Value::string(role))]),
                apk: None,
                needs_partner: false,
                ask_first: false,
            },
            to_file.as_deref(),
        )?;
        Ok(())
    })
}
