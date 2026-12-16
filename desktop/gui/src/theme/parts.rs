//! The design system's larger parts: the state header that opens the
//! Phone page, a card with a coloured band across its top, the countdown
//! and the approval bar.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, ProgressBar, Rect,
    RichText, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2,
};
use quitlock_core::tally::{Tally, Who};

use super::icons::{self, Icon};
use super::{RADIUS, RADIUS_LG, Weight, muted, palette, semibold};

/// What the state header shows.
pub struct StateHeader<'a> {
    pub icon: Icon,
    /// The state in a word or two, such as "Armed".
    pub title: &'a str,
    /// One sentence on what the state means.
    pub sentence: &'a str,
    /// The state's colour, the ground behind it, and the colour of the
    /// icon on its disc.
    pub fg: Color32,
    pub bg: Color32,
    pub on_fg: Color32,
    /// A tag beside the title, such as for a dev build.
    pub tag: Option<String>,
    /// Labels and values in a row beneath.
    pub facts: Vec<(&'a str, String)>,
}

/// The phone's state in large type on a tinted ground, with `more` below
/// for anything the state needs to say besides.
pub fn state_header(ui: &mut Ui, header: StateHeader<'_>, more: impl FnOnce(&mut Ui)) {
    let p = palette(ui.ctx());
    Frame::new()
        .fill(header.bg)
        .corner_radius(CornerRadius::same(RADIUS_LG))
        .inner_margin(Margin::same(24))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                let (disc, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                ui.painter().circle_filled(disc.center(), 28.0, header.fg);
                let glyph = Rect::from_center_size(disc.center(), Vec2::splat(28.0));
                icons::paint_path(
                    ui.painter(),
                    glyph,
                    24.0,
                    header.icon.path(),
                    2.0,
                    header.on_fg,
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(header.title)
                                .size(24.0)
                                .bold()
                                .color(header.fg),
                        );
                        if let Some(tag) = &header.tag {
                            super::tag(ui, tag, p.danger, p.danger_soft);
                        }
                    });
                    ui.add(egui::Label::new(header.sentence).wrap());
                });
            });
            if !header.facts.is_empty() {
                ui.add_space(16.0);
                ui.separator();
                ui.add_space(8.0);
                // Three to a row, so a long DNS host still fits.
                for row in header.facts.chunks(3) {
                    ui.columns(3, |columns| {
                        for (column, (label, value)) in columns.iter_mut().zip(row) {
                            // Columns justify their text, which spaces out a
                            // long host letter by letter: align it left.
                            let left = egui::Layout::top_down(egui::Align::Min);
                            column.with_layout(left, |ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                muted(ui, *label);
                                ui.add(egui::Label::new(RichText::new(value).semibold()).wrap());
                            });
                        }
                    });
                }
            }
            more(ui);
        });
}

/// A card with a band across its top: an icon and a few words in `fg`
/// on `bg`, saying what kind of card it is ("Counting down").
pub fn banded_card<R>(
    ui: &mut Ui,
    icon: Icon,
    band: &str,
    fg: Color32,
    bg: Color32,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let p = palette(ui.ctx());
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.outline))
        .corner_radius(CornerRadius::same(RADIUS_LG))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            let top = CornerRadius {
                nw: RADIUS_LG - 1,
                ne: RADIUS_LG - 1,
                sw: 0,
                se: 0,
            };
            Frame::new()
                .fill(bg)
                .corner_radius(top)
                .inner_margin(Margin::symmetric(20, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        icons::paint_path(ui.painter(), rect, 24.0, icon.path(), 2.0, fg);
                        ui.label(RichText::new(band).size(13.0).semibold().color(fg));
                    });
                });
            Frame::new()
                .inner_margin(Margin::same(20))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 8.0;
                    add(ui)
                })
                .inner
        })
        .inner
}

/// The time left in large figures, under a few words that say what it
/// counts to, beside `what`; then how far along it is, as a bar.
pub fn countdown(ui: &mut Ui, what: impl FnOnce(&mut Ui), counts_to: &str, left: &str, done: f32) {
    let p = palette(ui.ctx());
    ui.horizontal_top(|ui| {
        let timer_width = 260.0_f32.min(ui.available_width() / 2.0);
        ui.allocate_ui(vec2(ui.available_width() - timer_width, 0.0), |ui| {
            ui.vertical(what);
        });
        ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            muted(ui, counts_to);
            ui.label(
                RichText::new(left)
                    .family(FontFamily::Monospace)
                    .size(40.0)
                    .color(p.text),
            );
        });
    });
    ui.add_space(8.0);
    ui.add(
        ProgressBar::new(done.clamp(0.0, 1.0))
            .fill(p.amber)
            .desired_height(8.0)
            .corner_radius(CornerRadius::same(super::RADIUS_SM)),
    );
}

