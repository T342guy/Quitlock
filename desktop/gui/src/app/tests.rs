//! The whole window, driven as a person would: clicks and typing, with a
//! phone made up for each test (no phone or adb needed). Also checks every
//! page shows only characters its fonts have and names every field for
//! screen readers (egui_kittest does both on every frame).

use std::path::Path;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use quitlock_core::cjson::Value;
use quitlock_core::invite::Invite;
use quitlock_core::keys;
use quitlock_core::keystore::KeyStore;
use quitlock_core::phone;
use quitlock_core::status::{Pending, Waiting};
use quitlock_core::watch::Snapshot;

use super::*;
use crate::demo::phone_state;
use crate::keymaker::tests::{type_into, wait_until};

pub(super) const PASSWORD: &str = "correct horse battery";

pub(super) fn window(store: &KeyStore, page: Page, theme: egui::Theme) -> Harness<'static, App> {
    let store = KeyStore::at(store.dir());
    Harness::builder()
        .with_size([1080.0, 820.0])
        .with_theme(theme)
        .build_eframe(move |cc| App::with_store(&cc.egui_ctx, Some(page), store))
}

/// Show `snap` as if it had just been read over a connection.
pub(super) fn connect_to(h: &mut Harness<'_, App>, snap: Box<Snapshot>) {
    h.state_mut().show_phone(snap);
    h.run_steps(4);
}

pub(super) fn click(h: &mut Harness<'_, App>, label: &str) {
    // Bring it into view first: a click lands where it is drawn.
    h.get_by_label(label).scroll_to_me();
    h.run_steps(4);
    h.get_by_label(label).click();
    h.run_steps(4);
}

/// Type the PIN or password into the open key dialog and press its button.
pub(super) fn unlock_with(h: &mut Harness<'_, App>, secret: &str, verb: &str) {
    let field = h.get_by_role(egui::accesskit::Role::PasswordInput);
    field.focus();
    field.type_text(secret);
    h.run_steps(4);
    click(h, verb);
}

fn wait_for_label(h: &mut Harness<'_, App>, label: &str) {
    wait_until(h, label, |h| h.query_by_label_contains(label).is_some());
}

/// Make a new key in the key form on screen, and check its phrase.
fn make_key_in_form(h: &mut Harness<'_, App>, first_field: usize, action: &str) {
    type_into(h, first_field + 1, PASSWORD);
    type_into(h, first_field + 2, PASSWORD);
    click(h, action);
    wait_for_label(h, "Write down your recovery phrase");
    // The words are on screen: read them back from the grid.
    let words: Vec<String> = h
        .query_all_by_role(egui::accesskit::Role::Label)
        .filter_map(|n| n.value())
        .filter_map(|v| {
            let (n, word) = v.trim().split_once("  ")?;
            Some((n.trim().parse::<usize>().ok()?, word.trim().to_string()))
        })
        .collect::<std::collections::BTreeMap<_, _>>()
        .into_values()
        .collect();
    assert_eq!(words.len(), 24, "the 24 words are shown");
    let asked: Vec<usize> = h
        .query_all_by_role(egui::accesskit::Role::Label)
        .filter_map(|n| n.value()?.strip_prefix("Word ")?.parse().ok())
        .collect();
    for (n, position) in asked.iter().enumerate() {
        type_into(h, n, &words[position - 1]);
    }
    click(h, "My copy is right");
}

#[test]
fn every_page_draws_in_both_themes() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let (owner, _) = keys::create(&store, "mine", PASSWORD.as_bytes()).unwrap();
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        for (page, _, _) in PAGES {
            // Not connected.
            let mut h = window(&store, page, theme);
            h.run_steps(4);
            // Connected to a busy phone: armed, partnered, a countdown and
            // a change waiting, a self-check problem.
            connect_to(
                &mut h,
                phone_state(|hello, s| {
                    hello.build = "dev".into();
                    s.state = "armed".into();
                    s.mode = "partner".into();
                    s.owner_keys = vec![owner.public_key];
                    s.partner_keys = vec![[7; 32], [8; 32]];
                    s.rule = Some(quitlock_core::rule::Rule {
                        delayed: 1,
                        at_once: 2,
                        tighten: 0,
                    });
                    s.owner_lock = Some("pin".into());
                    s.partner_lock = Some("password".into());
                    s.self_check = Some(vec!["Private DNS is off".into()]);
                    s.pending = Some(Pending {
                        kind: "config".into(),
                        remaining_ms: Some(3_600_000),
                        deadline: Some(1_900_000_000_000),
                    });
                    s.waiting = Some(Waiting {
                        kind: "exit".into(),
                        approved: vec!["owner".into()],
                        needs: vec!["partner".into()],
                        expires: Some(1_900_000_000_000),
                        approved_partners: vec![[7; 32]],
                        partners_needed: 1,
                    });
                }),
            );
            // And one waiting for a partner key.
            connect_to(
                &mut h,
                phone_state(|hello, s| {
                    hello.partner_ready = true;
                    s.owner_keys = vec![[9; 32]];
                }),
            );
        }
    }
}

