//! How every page is laid out: islands on the ground, their titles and
//! text, tags and label-value rows (docs/src/dev/look.md).

use eframe::egui::{
    self, Align, CornerRadius, Frame, Layout, Margin, Rect, RichText, ScrollArea, Ui, UiBuilder,
    Vec2, pos2, vec2,
};

use super::{RADIUS, RADIUS_LG, RADIUS_SM, Tone, Weight, palette};

/// Between islands, and around the window. There are no outlines or
/// shadows: the gap alone separates them.
pub const GAP: f32 = 8.0;

/// How wide a page grows; past it, it stays in the middle.
const PAGE_WIDTH: f32 = 1240.0;

/// How wide text and rows grow in an island: longer lines are hard to
/// read, and a button far from its words is hard to match to them.
const CONTENT_WIDTH: f32 = 780.0;

/// Space inside an island.
const PADDING: i8 = 22;

/// A page that scrolls: islands under each other.
pub fn page<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| column(ui, add))
        .inner
}

/// The width a page may use, with the gap at the window's edge, where the
/// scroll bar goes. Under a scroll area it grows with its content;
/// elsewhere it fills the height, for pages whose panes scroll on their own.
pub fn column<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut rect = ui.available_rect_before_wrap();
    rect.max.x -= GAP;
    let width = rect.width().clamp(0.0, PAGE_WIDTH);
    rect.min.x = rect.center().x - width / 2.0;
    rect.max.x = rect.min.x + width;
    let builder = UiBuilder::new()
        .max_rect(rect)
        .layout(Layout::top_down(Align::Min));
    ui.scope_builder(builder, add).inner
}

/// Two columns of islands side by side, the second `right_width` wide.
pub fn beside<R>(ui: &mut Ui, right_width: f32, add: impl FnOnce(&mut Ui, &mut Ui) -> R) -> R {
    let full = ui.available_rect_before_wrap();
    let split = full.right() - right_width;
    let mut child = |name: &str, rect: Rect| {
        ui.new_child(
            UiBuilder::new()
                .id_salt(name)
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min)),
        )
    };
    let mut left = child(
        "left",
        Rect::from_min_max(full.min, pos2(split - GAP, full.max.y)),
    );
    let mut right = child(
        "right",
        Rect::from_min_max(pos2(split, full.min.y), full.max),
    );
    let inner = add(&mut left, &mut right);
    let used = left.min_rect().union(right.min_rect());
    ui.advance_cursor_after_rect(used);
    inner
}

/// A page's title and its actions on the right, in an island of its own.
pub fn page_header(ui: &mut Ui, title: &str, actions: impl FnOnce(&mut Ui)) {
    page_header_with(ui, title, actions, |_| {});
}

/// [`page_header`], with more of the page's own under the title.
pub fn page_header_with(
    ui: &mut Ui,
    title: &str,
    actions: impl FnOnce(&mut Ui),
    more: impl FnOnce(&mut Ui),
) {
    let p = palette(ui.ctx());
    Frame::new()
        .fill(p.island)
        .corner_radius(CornerRadius::same(RADIUS_LG))
        .inner_margin(Margin::symmetric(PADDING, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).display(28.0));
                ui.with_layout(Layout::right_to_left(Align::Center), actions);
            });
            more(ui);
        });
}

/// An island: a rounded panel on the ground.
pub fn island<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    island_to(ui, f32::NEG_INFINITY, add)
}

/// An island that reaches down to `bottom` at least, so that the last one
/// of a column ends where the window does.
pub fn island_to<R>(ui: &mut Ui, bottom: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = palette(ui.ctx());
    Frame::new()
        .fill(p.island)
        .corner_radius(CornerRadius::same(RADIUS_LG))
        .inner_margin(Margin::same(PADDING))
        .show(ui, |ui| {
            let full = ui.available_width();
            ui.set_min_width(full);
            let height = bottom - f32::from(PADDING) - ui.max_rect().top();
            ui.set_min_height(height.max(0.0));
            ui.vertical(|ui| {
                ui.set_max_width(full.min(CONTENT_WIDTH));
                add(ui)
            })
            .inner
        })
        .inner
}

/// A dialog over the darkened window, `id` its own.
pub fn dialog(ctx: &egui::Context, id: &str) -> egui::Modal {
    let p = palette(ctx);
    let frame = Frame::new()
        .fill(p.island)
        .corner_radius(CornerRadius::same(RADIUS_LG))
        .inner_margin(Margin::same(24));
    egui::Modal::new(egui::Id::unique(id))
        .frame(frame)
        .backdrop_color(p.scrim)
}

