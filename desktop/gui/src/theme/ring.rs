//! The countdown's ring: a rounded square that fills clockwise from the
//! top as time passes, the same as the phone app's (CountdownRing.kt), with
//! the time left inside it.

use std::f32::consts::FRAC_PI_2;

use eframe::egui::{
    self, Align2, FontId, Pos2, Rect, Role, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use super::{display_job, palette, semibold};

/// How wide and tall it is.
pub const RING_SIZE: f32 = 284.0;

/// How thick its line is, and how round its corners, as parts of its size.
const THICKNESS: f32 = 20.0 / 236.0;
const CORNER: f32 = 60.0 / 236.0;

/// Points along the ring's middle line, clockwise from the top's centre
/// and back to it.
fn outline(rect: Rect) -> Vec<Pos2> {
    const STEPS: usize = 24;
    let half = rect.width() * THICKNESS / 2.0;
    let r = rect.shrink(half);
    let radius = rect.width() * CORNER;
    let mut points = vec![r.center_top()];
    // Each corner's centre, and the angle its curve starts at.
    for (centre, from) in [
        (pos2(r.right() - radius, r.top() + radius), -FRAC_PI_2),
        (pos2(r.right() - radius, r.bottom() - radius), 0.0),
        (pos2(r.left() + radius, r.bottom() - radius), FRAC_PI_2),
        (pos2(r.left() + radius, r.top() + radius), 2.0 * FRAC_PI_2),
    ] {
        points.extend((0..=STEPS).map(|i| {
            let angle = from + FRAC_PI_2 * i as f32 / STEPS as f32;
            centre + vec2(angle.cos(), angle.sin()) * radius
        }));
    }
    points.push(r.center_top());
    points
}

/// The first `part` (0 to 1) of a line through `points`, by length.
fn first_part(points: &[Pos2], part: f32) -> Vec<Pos2> {
    let total: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = total * part.clamp(0.0, 1.0);
    let mut shown = vec![points[0]];
    for w in points.windows(2) {
        let length = w[0].distance(w[1]);
        if length <= f32::EPSILON {
            continue;
        }
        if left <= length {
            shown.push(w[0] + (w[1] - w[0]) * (left / length));
            break;
        }
        shown.push(w[1]);
        left -= length;
    }
    shown
}

/// `14:40:12`: hours, minutes and seconds left.
pub fn clock(ms: u64) -> String {
    let s = ms.div_ceil(1000);
    format!("{:02}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
}

/// The ring, `done` (0 to 1) of it filled, with `remaining_ms` in large
/// figures and `what` it counts to under them. Screen readers hear it as
/// one sentence, `said`.
pub fn ring(ui: &mut Ui, done: f32, remaining_ms: u64, what: &str, said: &str) {
    let p = palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(RING_SIZE), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, said));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    let points = outline(rect);
    let width = RING_SIZE * THICKNESS;
    painter.add(Shape::line(points.clone(), Stroke::new(width, p.track)));
    if done > 0.0 {
        let passed = first_part(&points, done);
        painter.add(Shape::line(passed, Stroke::new(width, p.waiting.fill)));
    }

    let centre = rect.center();
    painter.text(
        centre - vec2(0.0, 40.0),
        Align2::CENTER_CENTER,
        "Counting down",
        FontId::new(15.0, semibold()),
        p.waiting.text,
    );
    let time = clock(remaining_ms);
    // Eight characters fit at the full size; a longer wait's more hours do not.
    let size = 45.0 * (8.0 / time.len().max(8) as f32);
    let time = painter.layout_job(display_job(time, size, p.ink));
    painter.galley(centre - time.size() / 2.0, time, p.ink);
    let inside = RING_SIZE - 2.0 * width - 24.0;
    let mut job = egui::text::LayoutJob::simple(
        what.to_owned(),
        FontId::proportional(14.0),
        p.ink_soft,
        inside,
    );
    job.halign = egui::Align::Center;
    job.wrap.max_rows = 2;
    let galley = painter.layout_job(job);
    painter.galley(centre + vec2(0.0, 32.0), galley, p.ink_soft);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_fills_by_length() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::splat(RING_SIZE));
        let points = outline(rect);
        let length = |line: &[Pos2]| -> f32 { line.windows(2).map(|w| w[0].distance(w[1])).sum() };
        let whole = length(&points);
        for part in [0.0, 0.1, 0.39, 0.5, 0.9, 1.0] {
            let shown = length(&first_part(&points, part));
            assert!((shown - whole * part).abs() < 0.5, "{part}: {shown}");
        }
        // Half way round is the middle of the bottom.
        let half = *first_part(&points, 0.5).last().unwrap();
        assert!((half.x - rect.center().x).abs() < 0.5 && half.y > rect.center().y);
        // Never outside its own square.
        let edge = RING_SIZE * THICKNESS / 2.0 - 0.01;
        assert!(points.iter().all(|p| rect.shrink(edge).contains(*p)));
    }

    #[test]
    fn the_clock_counts_hours_past_a_day() {
        assert_eq!(clock(52_812_000), "14:40:12");
        assert_eq!(clock(259_200_000), "72:00:00");
        assert_eq!(clock(1), "00:00:01");
        assert_eq!(clock(0), "00:00:00");
    }
}
