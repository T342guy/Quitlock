//! The Wi-Fi link (docs/src/protocol/wifi.md): reaching the phone over the
//! local network, as a peer, with nothing in between (docs/src/design/invariants.md,
//! "No third-party services"). The computer finds the phone by its device ID,
//! proves itself with a link certificate signed by an enrolled key, and then
//! carries the same frames as over USB, encrypted.

pub mod dial;
pub mod linkcert;
pub mod links;
pub mod noise;
pub mod probe;
mod search;

use crate::Error;
use crate::keys::Signer;
use crate::link::Link;
use crate::phone::enrolled_keys;
use links::Links;

/// The UDP port probes go to, and the TCP port the phone listens on when it is free.
pub const PORT: u16 = 45617;

/// Set this computer up to reach the connected phone over Wi-Fi, as `signer`,
/// one of the phone's owner or partner keys. The key is needed only now: it
/// signs a certificate for this computer, kept in `links`.
pub fn set_up(link: &mut Link, links: &Links, signer: &Signer) -> Result<(), Error> {
    if link.session.hello.wifi_key.is_none() {
        return Err(
            "the QuitLock app on this phone is older than Wi-Fi connections. Update it first."
                .into(),
        );
    }
    let (owners, partners) = enrolled_keys(link)?;
    if !owners
        .iter()
        .chain(&partners)
        .any(|k| k == &signer.entry.public_key)
    {
        return Err(format!(
            "the phone does not know your key '{}'. Use the key you enrolled on it, or joined it with as a partner.",
            signer.entry.name
        )
        .into());
    }
    links.set_up(&link.session.hello, &signer.key)
}