#[test]
fn setup_makes_a_key_and_checks_its_phrase() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let mut h = window(&store, Page::Setup, egui::Theme::Light);
    h.run_steps(4);
    // No keys yet: making one is the choice.
    make_key_in_form(&mut h, 0, "Next");
    wait_for_label(&mut h, "Get the phone ready");
    let listed = store.list().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "my-key");
    // The window lists it, and setup holds it unlocked for the enrolment.
    assert_eq!(h.state().keys, listed);
    // Back to the first step: the new key is the one chosen.
    click(&mut h, "Back");
    h.get_by_label("Use a key on this computer");
}

#[test]
fn the_recovery_phrase_shows_only_with_the_right_password() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let (_, key) = keys::create(&store, "mine", PASSWORD.as_bytes()).unwrap();
    let mut h = window(&store, Page::People, egui::Theme::Dark);
    h.run_steps(4);
    click(&mut h, "Recovery phrase…");
    unlock_with(&mut h, "not the password", "Unlock and show");
    wait_for_label(&mut h, "Wrong PIN or password");
    assert!(h.state().phrase.is_none());
    unlock_with(&mut h, PASSWORD, "Unlock and show");
    wait_until(&mut h, "the phrase", |h| h.state().phrase.is_some());
    let (name, words) = h.state().phrase.clone().unwrap();
    assert_eq!(name, "mine");
    assert_eq!(*words, *quitlock_core::phrase::of(&key));
    h.run_steps(4);
    h.get_by_label("Recovery phrase of 'mine'");
    click(&mut h, "Close");
    assert!(h.state().phrase.is_none());
}

#[test]
fn a_partner_far_away_joins_from_an_invite() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path().join("keys"));
    let owner = quitlock_core::keyfile::generate().unwrap();
    let now = quitlock_core::files::now_ms().unwrap();
    let invite = Invite {
        device_id: [5; 16],
        owner_keys: vec![owner.verifying_key().to_bytes()],
        created: now,
        expires: now + quitlock_core::invite::LIFETIME_MS,
    };
    let invite_file = dir.path().join("invite.json");
    std::fs::write(&invite_file, invite.encode()).unwrap();

    let mut h = window(&store, Page::People, egui::Theme::Light);
    h.run_steps(4);
    h.state_mut()
        .chosen(&invite_file, FileUse::Open(Opening::Invite));
    h.run_steps(4);
    h.get_by_label("Join from an invite");
    // No key on this computer: a new one is made for it.
    make_key_in_form(&mut h, 0, "Write my reply");
    wait_until(&mut h, "the reply to save", |h| {
        h.state().file_picker.is_some()
    });

    // Save it where the picker would.
    let reply_file = dir.path().join("reply.qlb");
    let (_, use_) = h.state_mut().file_picker.take().unwrap();
    h.state_mut().chosen(&reply_file, use_);
    h.run_steps(4);
    let banner = h.state().banner.as_ref().unwrap();
    assert!(
        banner.good && banner.text.contains("Send it back to the owner"),
        "{}",
        banner.text
    );

    // The owner's side accepts it: it is for that phone and signed by the
    // partner's new key, which is now on this computer.
    let reply = std::fs::read(&reply_file).unwrap();
    let (partner, payload) = phone::check_reply(&reply).unwrap();
    assert_eq!(payload.device_id, [5; 16]);
    let keys = store.list().unwrap();
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0].public_key, partner);
    assert!(payload.expires <= invite.expires);
}

