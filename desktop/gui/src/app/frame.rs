//! The window's frame: the header with the logo and the connection, the
//! rail of pages on the left, and the phone's state along the bottom.

use super::*;
use crate::theme::icons::{self, Icon};
use crate::theme::{GAP, Tone, Weight};

const HEADER_HEIGHT: f32 = 60.0;
const RAIL_WIDTH: f32 = 84.0;
const FOOTER_HEIGHT: f32 = 32.0;

impl App {
    /// Everything around the page: the header, the footer and the rail, in
    /// the order that gives the first two the window's whole width.
    pub(super) fn around(&mut self, ui: &mut egui::Ui) -> Option<Intent> {
        let ground = Frame::new().fill(theme::palette(ui.ctx()).ground);
        let intent = egui::Panel::top("header")
            .exact_size(HEADER_HEIGHT)
            .show_separator_line(false)
            .frame(ground.inner_margin(Margin::symmetric(20, 0)))
            .show(ui, |ui| self.header(ui))
            .inner;
        egui::Panel::bottom("footer")
            .exact_size(FOOTER_HEIGHT)
            .show_separator_line(false)
            .frame(ground.inner_margin(Margin::symmetric(24, 0)))
            .show(ui, |ui| self.footer(ui));
        egui::Panel::left("rail")
            .exact_size(RAIL_WIDTH + 2.0 * GAP)
            .resizable(false)
            .show_separator_line(false)
            .frame(ground.inner_margin(Margin::symmetric(GAP as i8, 0)))
            .show(ui, |ui| self.rail(ui));
        intent
    }

    fn header(&mut self, ui: &mut egui::Ui) -> Option<Intent> {
        let p = theme::palette(ui.ctx());
        let mut intent = None;
        ui.horizontal_centered(|ui| {
            logo(ui, 38.0);
            ui.add_space(2.0);
            ui.label(RichText::new("QuitLock").display(18.0));
            ui.add_space(6.0);
            let (text, tone) = match &self.conn {
                Conn::Connected(via) => (format!("Connected over {via}"), p.held),
                Conn::Connecting(Some(w)) => (w.clone(), p.waiting),
                Conn::Connecting(None) => ("Looking for the phone…".into(), p.waiting),
                Conn::Lost(why) => (format!("Not connected: {why}"), p.waiting),
                Conn::Idle if self.held => ("Setup is using the phone".into(), p.idle),
                Conn::Idle => ("Not connected".into(), p.idle),
            };
            // Leave the buttons their room; a long reason is cut short here
            // and shown whole on the Phone page.
            let room = (ui.available_width() - 290.0).max(120.0);
            connection_tag(ui, &text, tone, room);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.held {
                    return;
                }
                match self.conn {
                    Conn::Connected(_) => {
                        if theme::plain_button(ui, "Disconnect")
                            .on_hover_text("Lets go of the phone, so the quitlock command or another program can use it.")
                            .clicked()
                        {
                            intent = Some(Intent::Disconnect);
                        }
                        if theme::plain_button(ui, "Refresh").clicked() {
                            intent = Some(Intent::Refresh);
                        }
                    }
                    Conn::Connecting(_) | Conn::Lost(_) => {
                        if theme::plain_button(ui, "Stop").clicked() {
                            intent = Some(Intent::Disconnect);
                        }
                        theme::spinner(ui);
                    }
                    Conn::Idle => {
                        if theme::plain_button(ui, "Connect to phone").clicked() {
                            intent = Some(Intent::Connect);
                        }
                    }
                }
            });
        });
        intent
    }

    fn rail(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 4.0;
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
        }
    }

    /// The phone's state in a few words, on every page, and this program's
    /// version.
    fn footer(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        let small = |text: &str| RichText::new(text).monospace().size(12.0);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 22.0;
            match self.snap.as_deref() {
                None => {
                    ui.label(small("No phone read yet").color(p.ink_muted));
                }
                Some(snap) => {
                    let s = &snap.status;
                    let state = if s.armed() { p.held.text } else { p.ink_muted };
                    ui.label(small(s.stage().title()).color(state));
                    if let Some(config) = &snap.config {
                        let delay = format!("Delay {}", config.tier_duration());
                        ui.label(small(&delay).color(p.ink_muted));
                    }
                    if let Some((text, good)) = protections(s) {
                        let color = if good { p.ink_muted } else { p.loosening.text };
                        ui.label(small(&text).color(color));
                    }
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let version = format!("Version {}", env!("CARGO_PKG_VERSION"));
                ui.label(small(&version).color(p.ink_muted));
            });
        });
    }

    /// The message across the top of the page, if there is one, above the
    /// page's own islands and outside its scrolling.
    pub(super) fn banner(&mut self, ui: &mut egui::Ui) {
        let Some(banner) = &self.banner else {
            return;
        };
        let p = theme::palette(ui.ctx());
        let tone = if banner.good { p.held } else { p.loosening };
        let mut close = false;
        theme::column(ui, |ui| {
            Frame::new()
                .fill(tone.soft)
                .corner_radius(CornerRadius::same(theme::RADIUS_LG))
                .inner_margin(Margin::symmetric(22, 14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let row = egui::Layout::right_to_left(egui::Align::Min);
                    ui.with_layout(row, |ui| {
                        close = theme::close(ui, "Close this message", tone.on_soft);
                        let words = egui::Layout::top_down(egui::Align::Min);
                        ui.with_layout(words, |ui| {
                            ui.add_space(2.0);
                            theme::prose(ui, RichText::new(&banner.text).color(tone.on_soft));
                        });
                    });
                });
        });
        if close {
            self.banner = None;
        }
    }
}

