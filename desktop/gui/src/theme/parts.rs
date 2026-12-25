//! The larger parts: the state that opens the Phone page, an island marked
//! as waiting, who has approved a change, and the steps of setup.

use eframe::egui::{
    self, Align2, CornerRadius, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2,
    vec2,
};
use quitlock_core::tally::{Tally, Who};

use super::icons::{self, Icon};
use super::{Tone, Weight, field, palette, semibold};

/// What the state's island shows first.
pub struct StateHeader<'a> {
    pub icon: Icon,
    /// The state in a word or two, such as "Armed".
    pub title: &'a str,
    /// One sentence on what the state means.
    pub sentence: &'a str,
    pub tone: Tone,
    /// A tag beside the title, such as for a dev build.
    pub tag: Option<String>,
    /// Labels and values under it.
    pub facts: Vec<(&'a str, String)>,
}

/// The phone's state in large type, with its icon on a square in its colour.
pub fn state_header(ui: &mut Ui, header: StateHeader<'_>) {
    let p = palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        let (square, _) = ui.allocate_exact_size(Vec2::splat(60.0), Sense::hover());
        ui.painter()
            .rect_filled(square, CornerRadius::same(18), header.tone.fill);
        let glyph = Rect::from_center_size(square.center(), Vec2::splat(32.0));
        let ink = header.tone.on_fill;
        icons::paint_path(ui.painter(), glyph, 24.0, header.icon.path(), 2.0, ink);
        ui.label(RichText::new(header.title).display(46.0));
    });
    if let Some(tag) = &header.tag {
        super::tag(ui, tag, p.loosening);
    }
    ui.add_space(4.0);
    super::prose(
        ui,
        RichText::new(header.sentence).size(16.0).color(p.ink_soft),
    );
    if !header.facts.is_empty() {
        ui.add_space(4.0);
        for (label, value) in header.facts {
            field(ui, label, RichText::new(value).size(15.0).semibold());
        }
    }
}

/// A short line with an icon before it, in one colour: "All protections in
/// place", or what kind of island this is.
pub fn icon_line(ui: &mut Ui, icon: Icon, text: &str, color: egui::Color32) {
    super::row(ui, 22.0, |ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
        icons::paint_path(ui.painter(), rect, 24.0, icon.path(), 2.4, color);
        ui.add(egui::Label::new(RichText::new(text).size(15.0).color(color).semibold()).wrap());
    });
}

/// Who has approved a waiting change: a row for each person, their square
/// filled with a check once they have, under how many approvals it takes.
/// Screen readers hear it as one sentence.
pub fn approvals(ui: &mut Ui, tally: &Tally) -> egui::Response {
    const SQUARE: f32 = 34.0;
    const ROW: f32 = SQUARE + 10.0;
    const TITLE: f32 = 32.0;
    let p = palette(ui.ctx());
    let height = TITLE + ROW * tally.marks.len() as f32 - 10.0;
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), height.max(TITLE)),
        Sense::hover(),
    );
    let painter = ui.painter();
    let count = painter.layout_job(super::display_job(tally.count_text(), 18.0, p.ink));
    painter.galley(rect.left_top(), count, p.ink);
    for (i, mark) in tally.marks.iter().enumerate() {
        let top = rect.top() + TITLE + i as f32 * ROW;
        let square = Rect::from_min_size(pos2(rect.left(), top), Vec2::splat(SQUARE));
        if mark.approved {
            painter.rect_filled(square, CornerRadius::same(11), p.held.fill);
            let glyph = Rect::from_center_size(square.center(), Vec2::splat(18.0));
            let ink = p.held.on_fill;
            icons::paint_path(painter, glyph, 24.0, Icon::Check.path(), 2.6, ink);
        } else {
            painter.rect_stroke(
                square,
                CornerRadius::same(11),
                Stroke::new(1.5, p.edge),
                StrokeKind::Inside,
            );
        }
        let (name, code) = match &mark.who {
            Who::Owner => ("Owner", None),
            Who::Partner(None) => ("Partner", None),
            Who::Partner(Some(_)) => ("Partner", Some(mark.short_name())),
        };
        let middle = square.center().y;
        painter.text(
            pos2(square.right() + 12.0, middle),
            Align2::LEFT_CENTER,
            name,
            FontId::new(15.0, semibold()),
            p.ink,
        );
        let state = if mark.approved { "approved" } else { "not yet" };
        painter.text(
            pos2(rect.right(), middle),
            Align2::RIGHT_CENTER,
            code.map_or(state.to_owned(), |code| format!("{code}  {state}")),
            FontId::monospace(13.0),
            p.ink_muted,
        );
    }
    let description = tally.description();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &description));
    response.on_hover_text(description)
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
        let color = if i <= current {
            p.held.fill
        } else {
            p.hairline
        };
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
            painter.circle_filled(c, DISC / 2.0, p.held.fill);
            let glyph = Rect::from_center_size(c, Vec2::splat(16.0));
            icons::paint_path(
                painter,
                glyph,
                24.0,
                Icon::Check.path(),
                3.0,
                p.held.on_fill,
            );
        } else {
            let ring = if i == current { p.held.text } else { p.edge };
            painter.circle(c, DISC / 2.0 - 1.0, p.island, Stroke::new(2.0, ring));
            let number = if i == current {
                p.held.text
            } else {
                p.ink_muted
            };
            painter.text(
                c,
                Align2::CENTER_CENTER,
                (i + 1).to_string(),
                FontId::new(13.0, semibold()),
                number,
            );
        }
        let text = if i <= current { p.ink } else { p.ink_muted };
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