#[test]
fn joining_in_person_signs_with_the_chosen_key() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    keys::create(&store, "partner", PASSWORD.as_bytes()).unwrap();
    let mut h = window(&store, Page::People, egui::Theme::Light);
    h.run_steps(4);
    connect_to(
        &mut h,
        phone_state(|hello, s| {
            hello.partner_ready = true;
            s.owner_keys = vec![[9; 32]];
        }),
    );
    h.get_by_label("Join as the partner, in person");
    // The first partner may approve on the phone too: ticked by default.
    h.get_by_label(PHONE_PIN_BOX);
    click(&mut h, "Join as the partner");
    assert!(matches!(
        h.state().key_dialog,
        Some((_, Then::JoinInPerson { phone_pin: true }))
    ));
    unlock_with(&mut h, PASSWORD, "Unlock and join");
    // The made-up connection is not real, so the job finds no phone: what
    // matters is that it was asked for, with the key unlocked.
    wait_until(&mut h, "the job's answer", |h| h.state().banner.is_some());
    let banner = h.state().banner.as_ref().unwrap();
    assert!(banner.text.contains("not connected"), "{}", banner.text);
}

#[test]
fn a_key_waiting_on_the_phone_replaces_the_join_form() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let (partner, _) = keys::create(&store, "partner", PASSWORD.as_bytes()).unwrap();
    let mut h = window(&store, Page::People, egui::Theme::Light);
    h.run_steps(4);
    // Still waiting for a partner key, with one already sent.
    let waiting_key = || {
        phone_state(|hello, s| {
            hello.partner_ready = true;
            s.owner_keys = vec![[9; 32]];
            s.waiting = Some(Waiting {
                kind: "key_add".into(),
                approved: vec!["partner".into()],
                needs: vec!["owner".into()],
                expires: Some(1_900_000_000_000),
                approved_partners: Vec::new(),
                partners_needed: 0,
            });
        })
    };
    connect_to(&mut h, waiting_key());
    assert!(h.query_by_label("Join as the partner").is_none());
    h.get_by_label("A change is waiting on the phone");

    // Sent from here: it says whose key it is and what happens next.
    h.state_mut().people.joined(partner.public_key, None);
    connect_to(&mut h, waiting_key());
    h.get_by_label("Your key is waiting on the phone");
    h.get_by_label(&format!(
        "Sent your key, fingerprint {}.",
        quitlock_core::inspect::fingerprint(&partner.public_key)
    ));
    h.get_by_label_contains("the owner confirms it there");
}

const PHONE_PIN_BOX: &str = "Also approve on the phone itself, with my key's PIN or password";

#[test]
fn the_phone_pin_at_joining_is_for_a_first_partner_and_can_be_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    keys::create(&store, "partner", PASSWORD.as_bytes()).unwrap();
    let mut h = window(&store, Page::People, egui::Theme::Light);
    h.run_steps(4);
    connect_to(
        &mut h,
        phone_state(|hello, s| {
            hello.partner_ready = true;
            s.owner_keys = vec![[9; 32]];
        }),
    );
    click(&mut h, PHONE_PIN_BOX);
    click(&mut h, "Join as the partner");
    assert!(matches!(
        h.state().key_dialog,
        Some((_, Then::JoinInPerson { phone_pin: false }))
    ));
    h.state_mut().key_dialog = None;

    // A second partner: a phone PIN or password is for a single partner.
    connect_to(
        &mut h,
        phone_state(|hello, s| {
            hello.partner_ready = true;
            s.mode = "partner".into();
            s.owner_keys = vec![[9; 32]];
            s.partner_keys = vec![[3; 32]];
        }),
    );
    h.get_by_label("Join as the partner, in person");
    assert!(h.query_by_label(PHONE_PIN_BOX).is_none());
}

#[test]
fn request_exit_asks_first_then_for_the_key() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let (owner, _) = keys::create(&store, "mine", PASSWORD.as_bytes()).unwrap();
    let mut h = window(&store, Page::Phone, egui::Theme::Light);
    h.run_steps(4);
    connect_to(
        &mut h,
        phone_state(|_, s| {
            s.state = "armed".into();
            s.owner_keys = vec![owner.public_key];
        }),
    );
    click(&mut h, "Request exit…");
    h.get_by_label("Request exit?");
    click(&mut h, "Cancel");
    assert!(h.state().key_dialog.is_none());
    click(&mut h, "Request exit…");
    click(&mut h, "Request exit");
    h.get_by_label("Sign the exit");
    assert!(matches!(
        h.state().key_dialog,
        Some((
            _,
            Then::Deliver(Deliver {
                bundle_type: quitlock_core::bundle::BundleType::Exit,
                needs_partner: false,
                save: false,
                ..
            })
        ))
    ));
}

