//! Writing a bundle for a phone this computer cannot reach, from its device
//! ID (`--to-file` with `--device-id`).
//! See docs/src/design/connecting.md, "File fallback".

use std::path::{Path, PathBuf};

use quitlock_core::bundle::{self, BundleType};
use quitlock_core::cjson::Value;
use quitlock_core::files::write_new;
use quitlock_core::keys::Signer;

use crate::AnyError;
use crate::ui;

/// A device ID as the phone shows it: 32 hex characters.
pub(crate) fn parse_device_id(text: &str) -> Result<[u8; bundle::DEVICE_ID_LEN], AnyError> {
    let cleaned: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let mut id = [0u8; bundle::DEVICE_ID_LEN];
    hex::decode_to_slice(&cleaned, &mut id).map_err(|_| {
        format!(
            "--device-id must be {} hex characters, as the phone shows it",
            bundle::DEVICE_ID_LEN * 2
        )
    })?;
    Ok(id)
}

/// A phone to write a bundle for without connecting: its device ID and the file.
pub(crate) struct Offline {
    device_id: [u8; bundle::DEVICE_ID_LEN],
    path: PathBuf,
}

pub(crate) fn offline_target(
    to_file: Option<&Path>,
    device_id: Option<&str>,
) -> Result<Option<Offline>, AnyError> {
    match (to_file, device_id) {
        (Some(path), Some(id)) => Ok(Some(Offline {
            device_id: parse_device_id(id)?,
            path: path.to_path_buf(),
        })),
        _ => Ok(None),
    }
}

/// Sign `outgoing` for a phone this computer cannot reach and write it to a
/// file, for importing on the phone. What the phone will make of it (at
/// once, after the delay, or waiting for a partner) is shown there.
pub(crate) fn deliver_offline(
    offline: &Offline,
    signer: Option<&Signer>,
    bundle_type: BundleType,
    body: Value,
    apk: Option<&[u8]>,
) -> Result<(), AnyError> {
    // Whether a partner must approve is not known here, so the file is made
    // to last as long as one that needs a partner.
    let sealed = quitlock_core::phone::seal(
        offline.device_id,
        signer.map(|s| &s.key),
        bundle_type,
        body,
        true,
    )?;
    write_new(&offline.path, &sealed.with_apk(apk))?;
    ui::ok(format!(
        "Wrote the bundle to {}, without connecting to the phone. It expires in {}.",
        offline.path.display(),
        sealed.lifetime_text()
    ));
    println!("  Copy it to the phone and use Import bundle from file in QuitLock; the phone says");
    println!("  what it does with it. If the phone has partners, they can approve it there, or");
    println!("  sign this file first with `quitlock partner sign`.");
    Ok(())
}
