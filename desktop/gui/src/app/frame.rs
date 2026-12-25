//! The window's frame: the rail of pages on the left, with the QuitLock
//! mark, and the connection bar across the top.

use super::*;
use crate::theme::Weight;
use crate::theme::icons::{self, Icon};

/// How wide the rail is.
pub(super) const RAIL_WIDTH: f32 = 212.0;

impl App {
    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui) -> Option<Intent> {
        let p = theme::palette(ui.ctx());
        let mut intent = None;
        ui.horizontal(|ui| {
            ui.set_min_height(theme::CONTROL_HEIGHT);
            let (text, fg, bg) = match &self.conn {
                Conn::Connected(via) => (format!("Connected over {via}"), p.armed, p.armed_soft),
                Conn::Connecting(Some(w)) => (w.clone(), p.unarmed, p.unarmed_soft),
                Conn::Connecting(None) => {
                    ("Looking for the phone…".into(), p.unarmed, p.unarmed_soft)
                }
                Conn::Lost(why) => (format!("Not connected: {why}"), p.unarmed, p.unarmed_soft),
                Conn::Idle if self.held => ("Setup is using the phone".into(), p.idle, p.sunken),
                Conn::Idle => ("Not connected".into(), p.idle, p.sunken),
            };
            // Leave the buttons their room; a long reason is cut short here
            // and shown whole on the Phone page.
            let room = (ui.available_width() - 250.0).max(120.0);
            connection_pill(ui, &text, fg, bg, room);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.held {
                    return;
                }
                match self.conn {
                    Conn::Connected(_) => {
                        let disconnect = egui::Button::new("Disconnect")
                            .min_size(Vec2::new(0.0, theme::CONTROL_HEIGHT))
                            .corner_radius(CornerRadius::same(theme::RADIUS));
                        if ui
                            .add(disconnect)
                            .on_hover_text("Lets go of the phone, so the quitlock command or another program can use it.")
                            .clicked()
                        {
                            intent = Some(Intent::Disconnect);
                        }
                        if theme::secondary(ui, "Refresh", true) {
                            intent = Some(Intent::Refresh);
                        }
                    }
                    Conn::Connecting(_) | Conn::Lost(_) => {
                        if theme::secondary(ui, "Stop", true) {
                            intent = Some(Intent::Disconnect);
                        }
                        ui.spinner();
                    }
                    Conn::Idle => {
                        if theme::secondary(ui, "Connect to phone", true) {
                            intent = Some(Intent::Connect);
                        }
                    }
                }
            });
        });
        intent
    }

    pub(super) fn rail(&mut self, ui: &mut egui::Ui) {
        ui.add_space(20.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            logo(ui, 32.0);
            ui.label(RichText::new("QuitLock").size(19.0).bold());
        });
        ui.add_space(20.0);
        let waiting = self
            .snap
            .as_ref()
            .is_some_and(|s| s.status.waiting.is_some());
        let partner_wanted = self.snap.as_ref().is_some_and(|s| s.partner_ready());
        for (page, icon, name) in PAGES {
            let flagged =
                (page == Page::Approvals && waiting) || (page == Page::People && partner_wanted);
            if nav_item(ui, icon, name, self.page == page, flagged).clicked() {
                tracing::debug!(?page, "page opened");
                self.page = page;
            }
            ui.add_space(2.0);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                theme::muted(ui, format!("Version {}", env!("CARGO_PKG_VERSION")));
            });
        });
    }
}

impl App {
    /// The message across the top of the page, if there is one, above the
    /// page's own column and outside its scrolling.
    pub(super) fn banner(&mut self, ui: &mut egui::Ui) {
        let Some(banner) = &self.banner else {
            return;
        };
        let p = theme::palette(ui.ctx());
        let (fg, bg) = if banner.good {
            (p.armed, p.armed_soft)
        } else {
            (p.danger, p.danger_soft)
        };
        let width = if matches!(self.page, Page::Settings | Page::History) {
            theme::WIDE_PAGE_WIDTH
        } else {
            theme::PAGE_WIDTH
        };
        let mut close = false;
        theme::column(ui, width, |ui| {
            theme::notice(ui, fg, bg, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::Label::new(RichText::new(&banner.text).color(fg)).wrap());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        close = ui.small_button("×").clicked();
                    });
                });
            });
        });
        if close {
            self.banner = None;
        }
    }
}

/// The logo, `size` points square. Beside the name, so it says nothing itself.
fn logo(ui: &mut egui::Ui, size: f32) {
    let png = include_bytes!("../../assets/logo-76.png");
    ui.add(
        egui::Image::from_bytes("bytes://logo.png", png)
            .fit_to_exact_size(Vec2::splat(size))
            .alt_text(""),
    );
}

/// The state of the connection, as a rounded label with a dot.
fn connection_pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32, max_width: f32) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(255))
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_max_width(max_width);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, fg);
                ui.add(
                    egui::Label::new(RichText::new(text).size(14.0).color(fg).semibold())
                        .truncate(),
                );
            });
        });
}

/// One page in the rail: its icon and name, tinted when it is open. A dot
/// marks a page that wants attention; its name says so too, for screen readers.
fn nav_item(
    ui: &mut egui::Ui,
    icon: Icon,
    name: &str,
    selected: bool,
    flagged: bool,
) -> egui::Response {
    let p = theme::palette(ui.ctx());
    let size = Vec2::new(ui.available_width(), theme::CONTROL_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let label = if flagged {
        format!("{name}, needs you")
    } else {
        name.to_owned()
    };
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let (fill, fg) = if selected {
        (p.accent_soft, p.accent)
    } else if response.hovered() {
        (p.sunken, p.text)
    } else {
        (Color32::TRANSPARENT, p.muted)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(theme::RADIUS), fill);
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            CornerRadius::same(theme::RADIUS),
            Stroke::new(2.0, p.focus),
            egui::StrokeKind::Inside,
        );
    }
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 12.0 + 10.0, rect.center().y),
        Vec2::splat(20.0),
    );
    icons::paint(painter, icon_rect, icon, fg);
    let font = egui::FontId::new(16.0, crate::theme::semibold());
    painter.text(
        egui::pos2(icon_rect.right() + 12.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        name,
        font,
        fg,
    );
    if flagged {
        painter.circle_filled(
            egui::pos2(rect.right() - 16.0, rect.center().y),
            4.0,
            p.amber,
        );
    }
    response
}