/// The update fixture: a signed release APK of version 1.2.3 (core's tests/fixtures/README.md).
fn update_apk() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../core/tests/fixtures/signed-release-1.2.3.apk.bin")
}

/// Whether this build refused [update_apk] for its signature. The release
/// workflow runs these tests with the release certificate's hash compiled
/// in, and the test APK is signed with a test key: such a build refuses it
/// before checking anything else, as a release program must.
fn refused_for_its_signature(h: &mut Harness<'_, App>) -> bool {
    if quitlock_core::apk::release_cert_sha256().is_none() {
        return false;
    }
    wait_for_label(h, "This APK cannot update the phone");
    h.get_by_label_contains("not signed with the release certificate");
    true
}

#[test]
fn an_update_from_a_file_is_checked_then_signed() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let (owner, _) = keys::create(&store, "mine", PASSWORD.as_bytes()).unwrap();
    let mut h = window(&store, Page::Phone, egui::Theme::Light);
    h.run_steps(4);
    connect_to(
        &mut h,
        phone_state(|hello, s| {
            hello.app_version = "1.2.2".into();
            s.state = "armed".into();
            s.owner_keys = vec![owner.public_key];
        }),
    );
    click(&mut h, "Update from a file…");
    assert!(h.state().file_picker.is_some());
    h.state_mut().file_picker = None;
    // As the file picker hands it over.
    h.state_mut().phone.update_apk_chosen(update_apk());
    if refused_for_its_signature(&mut h) {
        return;
    }
    wait_for_label(&mut h, "Update QuitLock on the phone?");
    h.get_by_label_contains("Version 1.2.2 to 1.2.3");
    click(&mut h, "Update");
    h.get_by_label("Sign the update");
    let Some((_, Then::Deliver(deliver))) = &h.state().key_dialog else {
        panic!("the key dialog should be open to sign the update");
    };
    assert_eq!(
        deliver.bundle_type,
        quitlock_core::bundle::BundleType::Update
    );
    assert_eq!(
        deliver.apk.as_ref().map(|a| a.len()),
        Some(std::fs::read(update_apk()).unwrap().len())
    );
    assert!(!deliver.save);
}

#[test]
fn an_older_update_is_refused_before_signing() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let (owner, _) = keys::create(&store, "mine", PASSWORD.as_bytes()).unwrap();
    let mut h = window(&store, Page::Phone, egui::Theme::Light);
    h.run_steps(4);
    connect_to(
        &mut h,
        phone_state(|hello, s| {
            hello.app_version = "2.0.0".into();
            s.state = "armed".into();
            s.owner_keys = vec![owner.public_key];
        }),
    );
    h.state_mut().phone.update_apk_chosen(update_apk());
    if refused_for_its_signature(&mut h) {
        return;
    }
    wait_for_label(&mut h, "This APK cannot update the phone");
    h.get_by_label_contains("older than the phone's 2.0.0");
    assert!(h.query_by_label("Update QuitLock on the phone?").is_none());
    assert!(h.state().key_dialog.is_none());
}

#[test]
fn a_suspended_browser_can_be_allowed_from_the_phone_page() {
    use quitlock_core::status::SuspendedApp;
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let mut h = window(&store, Page::Phone, egui::Theme::Light);
    h.run_steps(4);
    let app = |package: &str, reason: &str| SuspendedApp {
        package: package.into(),
        reason: reason.into(),
        label: None,
    };
    connect_to(
        &mut h,
        phone_state(|_, s| {
            s.state = "armed".into();
            s.suspended = vec![
                app("com.example.browser", "browser"),
                app("com.example.blocked", "blocklist"),
            ];
        }),
    );
    h.get_by_label("Suspended apps");
    h.get_by_label("com.example.blocked");
    // Only the browser can be allowed here: a blocklisted app comes off the blocklist instead.
    assert_eq!(h.query_all_by_label("Allow…").count(), 1);
    click(&mut h, "Allow…");
    assert_eq!(h.state().page, Page::Settings);
    h.get_by_label_contains("Added com.example.browser to Allowed browsers");
    let draft = h.state().settings.draft().unwrap();
    assert!(draft.browser_allowlist.contains("com.example.browser"));
}

