//! `quitlock update`: sign and send a new version of the app, from a file or
//! a GitHub release (docs/src/guide/everyday.md, "Updating the app").

use std::path::PathBuf;

use quitlock_core::bundle::BundleType;
use quitlock_core::cjson::Value;
use quitlock_core::keys::Signer;
use quitlock_core::link::Reach;
use quitlock_core::phone::{Outgoing, pull_config};
use quitlock_core::release::ApkSource;

use crate::ui::{self, Paint, paint};
use crate::{AnyError, Offline, connect, deliver_offline, sign_and_deliver, with_link};

pub(crate) fn fetch_from_github(repo: &str, tag: Option<&str>) -> Result<ApkSource, AnyError> {
    use quitlock_core::release::Progress;
    quitlock_core::release::fetch_from_github(repo, tag, &mut |progress| match progress {
        Progress::PreRelease { .. } => ui::warn(progress.text()),
        Progress::Verified { .. } => ui::ok(progress.text()),
        _ => ui::waiting(progress.text()),
    })
}

pub(crate) fn update(
    reach: &Reach,
    owner: Option<&Signer>,
    source: ApkSource,
    to_file: Option<PathBuf>,
    offline: Option<Offline>,
) -> Result<(), AnyError> {
    let apk = source.apk;
    let facts = quitlock_core::release::update_facts(&apk)?;
    let (signer, hash) = (facts.signer, facts.sha256);
    ui::heading("App update");
    ui::field("From", &source.label);
    ui::field("Size", format!("{} bytes", apk.len()));
    ui::field("SHA-256", hex::encode(hash));
    ui::field("Signed by", format!("certificate {}", hex::encode(signer)));
    match facts.release_signed {
        Some(true) => ui::field(
            "",
            paint(Paint::Green, "✓ the QuitLock release certificate"),
        ),
        Some(false) => ui::field(
            "",
            paint(Paint::Red, "NOT the QuitLock release certificate"),
        ),
        None => {
            ui::warn("this CLI was built without the release certificate, so it cannot tell who");
            eprintln!(
                "         signed the APK. The phone still refuses an APK not signed like the app it has."
            );
        }
    }
    let body = Value::object([
        ("apk_sha256", Value::string(hex::encode(hash))),
        ("apk_size", Value::Int(apk.len() as u64)),
    ]);
    if let Some(offline) = offline {
        return deliver_offline(&offline, owner, BundleType::Update, body, Some(&apk));
    }

    with_link(connect(reach)?, |link| {
        let hello = link.session.hello.clone();
        if hello.state == "not_owner" || hello.mode == "none" {
            return Err("this phone has no keys enrolled; there is nothing to sign an update for. Enrol it first with `quitlock enrol`.".into());
        }
        if hello.build == "release" && facts.release_signed == Some(false) {
            return Err("the phone runs the release build, and this APK is not signed with the release certificate. The phone would refuse it.".into());
        }
        if hello.build == "dev" {
            ui::warn("a dev build is marked test-only, and Android does not let a test-only app");
            eprintln!(
                "         update itself. The phone will accept this update, but the install will"
            );
            eprintln!(
                "         fail when it runs. To update a dev build, use `adb install -t -r` instead."
            );
        }
        let armed = hello.state == "armed";
        if armed {
            let current = pull_config(link)?;
            ui::info(format!(
                "The phone is armed, so the update waits out its delay: {}.",
                paint(Paint::Yellow, current.delay_text())
            ));
            println!("  It can be cancelled on the phone until then.");
        } else {
            ui::info(
                "The phone is not armed, so the update installs at once and the app restarts.",
            );
        }
        let result = sign_and_deliver(
            link,
            owner,
            Outgoing {
                bundle_type: BundleType::Update,
                body,
                apk: Some(&apk),
                needs_partner: hello.mode == "partner",
                ask_first: armed,
            },
            to_file.as_deref(),
        )?;
        if result.is_some_and(|r| r.effect.as_deref() == Some("immediate")) {
            ui::info(
                "The phone is installing it now. QuitLock restarts on the phone when it is done.",
            );
        }
        Ok(())
    })
}
