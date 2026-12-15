//! `quitlock phone-secret send`: make a key's PIN or password that person's
//! phone PIN or password too. The phone gets only an Argon2id hash, in a
//! signed bundle sent over the connection; it is never written to a file.
//! `quitlock enrol` (and so `setup` and `provision`) sends the owner's at once
//! after enrolling. See docs/src/design/authorisation.md, "Phone secrets".

use quitlock_core::bundle::{DEVICE_ID_LEN, Role};
use quitlock_core::keystore::KeyStore;
use quitlock_core::link::{Link, Reach};
use quitlock_core::phone::{self, device_id_of, enrolled_keys};
use quitlock_core::phone_secret::Hashed;
use zeroize::Zeroizing;

use crate::ui::{self, Paint, paint};
use crate::{AnyError, Signer, connect, pick_key, unlock_with_secret, with_link};

/// `quitlock phone-secret send [--partner]`: unlock the key, then send the
/// hash of the PIN or password just typed as that role's phone secret.
pub fn send(
    reach: &Reach,
    store: &KeyStore,
    partner: bool,
    key: Option<&str>,
) -> Result<(), AnyError> {
    let role = if partner { Role::Partner } else { Role::Owner };
    let entry = pick_key(store, key)?;
    println!(
        "Your key '{}' will set the {}'s phone PIN or password. Type its PIN or password:",
        paint(Paint::Bold, &entry.name),
        role.as_str()
    );
    let (key, secret) = unlock_with_secret(store, &entry.name)?;
    let signer = Signer { entry, key };
    with_link(connect(reach)?, |link| {
        let hello = link.session.hello.clone();
        if hello.state == "not_owner" || hello.mode == "none" {
            return Err("this phone has no keys enrolled yet. Enrol first (`quitlock setup`); that sends the owner's phone PIN or password too.".into());
        }
        let (owners, partner_keys) = enrolled_keys(link)?;
        let holds = match role {
            Role::Owner => owners.contains(&signer.entry.public_key),
            Role::Partner => partner_keys.contains(&signer.entry.public_key),
        };
        if !holds {
            return Err(format!(
                "your key '{}' is not a {} key on this phone, so it cannot set the {}'s phone PIN or password",
                signer.entry.name,
                role.as_str(),
                role.as_str()
            )
            .into());
        }
        if role == Role::Partner && partner_keys.len() != 1 {
            return Err("this phone has more than one partner. A partner's phone PIN or password would not say whose it is, so partners approve with their keys.".into());
        }
        let device_id = device_id_of(&link.session.hello)?;
        deliver(link, &signer, device_id, role, &secret)
    })
}

/// Send [secret] as [role]'s phone secret over [link], signed by [signer],
/// to the phone with [device_id]. Called by [send], and by `enrol` right
/// after an enrolment, which clears the phone's secrets.
pub fn deliver(
    link: &mut Link,
    signer: &Signer,
    device_id: [u8; DEVICE_ID_LEN],
    role: Role,
    secret: &Zeroizing<String>,
) -> Result<(), AnyError> {
    let hashed = ui::spin("Hashing the PIN or password for the phone", || Hashed::of(secret))
        .map_err(|why| format!("{why}. Rebuild the key from its recovery phrase under a new PIN or password (`quitlock key restore`), then try again"))?;
    phone::send_phone_secret(link, &signer.key, device_id, role, &hashed)?;
    ui::ok(format!(
        "The {}'s phone PIN or password is now the same as the key's. Use it on the phone to approve changes or request exit.",
        role.as_str()
    ));
    Ok(())
}