/// Ask to close the window, as its close button does, and run one frame.
/// True if the app held the close back.
fn ask_to_close(h: &mut Harness<'_, App>) -> bool {
    h.input_mut()
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .expect("the harness has a root viewport")
        .events
        .push(egui::ViewportEvent::Close);
    h.step();
    h.output().viewport_output[&egui::ViewportId::ROOT]
        .commands
        .iter()
        .any(|c| matches!(c, egui::ViewportCommand::CancelClose))
}

#[test]
fn closing_while_work_runs_asks_first() {
    use super::closing::Closing;
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let mut h = window(&store, Page::Phone, egui::Theme::Light);
    h.run_steps(4);
    assert!(!ask_to_close(&mut h), "nothing runs: the window closes");

    // A job the watch has not answered yet.
    h.state_mut().jobs.insert(7);
    assert!(ask_to_close(&mut h), "a job runs: the close is held back");
    h.run_steps(2);
    h.get_by_label("Close QuitLock now?");
    h.get_by_label_contains("still talking to the phone");
    click(&mut h, "Cancel");
    assert_eq!(h.state().closing, Closing::No);
    assert!(h.query_by_label("Close QuitLock now?").is_none());

    // The job ends while the question is up: stay open to show the outcome.
    assert!(ask_to_close(&mut h));
    h.state_mut().jobs.clear();
    h.run_steps(2);
    assert_eq!(h.state().closing, Closing::No);
    assert!(h.query_by_label("Close QuitLock now?").is_none());

    h.state_mut().jobs.insert(8);
    assert!(ask_to_close(&mut h));
    h.run_steps(2);
    click(&mut h, "Close anyway");
    assert_eq!(h.state().closing, Closing::Anyway);
    assert!(!ask_to_close(&mut h), "closing anyway lets the window go");
}

#[cfg(target_os = "linux")]
#[test]
fn a_connection_without_usb_access_offers_the_udev_rule() {
    use quitlock_core::aoa::Access;
    use quitlock_core::udev::NO_ACCESS;
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let mut h = window(&store, Page::Phone, egui::Theme::Light);
    h.run_steps(4);
    {
        let app = h.state_mut();
        app.conn = Conn::Lost(format!("{NO_ACCESS}. Allow it with a udev rule."));
        // What a Samsung phone that this user may not open looks like.
        app.phone.usb().checked(Access::Denied(vec![0x04e8]), true);
    }
    h.run_steps(4);
    h.get_by_label("Allow USB access");
    h.get_by_label_contains("ATTR{idVendor}==\"04e8\"");
    h.get_by_label_contains("allow it below");
    click(&mut h, "Allow USB access…");
    h.get_by_label("Write the udev rule?");
    // Not "Write the rule": that would run pkexec on this computer.
    click(&mut h, "Cancel");
    assert!(h.query_by_label("Write the udev rule?").is_none());

    // With no pkexec, the commands to type instead.
    h.state_mut().phone.usb().checked(Access::NoPhone, false);
    h.run_steps(4);
    assert!(h.query_by_label("Allow USB access…").is_none());
    h.get_by_label_contains("sudo udevadm control --reload-rules");

    // Connected again: the card goes.
    h.state_mut().conn = Conn::Connecting(None);
    h.run_steps(4);
    assert!(h.query_by_label("Allow USB access").is_none());
}

#[test]
fn a_refresh_keeps_what_is_being_typed_in_settings() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let mut h = window(&store, Page::Settings, egui::Theme::Light);
    h.run_steps(4);
    connect_to(&mut h, phone_state(|_, _| {}));
    // Type into the first list's field (blocked apps), without adding it.
    let rect = h
        .get_by_role_and_label(egui::accesskit::Role::TextInput, "Blocked apps")
        .rect();
    let mut fields: Vec<_> = h
        .query_all_by_role(egui::accesskit::Role::TextInput)
        .collect();
    fields.sort_by(|a, b| a.rect().top().total_cmp(&b.rect().top()));
    let target = fields
        .iter()
        .position(|f| f.rect() == rect)
        .expect("the blocked apps field");
    drop(fields);
    type_into(&mut h, target, "com.example.game");
    // The phone is read again, unchanged.
    connect_to(&mut h, phone_state(|_, _| {}));
    assert!(
        h.query_all_by_role(egui::accesskit::Role::TextInput)
            .any(|f| f.value().as_deref() == Some("com.example.game")),
        "the half-typed entry is still there"
    );
}

