//! What a person presses, types into or ticks: buttons, fields, tick
//! boxes, choices. egui's own versions would each need its style changed,
//! and draw an outline that this look has only on fields and tick boxes.

use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, Rect, Response, RichText, Role, Sense, Stroke,
    StrokeKind, TextEdit, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use super::icons::{self, Icon};
use super::{RADIUS, RADIUS_SM, Weight, palette, semibold};

/// Buttons and text fields are this tall, a comfortable target for a pointer.
pub const CONTROL_HEIGHT: f32 = 42.0;

/// How a button looks, by what it does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    /// The one main action of a screen.
    Primary,
    /// Any other action.
    Raised,
    /// An action on the ground, such as in the window's header.
    Plain,
    /// The start of something that lowers protection.
    Loosening,
}

/// A ring around what the keyboard is on, a little away from it so that it
/// shows on a button of the same colour.
pub fn focus_ring(ui: &Ui, response: &Response, radius: u8) {
    if response.has_focus() {
        let p = palette(ui.ctx());
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            CornerRadius::same(radius + 2),
            Stroke::new(2.0, p.focus),
            StrokeKind::Outside,
        );
    }
}

fn button(ui: &mut Ui, text: &str, look: Look, size: Vec2, enabled: bool) -> Response {
    let p = palette(ui.ctx());
    let (fill, hover, ink) = match look {
        _ if !enabled => (p.raised, p.raised, p.ink),
        Look::Primary => (p.held.fill, p.held.fill, p.held.on_fill),
        Look::Raised => (p.raised, p.raised_hover, p.ink),
        Look::Plain => (Color32::TRANSPARENT, p.raised, p.ink),
        Look::Loosening => (p.loosening.soft, p.loosening.soft, p.loosening.on_soft),
    };
    // Changed in place and put back, as a scope would not wrap in a row.
    let before = ui.visuals().widgets.clone();
    let widgets = &mut ui.visuals_mut().widgets;
    for (state, fill) in [
        (&mut widgets.inactive, fill),
        (&mut widgets.hovered, hover),
        (&mut widgets.active, fill),
    ] {
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::NONE;
    }
    let radius = if size.y < CONTROL_HEIGHT {
        RADIUS - 2
    } else {
        RADIUS
    };
    let label = RichText::new(text).size(15.0).color(ink).semibold();
    let widget = egui::Button::new(label)
        .min_size(size)
        .corner_radius(CornerRadius::same(radius));
    let response = ui.add_enabled(enabled, widget);
    ui.visuals_mut().widgets = before;
    focus_ring(ui, &response, radius);
    response
}

const NORMAL: Vec2 = vec2(0.0, CONTROL_HEIGHT);

/// The main action of a screen. One per screen.
pub fn primary(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    button(ui, text, Look::Primary, NORMAL, enabled).clicked()
}

/// Any other action.
pub fn secondary(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    button(ui, text, Look::Raised, NORMAL, enabled).clicked()
}

/// The start of something that lowers protection, or that cannot be undone.
pub fn loosening(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    button(ui, text, Look::Loosening, NORMAL, enabled).clicked()
}

/// An action in the window's header.
pub fn plain_button(ui: &mut Ui, text: &str) -> Response {
    button(ui, text, Look::Plain, NORMAL, true)
}

/// A smaller button, beside a field or in a row.
pub fn small(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    button(ui, text, Look::Raised, vec2(0.0, 34.0), enabled)
}

fn wide(ui: &mut Ui, text: &str, look: Look, enabled: bool) -> bool {
    let size = vec2(ui.available_width(), 48.0);
    // Its words in the middle, not at the left as in a column.
    ui.vertical_centered(|ui| button(ui, text, look, size, enabled).clicked())
        .inner
}

/// [`primary`] across the whole width, for a side pane.
pub fn primary_wide(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    wide(ui, text, Look::Primary, enabled)
}

/// [`secondary`] across the whole width, for a side pane.
pub fn secondary_wide(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    wide(ui, text, Look::Raised, enabled)
}

/// Something is under way. Beside a few words that say what.
pub fn spinner(ui: &mut Ui) {
    ui.add(egui::Spinner::new().size(18.0));
}

/// A small × in a row, called `name` for screen readers and on hover.
pub fn close(ui: &mut Ui, name: &str, color: Color32) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    if response.hovered() {
        let p = palette(ui.ctx());
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), p.raised);
    }
    let glyph = Rect::from_center_size(rect.center(), Vec2::splat(16.0));
    icons::paint_path(ui.painter(), glyph, 24.0, Icon::Close.path(), 2.2, color);
    focus_ring(ui, &response, 8);
    response.on_hover_text(name).clicked()
}

/// The × in the corner of a window over the page.
pub fn close_button(ui: &mut Ui) -> bool {
    let p = palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(CONTROL_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Close"));
    let ground = if response.hovered() {
        p.raised_hover
    } else {
        p.raised
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS), ground);
    let glyph = Rect::from_center_size(rect.center(), Vec2::splat(18.0));
    icons::paint_path(ui.painter(), glyph, 24.0, Icon::Close.path(), 2.2, p.ink);
    focus_ring(ui, &response, RADIUS);
    response.clicked()
}

