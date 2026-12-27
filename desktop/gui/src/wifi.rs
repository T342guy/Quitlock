//! Wi-Fi in the window (docs/src/guide/desktop-app.md, "Without a cable"):
//! the Phone page's card that sets this computer up, and the way to a phone
//! that the search does not find, by its address.

use eframe::egui::{self, RichText};
use quitlock_core::files::now_ms;
use quitlock_core::keystore::Entry;
use quitlock_core::link::Via;
use quitlock_core::watch::Snapshot;
use quitlock_core::wifi::dial::parse_address;
use quitlock_core::wifi::links::{Links, Setup};

use crate::app::{Conn, Intent, Shared, Then};
use crate::theme::{self, Weight};

/// What this computer's own list of phones on Wi-Fi says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    /// How it stands with the phone last read.
    pub setup: Setup,
    /// A phone is set up here, so one may be found without a cable.
    pub any: bool,
}

impl Seen {
    pub fn read(links: &Links, snap: Option<&Snapshot>) -> Seen {
        // A file that cannot be read says so when connecting.
        let any = links.all().is_ok_and(|phones| !phones.is_empty());
        let setup = snap.map_or(Setup::Unsupported, |snap| {
            let s = &snap.status;
            let on = s.wifi_on(snap.config.as_ref());
            let enrolled = [s.owner_keys.as_slice(), s.partner_keys.as_slice()].concat();
            links.setup(&snap.hello, on, &enrolled, now_ms().unwrap_or(0))
        });
        Seen { setup, any }
    }
}

/// The phone's keys that are on this computer: any of them may set it up.
fn keys_here(shared: &Shared) -> Vec<Entry> {
    let mut keys = shared.owner_keys_here();
    for key in shared.partner_keys_here() {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

/// The card on the Phone page, for a phone that can do it.
pub fn card(ui: &mut egui::Ui, shared: &Shared, intents: &mut Vec<Intent>) {
    let setup = shared.wifi.setup;
    if setup == Setup::Unsupported {
        return;
    }
    theme::island(ui, |ui| {
        let p = theme::palette(ui.ctx());
        theme::title(ui, "Wi-Fi");
        let ready = shared.connected() && !shared.busy;
        let keys = keys_here(shared);
        match setup {
            Setup::Off => {
                theme::muted(
                    ui,
                    "This computer can also connect without the cable, while QuitLock is open on the phone. It is off.",
                );
                if shared.snap.is_some_and(|s| s.status.wifi.is_some()) {
                    theme::muted(
                        ui,
                        "Turn it on from the phone: Settings, Extras, Connect over Wi-Fi.",
                    );
                } else if shared.owner_keys_here().is_empty() {
                    theme::muted(ui, "The phone's owner can turn it on.");
                } else if theme::secondary(ui, "Turn it on in Settings…", ready) {
                    intents.push(Intent::TurnOnWifi);
                }
            }
            Setup::Ready => {
                let by_wifi = matches!(shared.conn, Conn::Connected(Via::Wifi));
                ui.label(
                    RichText::new(if by_wifi {
                        "Connected without a cable."
                    } else {
                        "This computer is set up."
                    })
                    .color(p.held.text)
                    .semibold(),
                );
                theme::muted(
                    ui,
                    "Open QuitLock on the phone, on the same network as this computer, and it connects without the cable.",
                );
                if theme::secondary(ui, "Forget on this computer", ready) {
                    intents.push(Intent::ForgetWifi);
                }
            }
            Setup::NotLinked | Setup::Stale => {
                if setup == Setup::Stale {
                    ui.label(
                        RichText::new("The phone no longer takes this computer over Wi-Fi.")
                            .color(p.waiting.text)
                            .semibold(),
                    );
                }
                if keys.is_empty() {
                    theme::muted(
                        ui,
                        "It is on, but none of the phone's keys is on this computer to set it up with.",
                    );
                    return;
                }
                theme::muted(
                    ui,
                    "It is on. Set this computer up once, with your key, and it can connect without the cable.",
                );
                if theme::secondary(ui, "Set up this computer…", ready) {
                    intents.push(Intent::Unlock {
                        keys,
                        title: "Set up Wi-Fi on this computer".into(),
                        explain: "Your key vouches for this computer, so the phone answers it over Wi-Fi. Changes to the phone still need your key each time.".into(),
                        then: Then::LinkWifi,
                    });
                }
            }
            Setup::Unsupported => {}
        }
    });
}

/// The way to a phone set up here that a search does not find.
#[derive(Default)]
pub struct Finder {
    open: bool,
    address: String,
}

impl Finder {
    /// Shown under the way to connect, when a phone is set up here.
    pub fn ui(&mut self, ui: &mut egui::Ui, shared: &Shared, intents: &mut Vec<Intent>) {
        if !shared.wifi.any {
            return;
        }
        let p = theme::palette(ui.ctx());
        ui.add_space(6.0);
        if !self.open {
            self.open = ui
                .link("Not found on Wi-Fi? Type the phone's address")
                .clicked();
            return;
        }
        let label = ui.label(RichText::new("The phone's address").semibold());
        theme::muted(
            ui,
            "QuitLock shows it on the phone, under Computer, while it is open.",
        );
        ui.horizontal(|ui| {
            let field = ui
                .add(
                    theme::line_edit(&mut self.address)
                        .hint_text("192.168.1.20")
                        .desired_width(200.0),
                )
                .labelled_by(label.id);
            let typed = parse_address(&self.address);
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let go = theme::secondary(ui, "Connect", typed.is_ok());
            if let (Ok(address), true) = (&typed, go || enter) {
                intents.push(Intent::ConnectAt(*address));
            }
        });
        if !self.address.trim().is_empty()
            && let Err(why) = parse_address(&self.address)
        {
            ui.label(
                RichText::new(crate::phone::capitalised(&why.to_string())).color(p.loosening.text),
            );
        }
    }
}