#[test]
fn a_service_is_blocked_in_one_step() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let mut h = window(&store, Page::Settings, egui::Theme::Light);
    h.run_steps(4);
    connect_to(&mut h, phone_state(|_, s| s.state = "armed".into()));
    h.get_by_label("Block a service");
    click(&mut h, "Block Bluesky");
    let draft = h.state().settings.draft().unwrap();
    assert!(draft.app_blocklist.contains("xyz.blueskyweb.app"));
    assert!(draft.url_blocklist.contains("bsky.app"));
    // Its button is gone, the others stay, and the review shows only tightening.
    h.get_by_label("✔ Bluesky");
    assert!(h.query_by_label("Block Bluesky").is_none());
    h.get_by_label("Block Reddit");
    assert!(h.query_all_by_label("tightens").count() > 0);
    assert_eq!(h.query_all_by_label("loosens").count(), 0);
}

#[test]
fn a_key_file_is_copied_out_and_in_once() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path().join("a"));
    let (entry, _) = keys::create(&store, "mine", PASSWORD.as_bytes()).unwrap();
    let mut h = window(&store, Page::People, egui::Theme::Light);
    h.run_steps(4);
    let copy = dir.path().join("My Key (backup).qlkey");
    h.state_mut().chosen(&copy, FileUse::Export(entry.clone()));
    assert!(h.state().banner.as_ref().unwrap().good);

    // On another computer: imported under a name made from the file's.
    let other = KeyStore::at(dir.path().join("b"));
    let mut h2 = window(&other, Page::People, egui::Theme::Light);
    h2.run_steps(4);
    h2.state_mut()
        .chosen(&copy, FileUse::Open(Opening::KeyFile));
    let banner = h2.state().banner.as_ref().unwrap();
    assert!(banner.good, "{}", banner.text);
    let listed = other.list().unwrap();
    assert_eq!(listed[0].name, "my-key-backup");
    assert_eq!(listed[0].public_key, entry.public_key);
    // It keeps its PIN or password.
    keys::unlock(&other, "my-key-backup", PASSWORD.as_bytes()).unwrap();
    // A second time, it is refused: the key is there already.
    h2.state_mut()
        .chosen(&copy, FileUse::Open(Opening::KeyFile));
    let banner = h2.state().banner.as_ref().unwrap();
    assert!(
        !banner.good && banner.text.contains("already"),
        "{}",
        banner.text
    );
    // Not a key file at all.
    let junk = dir.path().join("junk.qlkey");
    std::fs::write(&junk, b"not a key").unwrap();
    h2.state_mut()
        .chosen(&junk, FileUse::Open(Opening::KeyFile));
    assert!(!h2.state().banner.as_ref().unwrap().good);
    assert_eq!(other.list().unwrap().len(), 1);
}

#[test]
fn key_names_from_file_names() {
    assert_eq!(key_name_from(Path::new("My Key (2).qlkey")), "my-key-2");
    assert_eq!(key_name_from(Path::new("ÄÖ.qlkey")), "imported");
    assert_eq!(key_name_from(Path::new("ok_name.qlkey")), "ok_name");
}

/// A phone with three partners, none of them on this computer, and a rule
/// that lets all three make a loosening change apply at once.
fn three_partners(owner: [u8; 32]) -> Box<Snapshot> {
    phone_state(|_, s| {
        s.state = "armed".into();
        s.mode = "partner".into();
        s.owner_keys = vec![owner];
        s.partner_keys = vec![[7; 32], [8; 32], [9; 32]];
        s.rule = Some(quitlock_core::rule::Rule {
            delayed: 1,
            at_once: 3,
            tighten: 0,
        });
    })
}