/// A text field of one line.
pub fn line_edit(text: &mut String) -> TextEdit<'_> {
    TextEdit::singleline(text)
        .margin(Margin::symmetric(14, 10))
        .min_size(vec2(0.0, CONTROL_HEIGHT))
        .align(egui::Align2::LEFT_CENTER)
}

/// A tick box and its words.
pub fn tick(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    let mut response = choice(ui, *on, text, Role::CheckBox);
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response
}

/// One of several choices of which only one holds.
pub fn radio<T: PartialEq>(ui: &mut Ui, value: &mut T, this: T, text: &str) -> Response {
    let mut response = choice(ui, *value == this, text, Role::RadioButton);
    if response.clicked() && *value != this {
        *value = this;
        response.mark_changed();
    }
    response
}

/// Draws a tick box or a radio button with its words, wrapped.
pub fn choice(ui: &mut Ui, on: bool, text: &str, role: Role) -> Response {
    const BOX: f32 = 22.0;
    const SPACE: f32 = 10.0;
    let p = palette(ui.ctx());
    let color = if ui.is_enabled() { p.ink } else { p.ink_muted };
    // In a row that wraps, the line starts again under it, so words get
    // the whole width.
    let room = ui.max_rect().width().min(ui.available_width()) - BOX - SPACE;
    let words = ui.painter().layout(
        text.to_owned(),
        FontId::proportional(15.0),
        color,
        room.max(80.0),
    );
    let size = vec2(BOX + SPACE + words.size().x, words.size().y.max(BOX) + 6.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(role, ui.is_enabled(), on, text));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let mark = Rect::from_min_size(rect.min + vec2(0.0, 3.0), Vec2::splat(BOX));
    if role == Role::RadioButton {
        radio_mark(ui, mark, on, response.hovered());
    } else {
        tick_mark(ui, mark, on, response.hovered());
    }
    let painter = ui.painter();
    let top = mark.center().y - words.rows.first().map_or(9.0, |r| r.rect().center().y);
    painter.galley(pos2(mark.right() + SPACE, top), words, color);
    focus_ring(ui, &response, RADIUS_SM);
    response
}

/// The box of something to tick, in `mark`.
pub fn tick_mark(ui: &Ui, mark: Rect, on: bool, hovered: bool) {
    if mark_ground(ui, mark, 7, on, hovered) {
        let ink = palette(ui.ctx()).held.on_fill;
        let glyph = mark.shrink(3.5);
        icons::paint_path(ui.painter(), glyph, 24.0, Icon::Check.path(), 3.2, ink);
    }
}

/// The circle of something to choose, in `mark`.
fn radio_mark(ui: &Ui, mark: Rect, on: bool, hovered: bool) {
    if mark_ground(ui, mark, 11, on, hovered) {
        let ink = palette(ui.ctx()).held.on_fill;
        ui.painter().circle_filled(mark.center(), 4.5, ink);
    }
}

/// Filled when `on`, else an outline. Returns `on`.
fn mark_ground(ui: &Ui, mark: Rect, radius: u8, on: bool, hovered: bool) -> bool {
    let p = palette(ui.ctx());
    let radius = CornerRadius::same(radius);
    if on {
        ui.painter().rect_filled(mark, radius, p.held.fill);
    } else {
        let edge = Stroke::new(1.5, if hovered { p.ink } else { p.edge });
        ui.painter()
            .rect(mark, radius, p.well, edge, StrokeKind::Inside);
    }
    on
}

/// Choices side by side, the chosen one filled.
pub fn segments(ui: &mut Ui, chosen: &mut usize, names: &[&str]) {
    const INSET: f32 = 4.0;
    let p = palette(ui.ctx());
    let size = vec2(ui.available_width().min(560.0), CONTROL_HEIGHT + 6.0);
    let (rect, all) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS_SM), p.well);
    let inner = rect.shrink(INSET);
    let width = inner.width() / names.len().max(1) as f32;
    for (i, name) in names.iter().enumerate() {
        let at = Rect::from_min_size(
            pos2(inner.left() + i as f32 * width, inner.top()),
            vec2(width, inner.height()),
        );
        let response = ui.interact(at, all.id.with(i), Sense::click());
        let on = *chosen == i;
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, *name));
        let (fill, ink) = if on {
            (p.held.fill, p.held.on_fill)
        } else if response.hovered() {
            (p.raised, p.ink)
        } else {
            (Color32::TRANSPARENT, p.ink_soft)
        };
        let radius = RADIUS_SM - INSET as u8;
        ui.painter()
            .rect_filled(at, CornerRadius::same(radius), fill);
        ui.painter().text(
            at.center(),
            egui::Align2::CENTER_CENTER,
            *name,
            FontId::new(15.0, semibold()),
            ink,
        );
        focus_ring(ui, &response, radius);
        if response.clicked() {
            *chosen = i;
        }
    }
}