/// What the self-check found, in a few words, and whether it is good. None
/// while nothing is enforced, or when the phone did not say.
pub fn protections(status: &PhoneStatus) -> Option<(String, bool)> {
    if !status.armed() {
        return None;
    }
    Some(match status.self_check.as_ref()?.len() {
        0 => ("All protections in place".into(), true),
        1 => ("1 problem found".into(), false),
        n => (format!("{n} problems found"), false),
    })
}

/// The logo, `size` points square. Beside the name, so it says nothing itself.
pub fn logo(ui: &mut egui::Ui, size: f32) {
    // Each drawn for about this size: a large picture shrunk a lot looks rough.
    let image = if size > 76.0 {
        let png = include_bytes!("../../assets/icon-256.png");
        egui::Image::from_bytes("bytes://logo-256.png", png)
    } else {
        let png = include_bytes!("../../assets/logo-76.png");
        egui::Image::from_bytes("bytes://logo-76.png", png)
    };
    ui.add(image.fit_to_exact_size(Vec2::splat(size)).alt_text(""));
}

/// The state of the connection, on a tag with a dot.
fn connection_tag(ui: &mut egui::Ui, text: &str, tone: Tone, max_width: f32) {
    Frame::new()
        .fill(tone.soft)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_max_width(max_width);
            let middle = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(Vec2::new(max_width, 18.0), middle, |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, tone.text);
                let text = RichText::new(text)
                    .size(13.0)
                    .color(tone.on_soft)
                    .semibold();
                ui.add(egui::Label::new(text).truncate());
            });
        });
}

/// One page in the rail: its icon over its name, filled when it is open. A
/// dot marks a page that wants attention; its name says so too, for screen
/// readers.
fn nav_item(
    ui: &mut egui::Ui,
    icon: Icon,
    name: &str,
    selected: bool,
    flagged: bool,
) -> egui::Response {
    const RADIUS: u8 = 15;
    let p = theme::palette(ui.ctx());
    let size = Vec2::new(ui.available_width(), 62.0);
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
    let (fill, ink) = if selected {
        (p.held.fill, p.held.on_fill)
    } else if response.hovered() {
        (p.raised, p.ink)
    } else {
        (Color32::TRANSPARENT, p.ink_soft)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(RADIUS), fill);
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, rect.top() + 22.0),
        Vec2::splat(20.0),
    );
    icons::paint(painter, icon_rect, icon, ink);
    painter.text(
        egui::pos2(rect.center().x, rect.top() + 44.0),
        egui::Align2::CENTER_CENTER,
        name,
        egui::FontId::new(12.0, theme::semibold()),
        ink,
    );
    if flagged {
        painter.circle_filled(
            icon_rect.right_top() + Vec2::new(5.0, 0.0),
            4.5,
            p.waiting.fill,
        );
    }
    theme::focus_ring(ui, &response, RADIUS);
    response
}
