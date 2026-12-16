//! The window's frame: the connection bar at the top and the rail of pages.

use super::*;
use crate::theme::Weight;

impl App {
    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui) -> Option<Intent> {
        let p = theme::palette(ui.ctx());
        let mut intent = None;
        ui.horizontal(|ui| {
            let (dot, text, color) = match &self.conn {
                Conn::Connected(via) => ("⚫", format!("Connected over {via}"), p.armed),
                Conn::Connecting(Some(w)) => ("○", w.clone(), p.unarmed),
                Conn::Connecting(None) => ("○", "Looking for the phone…".into(), p.unarmed),
                Conn::Lost(why) => ("○", format!("Not connected: {why}"), p.unarmed),
                Conn::Idle if self.held => ("○", "Setup is using the phone".into(), p.idle),
                Conn::Idle => ("○", "Not connected".into(), p.idle),
            };
            ui.label(RichText::new(dot).color(color).size(16.0));
            ui.add(egui::Label::new(RichText::new(text).color(color)).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.held {
                    return;
                }
                match self.conn {
                    Conn::Connected(_) => {
                        if ui
                            .add(egui::Button::new("Disconnect").min_size(Vec2::new(0.0, 36.0)).corner_radius(CornerRadius::same(8)))
                            .on_hover_text("Lets go of the phone, so the quitlock command or another program can use it.")
                            .clicked()
                        {
                            intent = Some(Intent::Disconnect);
                        }
                        if theme::secondary(ui, "⟳ Refresh", true) {
                            intent = Some(Intent::Refresh);
                        }
                    }
                    Conn::Connecting(_) | Conn::Lost(_) => {
                        ui.spinner();
                        if theme::secondary(ui, "Stop", true) {
                            intent = Some(Intent::Disconnect);
                        }
                    }
                    Conn::Idle => {
                        if theme::primary(ui, "Connect to phone", true) {
                            intent = Some(Intent::Connect);
                        }
                    }
                }
            });
        });
        intent
    }

    pub(super) fn rail(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.add(
                egui::Image::new(egui::include_image!("../../assets/icon-64.png"))
                    .fit_to_exact_size(Vec2::splat(30.0))
                    .corner_radius(7),
            );
            ui.label(RichText::new("QuitLock").size(19.0).semibold());
        });
        ui.add_space(18.0);
        let waiting = self
            .snap
            .as_ref()
            .is_some_and(|s| s.status.waiting.is_some());
        let partner_wanted = self.snap.as_ref().is_some_and(|s| s.hello.partner_ready);
        for (page, icon, name) in PAGES {
            let selected = self.page == page;
            let fill = if selected {
                p.accent.gamma_multiply(0.16)
            } else {
                Color32::TRANSPARENT
            };
            let text_color = if selected { p.accent } else { p.text };
            let flagged =
                (page == Page::Approvals && waiting) || (page == Page::People && partner_wanted);
            let label = if flagged {
                format!("{icon}   {name}  •")
            } else {
                format!("{icon}   {name}")
            };
            let button = egui::Button::new(RichText::new(label).color(text_color).size(15.0))
                .fill(fill)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(ui.available_width(), 38.0));
            if ui
                .add(button.wrap_mode(egui::TextWrapMode::Truncate))
                .clicked()
            {
                tracing::debug!(?page, "page opened");
                self.page = page;
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(10.0);
            theme::muted(ui, format!("Version {}", env!("CARGO_PKG_VERSION")));
        });
    }
}
