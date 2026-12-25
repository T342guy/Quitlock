//! "Block a service" on the Settings page and in setup: a service's app and
//! its web sites, added to the blocked lists in one step to review and send
//! (docs/src/guide/content-in-apps.md).

use eframe::egui::{self, RichText};
use quitlock_core::config::Config;
use quitlock_core::services::KNOWN;

use crate::theme::{self, Weight};

/// The card, with a button for each service `draft` does not block yet.
pub fn ui(ui: &mut egui::Ui, draft: &mut Config) {
    theme::island(ui, |ui| {
        theme::title(ui, "Block a service");
        theme::muted(
            ui,
            "The DNS filter cannot tell adult posts on social media from the others, so a service is blocked as a whole. This adds its app to Blocked apps and its web sites to Blocked sites, which work in Chrome and Vivaldi. To unblock it, remove them there: on an armed phone, that waits out the delay.",
        );
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for service in KNOWN {
                if service.is_blocked(draft) {
                    let p = theme::palette(ui.ctx());
                    ui.label(
                        RichText::new(format!("✔ {}", service.name))
                            .color(p.held.text)
                            .semibold(),
                    );
                } else if theme::secondary(ui, &format!("Block {}", service.name), true) {
                    service.block(draft);
                    // Not which one: it is the user's own choice, not yet sent.
                    tracing::info!(
                        apps = service.packages.len(),
                        sites = service.sites.len(),
                        "a service added to the blocked lists, to review"
                    );
                }
            }
        });
    });
}