/// A tinted box for a message, in the colours of what it is about.
pub fn notice<R>(ui: &mut Ui, tone: Tone, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(tone.soft)
        .corner_radius(CornerRadius::same(RADIUS_SM))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Something sunk into an island: a list, a file's text, an approval bar.
pub fn well<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = palette(ui.ctx());
    Frame::new()
        .fill(p.well)
        .corner_radius(CornerRadius::same(RADIUS_SM))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// An island's title. Its response names a field, for screen readers.
pub fn title(ui: &mut Ui, text: &str) -> egui::Response {
    ui.label(RichText::new(text).display(18.0))
}

/// Text to read, with room between its lines.
pub fn prose(ui: &mut Ui, text: impl Into<RichText>) -> egui::Response {
    ui.label(text.into().line_height(Some(22.0)))
}

/// Secondary text: a little smaller, and quieter.
pub fn muted(ui: &mut Ui, text: impl Into<String>) {
    let p = palette(ui.ctx());
    let text = RichText::new(text.into()).size(14.0).color(p.ink_muted);
    ui.label(text.line_height(Some(20.0)));
}

/// A row that is only as tall as `height` or what is in it. egui's own is
/// as tall as a button.
pub fn row<R>(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let size = vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), add)
        .inner
}

/// A small label for a state, such as "Counting down". Always words, never
/// a colour alone.
pub fn tag(ui: &mut Ui, text: &str, tone: Tone) -> egui::Response {
    Frame::new()
        .fill(tone.soft)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .size(13.0)
                    .color(tone.on_soft)
                    .semibold(),
            )
        })
        .inner
}

/// A label and a value on one line, the label muted and of fixed width.
pub fn field(ui: &mut Ui, label: &str, value: impl Into<RichText>) {
    let p = palette(ui.ctx());
    row(ui, 22.0, |ui| {
        ui.allocate_ui_with_layout(
            vec2(120.0, 22.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width(120.0);
                ui.label(RichText::new(label).size(15.0).color(p.ink_muted));
            },
        );
        ui.add(egui::Label::new(value.into()).wrap());
    });
}

/// "tightens" or "loosens", beside a change.
pub fn change_tag(ui: &mut Ui, tightening: bool) {
    let p = palette(ui.ctx());
    if tightening {
        tag(ui, "tightens", p.held);
    } else {
        tag(ui, "loosens", p.loosening);
    }
}

/// One change to review: what it does, and whether it tightens or loosens,
/// on that colour's quiet ground.
pub fn change_line(ui: &mut Ui, text: &str, tightening: bool) {
    let p = palette(ui.ctx());
    let (tone, word) = if tightening {
        (p.held, "tightens")
    } else {
        (p.loosening, "loosens")
    };
    Frame::new()
        .fill(tone.soft)
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(Margin::symmetric(14, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add(
                egui::Label::new(
                    RichText::new(text)
                        .size(15.0)
                        .color(tone.on_soft)
                        .semibold(),
                )
                .wrap(),
            );
            ui.label(
                RichText::new(word)
                    .size(12.0)
                    .color(tone.on_soft)
                    .monospace(),
            );
        });
}

/// The grounds of [`app_tile`]: white reads on each of them.
const TILES: [(u8, u8, u8); 8] = [
    (0x8A, 0x4A, 0x1E),
    (0x5C, 0x3B, 0x8C),
    (0x2F, 0x5D, 0x8A),
    (0x45, 0x4C, 0xB8),
    (0x96, 0x2C, 0x6A),
    (0x9A, 0x2F, 0x2F),
    (0x1F, 0x6B, 0x3F),
    (0x1B, 0x66, 0x70),
];

/// The first letter of an app's name on a coloured tile, where its icon
/// would be. The same app always gets the same colour.
pub fn app_tile(ui: &mut Ui, name: &str, package: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let sum = package.bytes().map(usize::from).sum::<usize>();
    let (r, g, b) = TILES[sum % TILES.len()];
    ui.painter().rect_filled(
        rect,
        CornerRadius::same((size * 0.275) as u8),
        egui::Color32::from_rgb(r, g, b),
    );
    let letter: String = name
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        letter,
        egui::FontId::new(size * 0.42, super::display()),
        egui::Color32::WHITE,
    );
}
