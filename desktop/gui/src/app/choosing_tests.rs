//! Choose apps, driven as a person would, on made-up phones.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use quitlock_core::config::Config;
use quitlock_core::keystore::KeyStore;
use quitlock_core::status::SuspendedApp;
use quitlock_core::watch::Snapshot;

use super::tests::{click, connect_to, window};
use super::*;
use crate::demo::{phone, phone_state};
use crate::keymaker::tests::wait_until;

const PAGE: Page = Page::Phone;

fn open(store: &KeyStore) -> Harness<'static, App> {
    let mut h = window(store, PAGE, egui::Theme::Dark);
    h.run_steps(4);
    h
}

fn has(h: &Harness<'_, App>, label: &str) -> bool {
    h.query_by_label_contains(label).is_some()
}

fn draft(h: &Harness<'_, App>) -> Config {
    h.state().settings.draft().unwrap().clone()
}

fn older(edit: impl FnOnce(&mut PhoneStatus)) -> Box<Snapshot> {
    phone_state(|hello, status| {
        hello.apps = false;
        status.state = "armed".into();
        edit(status);
    })
}

#[test]
fn apps_are_blocked_and_allowed_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = open(&KeyStore::at(dir.path()));
    h.state_mut().show_demo(phone("armed").unwrap());
    h.run_steps(4);
    click(&mut h, "Choose apps…");
    assert!(
        !has(&h, "Settings, Came with the phone"),
        "the phone needs it"
    );
    assert!(
        !has(&h, "Firefox, Play Store"),
        "it does not run: under Allow"
    );
    // Two apps of one name show which is which.
    assert!(has(&h, "Notes, Play Store · com.example.notes"));

    click(&mut h, "Instagram, Play Store");
    assert!(has(&h, "Applies at once: it only tightens."));
    click(&mut h, "Allow");
    click(
        &mut h,
        "Firefox, Play Store · a browser QuitLock cannot manage",
    );
    assert!(has(&h, "allowing loosens."));
    let choices = h.get_by_label("Undo Block Instagram").rect();
    let button = h.get_by_label("Add to review").rect();
    assert!(
        button.top() > choices.bottom(),
        "under the choices, not on them"
    );
    assert_eq!(
        draft(&h),
        Config::default_config(),
        "not before Add to review"
    );

    click(&mut h, "Add to review");
    let draft = draft(&h);
    assert!(draft.app_blocklist.contains("com.instagram.android"));
    assert!(draft.browser_allowlist.contains("org.mozilla.firefox"));
    assert!(draft.app_allowlist.is_empty());
    assert!(h.state().page == Page::Settings && h.state().choosing.is_none());

    // Open again, the choices are still there to take back.
    click(&mut h, "Choose apps…");
    click(&mut h, "Undo Block Instagram");
    click(&mut h, "Undo Allow Firefox");
    click(&mut h, "Add to review");
    assert_eq!(
        h.state().settings.draft().unwrap().clone(),
        Config::default_config()
    );
}

#[test]
fn closing_leaves_the_settings_alone() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = open(&KeyStore::at(dir.path()));
    h.state_mut().show_demo(phone("armed").unwrap());
    h.run_steps(4);
    click(&mut h, "Choose apps…");
    click(&mut h, "Instagram, Play Store");
    // A click beside the window is easily a slip.
    h.drag_at(egui::pos2(6.0, 400.0));
    h.run_steps(1);
    h.drop_at(egui::pos2(6.0, 400.0));
    h.run_steps(4);
    assert!(h.state().choosing.is_some());
    click(&mut h, "Close");
    assert!(h.state().choosing.is_none());
    assert_eq!(draft(&h), Config::default_config());
}

#[test]
fn an_older_phone_is_not_asked_and_takes_package_ids() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = open(&KeyStore::at(dir.path()));
    let snap = older(|s| {
        s.suspended = vec![SuspendedApp {
            package: "org.mozilla.firefox".into(),
            reason: "browser".into(),
            label: None,
        }];
    });
    connect_to(&mut h, snap);
    click(&mut h, "Choose apps…");
    assert!(has(&h, "too old to list its apps"));
    click(&mut h, "Reddit, com.reddit.frontpage");
    let field = h.get_by_label("Package ID");
    field.focus();
    field.type_text("com.android.settings");
    h.run_steps(4);
    click(&mut h, "Block it");
    assert!(has(&h, "The phone needs that app"));

    click(&mut h, "Allow");
    click(&mut h, "Firefox, a browser QuitLock cannot manage");
    click(&mut h, "Add to review");
    let draft = draft(&h);
    assert_eq!(
        draft.app_blocklist.iter().collect::<Vec<_>>(),
        ["com.reddit.frontpage"]
    );
    assert!(draft.browser_allowlist.contains("org.mozilla.firefox"));
}

#[test]
fn a_lost_connection_is_said_in_the_window() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = open(&KeyStore::at(dir.path()));
    // Shown as connected, with nothing behind it: the request cannot run.
    connect_to(&mut h, phone("armed").unwrap());
    click(&mut h, "Choose apps…");
    wait_until(&mut h, "the reason", |h| {
        has(h, "The apps could not be read")
    });
    assert!(h.state().banner.is_none(), "nothing was being sent");
    click(&mut h, "Try again");
    wait_until(&mut h, "the reason, again", |h| {
        has(h, "The apps could not be read")
    });
}