#[test]
fn several_partners_are_listed_and_one_can_be_removed() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let (owner, _) = keys::create(&store, "mine", PASSWORD.as_bytes()).unwrap();
    let mut h = window(&store, Page::People, egui::Theme::Dark);
    h.run_steps(4);
    connect_to(&mut h, three_partners(owner.public_key));
    for key in [[7u8; 32], [8; 32], [9; 32]] {
        h.get_by_label_contains(&quitlock_core::inspect::fingerprint(&key));
    }
    h.get_by_label("What your partners decide");
    h.get_by_label_contains("needs you and any 1 partner");
    h.get_by_label_contains("With you and all 3 partners, it applies at once.");
    h.get_by_label("Add another partner");

    let remove = h.get_all_by_label("Remove…").count();
    assert_eq!(remove, 3, "a Remove button for each partner");
    h.get_all_by_label("Remove…").nth(1).unwrap().scroll_to_me();
    h.run_steps(4);
    h.get_all_by_label("Remove…").nth(1).unwrap().click();
    h.run_steps(4);
    h.get_by_label("Remove this partner?");
    // All three partners could make it apply at once: they sign a file first.
    click(&mut h, crate::dialogs::SAVE_FOR_PARTNERS);
    let Some((_, Then::Deliver(deliver))) = &h.state().key_dialog else {
        panic!("the key is asked for");
    };
    assert_eq!(
        deliver.bundle_type,
        quitlock_core::bundle::BundleType::PartnerRemove
    );
    assert!(deliver.save && deliver.needs_partner);
    assert_eq!(
        deliver.body.get("public_key"),
        Some(&Value::string("08".repeat(32)))
    );
}

#[test]
fn a_stricter_rule_needs_only_the_owner() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let (owner, _) = keys::create(&store, "mine", PASSWORD.as_bytes()).unwrap();
    let mut h = window(&store, Page::People, egui::Theme::Light);
    h.run_steps(4);
    connect_to(&mut h, three_partners(owner.public_key));
    click(&mut h, "Change this…");
    // As if the steppers were turned: two partners to loosen.
    h.state_mut().people.rule_edit = Some(quitlock_core::rule::Rule {
        delayed: 2,
        at_once: 3,
        tighten: 0,
    });
    h.run_steps(4);
    h.get_by_label_contains("needs you and any 2 of the 3 partners");
    h.get_by_label_contains("applies at once with your key alone");
    click(&mut h, "Send the new rule…");
    h.get_by_label("Change what your partners decide?");
    click(&mut h, "Send the new rule");
    let Some((_, Then::Deliver(deliver))) = &h.state().key_dialog else {
        panic!("the key is asked for");
    };
    assert_eq!(deliver.bundle_type, quitlock_core::bundle::BundleType::Rule);
    assert!(!deliver.needs_partner && !deliver.save);
    assert!(h.state().people.rule_edit.is_none(), "the editor closes");

    // Fewer partners to make it apply at once asks less of them: they approve.
    click(&mut h, "Cancel");
    click(&mut h, "Change this…");
    h.state_mut().people.rule_edit = Some(quitlock_core::rule::Rule {
        delayed: 1,
        at_once: 2,
        tighten: 0,
    });
    h.run_steps(4);
    h.get_by_label_contains("always waits out the delay, however many approve");
}

/// Never presses Connect: that would look for a real phone.
#[test]
fn looking_for_the_phone_stops_after_two_minutes() {
    use std::time::Duration;
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let mut h = window(&store, Page::Phone, egui::Theme::Light);
    h.run_steps(4);
    h.state_mut().conn = Conn::Lost("no phone found over USB".into());
    h.state_mut()
        .search
        .started_ago(search::SEARCH_LIMIT - Duration::from_secs(10));
    h.run_steps(4);
    assert!(
        matches!(h.state().conn, Conn::Lost(_)),
        "still looking before the limit"
    );

    h.state_mut()
        .search
        .started_ago(search::SEARCH_LIMIT + Duration::from_secs(1));
    h.run_steps(4);
    assert!(matches!(h.state().conn, Conn::Idle), "stopped at the limit");
    h.get_by_label("Stopped looking for the phone after 2 minutes");
    h.get_by_label("No phone found over USB.");

    // The next search forgets why the last one stopped.
    h.state_mut().search.restart();
    h.run_steps(4);
    assert!(
        h.query_by_label("Stopped looking for the phone after 2 minutes")
            .is_none()
    );
}

#[test]
fn looking_goes_on_while_only_usb_access_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let mut h = window(&store, Page::Phone, egui::Theme::Light);
    h.run_steps(4);
    let why = format!("{} (permission denied)", quitlock_core::udev::NO_ACCESS);
    h.state_mut().conn = Conn::Lost(why);
    h.state_mut().search.started_ago(search::SEARCH_LIMIT * 3);
    h.run_steps(4);
    assert!(
        matches!(h.state().conn, Conn::Lost(_)),
        "a replug after writing the udev rule still connects by itself"
    );
}

