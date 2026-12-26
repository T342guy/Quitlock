//! Setting this computer up for the phone over Wi-Fi, and forgetting it
//! ([`crate::wifi`] draws it).

use quitlock_core::phone::device_id_of;

use super::*;

impl App {
    /// Read again how it stands with Wi-Fi: the phone or the list changed.
    pub(super) fn look_at_wifi(&mut self) {
        self.wifi = crate::wifi::Seen::read(&Links::beside(&self.store), self.snap.as_deref());
    }

    pub(super) fn wifi_linked(&mut self, result: Result<(), String>) {
        self.look_at_wifi();
        self.banner = Some(match result {
            Ok(()) => Banner {
                good: true,
                text: "This computer is set up for Wi-Fi. Unplug the phone and open QuitLock on it, and this app connects by itself.".into(),
            },
            Err(why) => {
                tracing::warn!(%why, "not set up for Wi-Fi");
                Banner {
                    good: false,
                    text: format!("Not set up: {why}"),
                }
            }
        });
    }

    pub(super) fn forget_wifi(&mut self) {
        let Some(snap) = &self.snap else { return };
        let forgotten =
            device_id_of(&snap.hello).and_then(|id| Links::beside(&self.store).forget(&id));
        self.look_at_wifi();
        self.banner = Some(match forgotten {
            Ok(_) => Banner {
                good: true,
                text: "Forgotten. This computer needs the cable again.".into(),
            },
            Err(e) => Banner {
                good: false,
                text: format!("Not forgotten: {e}"),
            },
        });
    }
}
