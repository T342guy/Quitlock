//! The ways to a partner, driven as a person would: Add a partner for the
//! owner, Be someone's partner for whoever helps them, from People, the
//! Phone page and setup (docs/src/guide/partner.md).

use egui_kittest::kittest::Queryable;
use quitlock_core::keys;
use quitlock_core::keystore::KeyStore;

use super::tests::{PASSWORD, click, connect_to, window};
use super::*;
use crate::demo::phone_state;

/// The file picker is open, for this.
fn picking(h: &egui_kittest::Harness<'_, App>, wanted: fn(&Opening) -> bool) -> bool {
    matches!(&h.state().file_picker, Some((_, FileUse::Open(o))) if wanted(o))
}

#[test]
fn an_owner_is_walked_through_adding_a_partner() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let (owner, _) = keys::create(&store, "mine", PASSWORD.as_bytes()).unwrap();
    let mut h = window(&store, Page::People, egui::Theme::Light);
    h.run_steps(4);
    connect_to(
        &mut h,
        phone_state(|_, s| s.owner_keys = vec![owner.public_key]),
    );
    assert!(
        h.query_by_label("Be someone's partner").is_none(),
        "the owner adds, not joins"
    );

    click(&mut h, "Add a partner");
    h.get_by_label("Is your partner with you?");
    click(&mut h, "My partner is here");
    h.get_by_label("Add a partner in person");
    h.get_by_label_contains("they open People and tap Join as the partner");
    click(&mut h, "Back");

    click(&mut h, "My partner is far away");
    h.get_by_label("Add a partner far away");
    h.get_by_label("Write an invite…");
    click(&mut h, "Open their reply…");
    assert!(
        picking(&h, |o| matches!(o, Opening::PartnerReply)),
        "the reply is asked for"
    );
    assert!(
        h.query_by_label("Add a partner far away").is_none(),
        "the guide gives way to the reply"
    );
}

#[test]
fn someone_helping_is_walked_through_becoming_a_partner() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let mut h = window(&store, Page::People, egui::Theme::Dark);
    h.run_steps(4);
    // No phone yet, and no key: this computer could be anyone's.
    click(&mut h, "Be someone's partner");
    h.get_by_label("Are you with them and their phone?");
    click(&mut h, "We are together");
    h.get_by_label_contains("they tap Add a partner, then With your partner's computer, in person");
    click(&mut h, "Back");
    click(&mut h, "They are far away");
    click(&mut h, "Open their invite…");
    assert!(
        picking(&h, |o| matches!(o, Opening::Invite)),
        "the invite is asked for"
    );
}

#[test]
fn the_phone_page_offers_a_partner_until_there_is_one() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let (owner, _) = keys::create(&store, "mine", PASSWORD.as_bytes()).unwrap();
    let mut h = window(&store, Page::Phone, egui::Theme::Light);
    h.run_steps(4);
    connect_to(
        &mut h,
        phone_state(|_, s| s.owner_keys = vec![owner.public_key]),
    );
    click(&mut h, "Add a partner…");
    assert!(matches!(h.state().page, Page::People));
    h.get_by_label("Is your partner with you?");

    connect_to(
        &mut h,
        phone_state(|_, s| {
            s.owner_keys = vec![owner.public_key];
            s.mode = "partner".into();
            s.partner_keys = vec![[7; 32]];
        }),
    );
    h.state_mut().page = Page::Phone;
    h.run_steps(4);
    assert!(h.query_by_label("Add a partner…").is_none());
}

#[test]
fn setup_leads_a_helper_to_the_partner_guide() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let mut h = window(&store, Page::Setup, egui::Theme::Light);
    h.run_steps(4);
    h.get_by_label("Helping someone else?");
    click(&mut h, "Be someone's partner…");
    assert!(matches!(h.state().page, Page::People));
    h.get_by_label("Are you with them and their phone?");
}

#[test]
fn finishing_setup_offers_a_partner() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let mut h = window(&store, Page::Setup, egui::Theme::Dark);
    h.run_steps(4);
    h.state_mut().setup.finished("The phone is set up.");
    h.run_steps(4);
    h.get_by_label_contains("If you like, add a partner");
    click(&mut h, "Add a partner…");
    assert!(matches!(h.state().page, Page::People));
    h.get_by_label("Is your partner with you?");
}

#[test]
fn add_a_partner_tapped_after_connecting_offers_to_join_here() {
    let dir = tempfile::tempdir().unwrap();
    let store = KeyStore::at(dir.path());
    let (owner, _) = keys::create(&store, "mine", PASSWORD.as_bytes()).unwrap();
    keys::create(&store, "second", PASSWORD.as_bytes()).unwrap();
    let mut h = window(&store, Page::People, egui::Theme::Light);
    h.run_steps(4);
    connect_to(
        &mut h,
        phone_state(|_, s| s.owner_keys = vec![owner.public_key]),
    );
    assert!(h.query_by_label("Join as the partner, in person").is_none());
    // The owner taps Add a partner on the phone: the hello, read when this
    // computer connected, still says no; the next status says yes.
    connect_to(
        &mut h,
        phone_state(|hello, s| {
            assert!(!hello.partner_ready);
            s.owner_keys = vec![owner.public_key];
            s.partner_ready = Some(true);
        }),
    );
    h.get_by_label("Join as the partner, in person");
    h.get_by_label_contains("This computer holds the owner's key");
    // The second key is offered, never the phone's owner key.
    assert!(h.query_by_label_contains("Use my key second").is_some());
    assert!(h.query_by_label_contains("Use my key mine").is_none());
    assert!(h.query_by_label("Add a partner").is_none());
}
