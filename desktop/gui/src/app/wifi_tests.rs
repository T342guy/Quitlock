//! Wi-Fi in the window: turning it on, setting this computer up, and
//! connecting to an address a person types.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use quitlock_core::keys;
use quitlock_core::keystore::KeyStore;
use quitlock_core::session::Hello;
use quitlock_core::watch::Snapshot;
use quitlock_core::wifi::links::Setup;

use super::tests::{PASSWORD, click, connect_to, window};
use super::*;
use crate::demo::phone_state;
use crate::keymaker::tests::type_into;

struct Bench {
    _dir: tempfile::TempDir,
    store: KeyStore,
    owner: keys::Signer,
}

impl Bench {
    fn new() -> Bench {
        let dir = tempfile::tempdir().unwrap();
        let store = KeyStore::at(dir.path());
        let (entry, key) = keys::create(&store, "mine", PASSWORD.as_bytes()).unwrap();
        Bench {
            _dir: dir,
            store,
            owner: keys::Signer { entry, key },
        }
    }

    fn window(&self, page: Page) -> Harness<'static, App> {
        window(&self.store, page, egui::Theme::Light)
    }

    fn phone(&self, wifi: bool, edit: impl FnOnce(&mut Hello)) -> Box<Snapshot> {
        let mut snap = phone_state(|hello, s| {
            s.owner_keys = vec![self.owner.entry.public_key];
            edit(hello);
        });
        snap.config.as_mut().unwrap().wifi = wifi;
        snap
    }

    fn link(&self, hello: &Hello) {
        let links = Links::beside(&self.store);
        links.set_up(hello, &self.owner.key).unwrap();
    }
}

fn shows(h: &Harness<'_, App>, words: &str) -> bool {
    h.query_by_label_contains(words).is_some()
}

#[test]
fn a_phone_that_cannot_is_not_offered_it() {
    let bench = Bench::new();
    let older = || bench.phone(false, |hello| hello.wifi_key = None);
    let mut h = bench.window(Page::Phone);
    connect_to(&mut h, older());
    assert_eq!(h.state().wifi.setup, Setup::Unsupported);
    assert!(h.query_by_label("Wi-Fi").is_none());
    let mut h = bench.window(Page::Settings);
    connect_to(&mut h, older());
    assert!(!shows(&h, "Also connect over Wi-Fi"));
}

#[test]
fn turning_it_on_goes_through_review() {
    let bench = Bench::new();
    let mut h = bench.window(Page::Phone);
    connect_to(&mut h, bench.phone(false, |_| {}));
    click(&mut h, "Turn it on in Settings…");
    assert_eq!(h.state().page, Page::Settings);
    assert!(shows(&h, "connecting over Wi-Fi: turned on"));
    assert!(h.state().settings.draft().unwrap().wifi);
    // Unticking it again leaves nothing to send.
    click(&mut h, "Also connect over Wi-Fi");
    assert!(shows(&h, "No changes yet"));
}

/// A phone after 1.0.0-rc5 has a switch of its own, whatever its config says.
#[test]
fn a_phone_with_a_switch_is_turned_on_there() {
    let bench = Bench::new();
    let phone = |on: bool| {
        let mut snap = bench.phone(!on, |_| {});
        snap.status.wifi = Some(on);
        snap
    };
    let mut h = bench.window(Page::Phone);
    connect_to(&mut h, phone(false));
    assert!(shows(&h, "Turn it on from the phone: Settings, Extras"));
    assert!(h.query_by_label("Turn it on in Settings…").is_none());
    connect_to(&mut h, phone(true));
    assert!(shows(&h, "Set up this computer…"));
    for on in [false, true] {
        let mut h = bench.window(Page::Settings);
        connect_to(&mut h, phone(on));
        assert!(!shows(&h, "Also connect over Wi-Fi"));
    }
}

#[test]
fn a_computer_is_set_up_with_a_key_and_forgotten() {
    let bench = Bench::new();
    let phone = || bench.phone(true, |_| {});
    let mut h = bench.window(Page::Phone);
    connect_to(&mut h, phone());
    click(&mut h, "Set up this computer…");
    assert!(shows(&h, "Unlock and set up"), "the key is asked for");
    assert!(matches!(h.state().key_dialog, Some((_, Then::LinkWifi))));
    h.state_mut().key_dialog = None;

    bench.link(&phone().hello);
    h.state_mut().answer(Answer::Linked(Ok(())));
    h.run_steps(4);
    assert!(shows(&h, "This computer is set up."));
    click(&mut h, "Forget on this computer");
    assert!(shows(&h, "Set up this computer…"));
    let links = Links::beside(&bench.store);
    assert!(links.all().unwrap().is_empty());
}

#[test]
fn a_phone_with_another_key_must_be_set_up_again() {
    let bench = Bench::new();
    let phone = bench.phone(true, |_| {});
    bench.link(&phone.hello);
    let mut h = bench.window(Page::Phone);
    connect_to(
        &mut h,
        bench.phone(true, |hello| hello.wifi_key = Some([5; 32])),
    );
    assert!(shows(&h, "no longer takes this computer"));
    assert!(shows(&h, "Set up this computer…"));
}

#[test]
fn an_address_can_be_typed_once_a_phone_is_set_up() {
    let bench = Bench::new();
    let h = bench.window(Page::Phone);
    assert!(
        !shows(&h, "Type the phone's address"),
        "nothing to find yet"
    );

    bench.link(&bench.phone(true, |_| {}).hello);
    let mut h = bench.window(Page::Phone);
    h.run_steps(4);
    click(&mut h, "Not found on Wi-Fi? Type the phone's address");
    type_into(&mut h, 0, "8.8.8.8");
    h.run_steps(4);
    assert!(shows(&h, "is not on a local network"));
}