/// Who has approved a waiting change: a disc with a check for each
/// approval, a dashed circle for each person yet to approve, and how many
/// approvals it takes. Screen readers hear it as one sentence.
pub fn approval_bar(ui: &mut Ui, tally: &Tally) -> egui::Response {
    const DISC: f32 = 40.0;
    const COLUMN: f32 = 76.0;
    const GAP: f32 = 12.0;
    const COUNT_WIDTH: f32 = 200.0;
    const NAME_HEIGHT: f32 = 16.0;
    let p = palette(ui.ctx());
    let shown = Frame::new()
        .fill(p.sunken)
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(Margin::symmetric(18, 16))
        .show(ui, |ui| {
            let width = ui.available_width();
            let marks = tally.marks.len().max(1);
            let side_by_side = width >= marks.min(4) as f32 * (COLUMN + GAP) + 32.0 + COUNT_WIDTH;
            let marks_width = if side_by_side {
                width - 32.0 - COUNT_WIDTH
            } else {
                width
            };
            let per_row = (((marks_width + GAP) / (COLUMN + GAP)).floor() as usize).max(1);
            let rows = marks.div_ceil(per_row);
            let row_height = DISC + 6.0 + NAME_HEIGHT;
            let marks_height = rows as f32 * row_height + (rows - 1) as f32 * GAP;
            let count_height = NAME_HEIGHT + 8.0 + 6.0;
            let height = if side_by_side {
                marks_height.max(count_height)
            } else {
                marks_height + 16.0 + count_height
            };
            let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            let painter = ui.painter();
            for (i, mark) in tally.marks.iter().enumerate() {
                let x = rect.left() + (i % per_row) as f32 * (COLUMN + GAP) + COLUMN / 2.0;
                let y = rect.top() + (i / per_row) as f32 * (row_height + GAP);
                let centre = pos2(x, y + DISC / 2.0);
                if mark.approved {
                    painter.circle_filled(centre, DISC / 2.0, p.accent);
                    let glyph = Rect::from_center_size(centre, Vec2::splat(20.0));
                    icons::paint_path(painter, glyph, 24.0, Icon::Check.path(), 3.0, p.on_accent);
                } else {
                    painter.extend(dashed_circle(centre, DISC / 2.0 - 0.75, p.control));
                    let initial = if mark.who == Who::Owner { "O" } else { "P" };
                    painter.text(
                        centre,
                        Align2::CENTER_CENTER,
                        initial,
                        FontId::new(13.0, semibold()),
                        p.muted,
                    );
                }
                painter.text(
                    pos2(x, y + DISC + 6.0),
                    Align2::CENTER_TOP,
                    mark.short_name(),
                    FontId::proportional(13.0),
                    p.muted,
                );
            }
            let (left, top, bar_width) = if side_by_side {
                let top = rect.center().y - count_height / 2.0;
                (rect.right() - COUNT_WIDTH, top, COUNT_WIDTH)
            } else {
                let top = rect.top() + marks_height + 16.0;
                (rect.left(), top, width.min(COUNT_WIDTH * 1.5))
            };
            let complete = tally.approved >= tally.required;
            painter.text(
                pos2(left, top),
                Align2::LEFT_TOP,
                tally.count_text(),
                FontId::new(13.0, semibold()),
                if complete { p.accent } else { p.unarmed },
            );
            let segments = tally.required.max(1);
            let segment = (bar_width - 4.0 * (segments - 1) as f32) / segments as f32;
            for k in 0..segments {
                let x = left + k as f32 * (segment + 4.0);
                let piece =
                    Rect::from_min_size(pos2(x, top + NAME_HEIGHT + 8.0), vec2(segment, 6.0));
                let fill = if k < tally.approved {
                    p.accent
                } else {
                    p.control
                };
                painter.rect_filled(piece, CornerRadius::same(3), fill);
            }
            response
        });
    let description = tally.description();
    let response = shown.inner;
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &description));
    response.on_hover_text(description)
}

/// A circle drawn in short dashes: someone yet to approve.
fn dashed_circle(centre: egui::Pos2, radius: f32, color: Color32) -> Vec<Shape> {
    let points: Vec<egui::Pos2> = (0..=48)
        .map(|i| {
            let a = i as f32 / 48.0 * std::f32::consts::TAU;
            centre + vec2(a.cos(), a.sin()) * radius
        })
        .collect();
    Shape::dashed_line(&points, Stroke::new(1.5, color), 4.0, 3.0)
}

/// Numbered steps joined by a line: those done filled with a check, the
/// current one ringed, the rest grey. Screen readers hear "Step 2 of 5: The phone".
pub fn stepper(ui: &mut Ui, names: &[&str], current: usize) -> egui::Response {
    const DISC: f32 = 32.0;
    let p = palette(ui.ctx());
    let size = vec2(ui.available_width(), DISC + 8.0 + 20.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    let column = rect.width() / names.len().max(1) as f32;
    let centre = |i: usize| {
        pos2(
            rect.left() + (i as f32 + 0.5) * column,
            rect.top() + DISC / 2.0,
        )
    };
    for i in 1..names.len() {
        let color = if i <= current { p.accent } else { p.outline };
        painter.line_segment(
            [
                centre(i - 1) + vec2(DISC / 2.0, 0.0),
                centre(i) - vec2(DISC / 2.0, 0.0),
            ],
            Stroke::new(2.0, color),
        );
    }
    for (i, name) in names.iter().enumerate() {
        let c = centre(i);
        if i < current {
            painter.circle_filled(c, DISC / 2.0, p.accent);
            let glyph = Rect::from_center_size(c, Vec2::splat(16.0));
            icons::paint_path(painter, glyph, 24.0, Icon::Check.path(), 3.0, p.on_accent);
        } else {
            let ring = if i == current { p.accent } else { p.control };
            painter.circle(c, DISC / 2.0 - 1.0, p.surface, Stroke::new(2.0, ring));
            let number = if i == current { p.accent } else { p.muted };
            painter.text(
                c,
                Align2::CENTER_CENTER,
                (i + 1).to_string(),
                FontId::new(13.0, semibold()),
                number,
            );
        }
        let text = if i <= current { p.text } else { p.muted };
        painter.text(
            pos2(c.x, rect.top() + DISC + 8.0),
            Align2::CENTER_TOP,
            *name,
            FontId::new(14.0, semibold()),
            text,
        );
    }
    let said = format!(
        "Step {} of {}: {}",
        current + 1,
        names.len(),
        names.get(current).copied().unwrap_or_default()
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
    response
}
