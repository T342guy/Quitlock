//! `quitlock exit request`: sign an exit, which waits out the delay on an
//! armed phone (docs/src/guide/leaving.md).

use std::path::PathBuf;

use quitlock_core::bundle::BundleType;
use quitlock_core::cjson::Value;
use quitlock_core::keystore::KeyStore;
use quitlock_core::link::Reach;
use quitlock_core::phone::{Outgoing, pull_config};

use crate::ui::{self, Paint, paint};
use crate::{
    AnyError, Offline, connect, deliver_offline, go_ahead, sign_and_deliver, signer, with_link,
};

pub(crate) fn exit_request(
    reach: &Reach,
    store: &KeyStore,
    key: Option<&str>,
    to_file: Option<PathBuf>,
    offline: Option<Offline>,
    draft: bool,
) -> Result<(), AnyError> {
    let owner = signer(store, key, draft)?;
    if let Some(offline) = offline {
        ui::heading("Exit");
        println!("QuitLock will undo all of its settings and stop being the device owner. On an");
        println!(
            "armed phone it waits out the phone's delay first, and can be cancelled until then."
        );
        if !go_ahead()? {
            return Err("stopped; nothing was written".into());
        }
        let body = Value::object::<String>([]);
        return deliver_offline(&offline, owner.as_ref(), BundleType::Exit, body, None);
    }
    with_link(connect(reach)?, |link| {
        let hello = link.session.hello.clone();
        if hello.state == "not_owner" || hello.mode == "none" {
            return Err("this phone has no keys enrolled; there is nothing to sign an exit for. If it is not armed, use Remove now on the phone.".into());
        }
        ui::heading("Exit");
        println!("QuitLock will undo all of its settings and stop being the device owner.");
        if hello.state == "armed" {
            let current = pull_config(link)?;
            ui::info(format!(
                "The phone is armed, so this waits out its delay: {}.",
                paint(Paint::Yellow, current.delay_text())
            ));
            println!(
                "  It can be cancelled on the phone until then, and protection stays on meanwhile."
            );
        } else {
            ui::info("The phone is not armed, so this happens at once.");
        }
        sign_and_deliver(
            link,
            owner.as_ref(),
            Outgoing {
                bundle_type: BundleType::Exit,
                body: Value::object::<String>([]),
                apk: None,
                needs_partner: hello.mode == "partner",
                ask_first: true,
            },
            to_file.as_deref(),
        )?;
        Ok(())
    })
}
