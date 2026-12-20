//! `quitlock update`: sign and send a new version of the app, from a file or
//! a GitHub release (docs/src/guide/everyday.md, "Updating the app").

use std::path::PathBuf;

use quitlock_core::bundle::BundleType;
use quitlock_core::cjson::Value;
use quitlock_core::keys::Signer;
use quitlock_core::link::Reach;
use quitlock_core::phone::{Outgoing, pull_config};
use quitlock_core::release::{ApkSource, UpdateFacts};
use quitlock_core::update::{self, Compared};

use crate::ui::{self, Paint, paint};
use crate::{AnyError, Offline, connect, deliver_offline, sign_and_deliver, with_link};

pub(crate) fn fetch_from_github(repo: &str, tag: Option<&str>) -> Result<ApkSource, AnyError> {
    quitlock_core::release::fetch_from_github(repo, tag, &mut show)
}

/// The release matching this CLI's version, or the latest with a warning: for setting a phone up.
pub(crate) fn fetch_matching(repo: &str) -> Result<ApkSource, AnyError> {
    quitlock_core::release::fetch_matching(repo, &mut show)
}

fn show(progress: quitlock_core::release::Progress) {
    use quitlock_core::release::Progress;
    match progress {
        Progress::PreRelease { .. } | Progress::NoMatch { .. } => ui::warn(progress.text()),
        Progress::Verified { .. } => ui::ok(progress.text()),
        _ => ui::waiting(progress.text()),
    }
}

pub(crate) fn update(
    reach: &Reach,
    owner: Option<&Signer>,
    source: ApkSource,
    to_file: Option<PathBuf>,
    offline: Option<Offline>,
    reinstall: bool,
) -> Result<(), AnyError> {
    let apk = source.apk;
    let facts = quitlock_core::release::update_facts(&apk)?;
    ui::heading("App update");
    ui::field("From", &source.label);
    show_facts(&apk, &facts);
    let body = Value::object([
        ("apk_sha256", Value::string(hex::encode(facts.sha256))),
        ("apk_size", Value::Int(apk.len() as u64)),
    ]);
    if let Some(offline) = offline {
        return deliver_offline(&offline, owner, BundleType::Update, body, Some(&apk));
    }

    with_link(connect(reach)?, |link| {
        let hello = link.session.hello.clone();
        // Everything the phone would refuse, refused here before signing.
        let plan = update::plan(&apk, &hello)?;
        ui::field("Version", plan.versions());
        match plan.compared {
            Compared::Newer => {}
            Compared::Same if reinstall => {
                ui::warn("the phone already has this version; sending it again (--reinstall).")
            }
            Compared::Same => {
                return Err(format!(
                    "the phone already has version {}. To send it again anyway, add --reinstall.",
                    plan.phone_version
                )
                .into());
            }
            Compared::Unknown => ui::warn(
                "one of the two versions is not a release number, so they cannot be compared. The phone still refuses an older one.",
            ),
        }
        if plan.ahead_of_this_program {
            ui::warn(format!(
                "this CLI is version {}; update it too, from the same release.",
                env!("CARGO_PKG_VERSION")
            ));
        }
        let armed = hello.state == "armed";
        // QuitLock 1.0.0-rc1 and earlier make an update wait on an armed
        // phone; later versions install it at once.
        let waits = armed && plan.loosens;
        if waits {
            let current = pull_config(link)?;
            ui::info(format!(
                "The phone is armed, and its QuitLock {} makes an update wait out its delay: {}.",
                plan.phone_version,
                paint(Paint::Yellow, current.delay_text())
            ));
            println!(
                "  It can be cancelled on the phone until then. Later versions install updates at once."
            );
        } else {
            ui::info("The update installs at once and the app restarts.");
        }
        let result = sign_and_deliver(
            link,
            owner,
            Outgoing {
                bundle_type: BundleType::Update,
                body,
                apk: Some(&apk),
                needs_partner: plan.loosens && hello.mode == "partner",
                ask_first: waits,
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

/// What the APK is: size, hash, version and signer.
fn show_facts(apk: &[u8], facts: &UpdateFacts) {
    ui::field("Size", format!("{} bytes", apk.len()));
    ui::field("SHA-256", hex::encode(facts.sha256));
    if let Ok(manifest) = quitlock_core::apk::manifest(apk) {
        ui::field(
            "APK version",
            manifest.version_name.as_deref().unwrap_or("not stated"),
        );
    }
    ui::field(
        "Signed by",
        format!("certificate {}", hex::encode(facts.signer)),
    );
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
}