/// The approval bar reads as one sentence: who approved, who still must.
#[test]
fn the_approval_bar_says_who_approved() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let first: String = quitlock_core::inspect::fingerprint(&[7; 32])
        .chars()
        .take(9)
        .collect();
    let said = format!(
        "2 of 3 approvals: approved by the owner and partner {first}; still needs 1 more partner."
    );
    for page in [Page::Phone, Page::Approvals] {
        let mut h = window(&store, page, egui::Theme::Light);
        h.run_steps(4);
        connect_to(&mut h, crate::demo::phone("partners").unwrap());
        h.get_by_label(&said);
    }
}

/// An exit for the demo phone, signed by each of `keys`, in a file.
fn exit_file(dir: &Path, keys: &[&ed25519_dalek::SigningKey]) -> std::path::PathBuf {
    let mut id = [0u8; 16];
    hex::decode_to_slice("00112233445566778899aabbccddeeff", &mut id).unwrap();
    let body = Value::object::<String>([]);
    let mut bytes = phone::seal(
        id,
        None,
        quitlock_core::bundle::BundleType::Exit,
        body,
        true,
    )
    .unwrap()
    .bytes;
    for key in keys {
        bytes = quitlock_core::bundle::add_signature(&bytes, key).unwrap();
    }
    let path = dir.join(format!("exit-{}.qlb", keys.len()));
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn a_change_files_signatures_are_marked_in_characters_the_fonts_have() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path().join("keys"));
    let (_, owner) = keys::create(&store, "mine", PASSWORD.as_bytes()).unwrap();
    let mut h = window(&store, Page::Approvals, egui::Theme::Light);
    h.run_steps(4);
    // egui_kittest fails on any character the fonts lack.
    let signed = exit_file(dir.path(), &[&owner]);
    h.state_mut()
        .chosen(&signed, FileUse::Open(Opening::Bundle));
    h.run_steps(4);
    h.get_by_label_contains("✔ valid (your key 'mine')");

    let mut bytes = std::fs::read(&signed).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    let tampered = dir.path().join("tampered.qlb");
    std::fs::write(&tampered, bytes).unwrap();
    h.state_mut()
        .chosen(&tampered, FileUse::Open(Opening::Bundle));
    h.run_steps(4);
    h.get_by_label_contains("× INVALID (your key 'mine')");
}

#[test]
fn a_change_file_offers_only_what_can_be_done_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path().join("keys"));
    let (_, owner) = keys::create(&store, "mine", PASSWORD.as_bytes()).unwrap();
    let partner = quitlock_core::keyfile::generate().unwrap();
    let mut h = window(&store, Page::Approvals, egui::Theme::Light);
    h.run_steps(4);
    let open = |h: &mut Harness<'_, App>, path: &Path| {
        h.state_mut().chosen(path, FileUse::Open(Opening::Bundle));
        h.run_steps(4);
    };

    // Unsigned: nothing to approve, and no phone to send it to yet.
    open(&mut h, &exit_file(dir.path(), &[]));
    h.get_by_label("A change in a file");
    h.get_by_label_contains("It carries no signature yet");
    assert!(h.query_by_label("Approve with 'mine'").is_none());
    h.get_by_label("To send it to the phone, connect to it.");

    // Signed by someone else: this computer's key may approve it.
    open(&mut h, &exit_file(dir.path(), &[&partner]));
    h.get_by_label("Approve with 'mine'");

    // Signed by this computer's key already, and the phone it is for is
    // connected: sending is what is left.
    connect_to(&mut h, crate::demo::phone("partners").unwrap());
    open(&mut h, &exit_file(dir.path(), &[&partner, &owner]));
    assert!(h.query_by_label("Approve with 'mine'").is_none());
    h.get_by_label("Send it to the phone");
}

#[test]
fn people_says_whose_phone_pin_is_on_the_phone() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let (owner, _) = keys::create(&store, "mine", PASSWORD.as_bytes()).unwrap();
    let mut h = window(&store, Page::People, egui::Theme::Light);
    h.run_steps(4);
    connect_to(
        &mut h,
        phone_state(|_, s| {
            s.mode = "partner".into();
            s.owner_keys = vec![owner.public_key];
            s.partner_keys = vec![[3; 32]];
            s.owner_lock = Some("password".into());
        }),
    );
    h.get_by_label("on the phone (a password)");
    h.get_by_label("not on the phone: approved from a computer only");
}
