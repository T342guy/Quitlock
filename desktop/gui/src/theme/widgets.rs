//! The parts every page is built from: cards, notices, buttons, tags and
//! label-value rows, drawn as the design system draws them (outlines, not
//! shadows; one filled button per screen; sentence case).

use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Stroke, Ui,
    UiBuilder, Vec2,
};

use super::{RADIUS, RADIUS_LG, RADIUS_SM, Weight, palette};

/// Buttons and text fields are this tall, a comfortable target for a pointer.
pub const CONTROL_HEIGHT: f32 = 40.0;

/// How wide a page of cards grows: wider lines are hard to read.
pub const PAGE_WIDTH: f32 = 880.0;

/// A page with a list and a side pane, such as Settings and its review.
pub const WIDE_PAGE_WIDTH: f32 = 1120.0;

/// Space around a page's column.
const PAGE_MARGIN: f32 = 32.0;

/// A page that scrolls: a centred column of cards, with the scroll bar at
/// the window's edge.
pub fn page<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            column(ui, PAGE_WIDTH, |ui| {
                let inner = add(ui);
                ui.add_space(PAGE_MARGIN);
                inner
            })
        })
        .inner
}

/// A centred column at most `max_width` wide, with even margins. Under a
/// scroll area it grows with its content; elsewhere it fills the height,
/// for pages whose panes scroll on their own.
pub fn column<R>(ui: &mut Ui, max_width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let full = ui.available_rect_before_wrap();
    let width = (full.width() - 2.0 * PAGE_MARGIN).clamp(0.0, max_width);
    let mut rect = full;
    rect.min.x = full.center().x - width / 2.0;
    rect.max.x = rect.min.x + width;
    rect.min.y += PAGE_MARGIN * 0.75;
    rect.max.y -= PAGE_MARGIN * 0.75;
    let builder = UiBuilder::new()
        .max_rect(rect)
        .layout(Layout::top_down(Align::Min));
    ui.scope_builder(builder, add).inner
}

/// A page's title, a line under it if any, and its actions on the right.
pub fn page_header(
    ui: &mut Ui,
    title: &str,
    subtitle: Option<&str>,
    actions: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(32.0).bold());
            if let Some(subtitle) = subtitle {
                muted(ui, subtitle);
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), actions);
    });
    ui.add_space(12.0);
}

/// A raised card with a hairline outline.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = palette(ui.ctx());
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.outline))
        .corner_radius(CornerRadius::same(RADIUS_LG))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A tinted box for a message: `fg` for its title, `bg` behind it.
pub fn notice<R>(ui: &mut Ui, fg: Color32, bg: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, fg.gamma_multiply(0.25)))
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A card's title. Its response names a field, for screen readers.
pub fn title(ui: &mut Ui, text: &str) -> egui::Response {
    ui.label(RichText::new(text).size(19.0).bold())
}

/// Secondary text: smaller, and in the muted ink.
pub fn muted(ui: &mut Ui, text: impl Into<String>) {
    let p = palette(ui.ctx());
    ui.label(RichText::new(text.into()).size(14.0).color(p.muted));
}

/// A rounded status badge, such as "Armed".
pub fn pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(255))
        .inner_margin(Margin::symmetric(12, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(13.0).color(fg).semibold());
        });
}

/// A small square-cornered label beside a setting, such as "tightens".
pub fn tag(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(RADIUS_SM))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(13.0).color(fg).semibold());
        });
}

/// The look of a button that cannot be pressed yet: a sunken fill and no
/// edge, with text that stays readable through egui's fading.
fn disabled(ui: &Ui, text: &str) -> egui::Button<'static> {
    let p = palette(ui.ctx());
    egui::Button::new(RichText::new(text.to_owned()).color(p.text))
        .fill(p.sunken)
        .stroke(Stroke::NONE)
}

fn sized(button: egui::Button<'_>) -> egui::Button<'_> {
    button
        .min_size(Vec2::new(0.0, CONTROL_HEIGHT))
        .corner_radius(CornerRadius::same(RADIUS))
}

/// The main action of a screen, filled in petrol. One per screen.
pub fn primary(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    let p = palette(ui.ctx());
    let button = if enabled {
        egui::Button::new(RichText::new(text).color(p.on_accent)).fill(p.accent)
    } else {
        disabled(ui, text)
    };
    ui.add_enabled(enabled, sized(button)).clicked()
}

/// Any other action: outlined.
pub fn secondary(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    let button = if enabled {
        egui::Button::new(text)
    } else {
        disabled(ui, text)
    };
    ui.add_enabled(enabled, sized(button)).clicked()
}

/// A label and a value on one line, the label muted and of fixed width.
pub fn field(ui: &mut Ui, label: &str, value: impl Into<RichText>) {
    let p = palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.add_sized(
            Vec2::new(130.0, 20.0),
            egui::Label::new(RichText::new(label).size(14.0).color(p.muted)),
        );
        ui.add(egui::Label::new(value.into()).wrap());
    });
}

/// "tightens" or "loosens", beside a change.
pub fn change_tag(ui: &mut Ui, tightening: bool) {
    let p = palette(ui.ctx());
    if tightening {
        tag(ui, "tightens", p.armed, p.armed_soft);
    } else {
        tag(ui, "loosens", p.unarmed, p.unarmed_soft);
    }
}
