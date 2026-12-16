//! Line icons, painted from SVG path data on a 24-unit grid with a 1.75
//! stroke and round ends: docs/src/dev/look.md, "Icons".
//! Only the path commands those icons use are read: M L H V C A and Z,
//! absolute and relative.

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

/// The icons the desktop app draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Lock,
    Unlock,
    Hourglass,
    Check,
    Phone,
    Settings,
    Approvals,
    People,
    History,
    Setup,
}

impl Icon {
    /// The icon's outline, in SVG path syntax on a 24 by 24 grid.
    pub fn path(self) -> &'static str {
        match self {
            Icon::Lock => {
                "M7 11h10a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-6a2 2 0 0 1 2-2zM8 11V7.5a4 4 0 0 1 8 0V11"
            }
            Icon::Unlock => {
                "M7 11h10a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-6a2 2 0 0 1 2-2zM8 11V7.5a4 4 0 0 1 7.6-1.7"
            }
            Icon::Hourglass => {
                "M6 3h12M6 21h12M8 3v2.5a4 4 0 0 0 1.4 3L12 11l2.6-2.5A4 4 0 0 0 16 5.5V3M8 21v-2.5a4 4 0 0 1 1.4-3L12 13l2.6 2.5a4 4 0 0 1 1.4 3V21"
            }
            Icon::Check => "M5 12.5l4.5 4.5L19 7",
            Icon::Phone => {
                "M8 2.5h8a2 2 0 0 1 2 2v15a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2v-15a2 2 0 0 1 2-2zM11 18h2"
            }
            Icon::Settings => "M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4",
            Icon::Approvals => {
                "M12 3l7 3v5.5c0 4.4-2.9 7.8-7 9.5-4.1-1.7-7-5.1-7-9.5V6zM9 12l2.2 2.2L15.2 10"
            }
            Icon::People => {
                "M9 4.5a3.5 3.5 0 1 0 0 7a3.5 3.5 0 1 0 0-7zM2.5 20a6.5 6.5 0 0 1 13 0M16 4.7a3.5 3.5 0 0 1 0 6.6M18.5 14.4A6.5 6.5 0 0 1 21.5 20"
            }
            Icon::History => "M3.5 12a8.5 8.5 0 1 0 2.5-6L3.5 8.5M3.5 4v4.5H8M12 7.5V12l3 2",
            Icon::Setup => {
                "M11 6h9M11 12h9M11 18h9M4 6l1.5 1.5L8 5M4 12l1.5 1.5L8 11M4.5 16.5h3v3h-3z"
            }
        }
    }
}

/// Paint `icon` to fill `rect` (square), stroked in `color`.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    paint_path(painter, rect, 24.0, icon.path(), 1.75, color);
}

/// Paint the QuitLock mark: a padlock whose round body is the bowl of a
/// Q, with an amber keyhole. `ground` is the colour behind it, which cuts
/// the Q's tail free of the body. Drawn on a 32-unit grid.
pub fn paint_logo(painter: &Painter, rect: Rect, petrol: Color32, amber: Color32, ground: Color32) {
    let scale = rect.width().min(rect.height()) / 32.0;
    let origin = rect.center() - Vec2::splat(16.0 * scale);
    let at = |x: f32, y: f32| origin + vec2(x, y) * scale;
    paint_path(
        painter,
        rect,
        32.0,
        "M10.5 13V9.5a5.5 5.5 0 0 1 11 0V13",
        3.0,
        petrol,
    );
    painter.circle_filled(at(16.0, 19.5), 9.0 * scale, petrol);
    let tail = "M21 24.5l5.5 5.5";
    paint_path(painter, rect, 32.0, tail, 6.0, ground);
    paint_path(painter, rect, 32.0, tail, 3.0, petrol);
    painter.circle_filled(at(16.0, 18.0), 2.3 * scale, amber);
    let keyhole = vec![
        at(14.8, 19.2),
        at(17.2, 19.2),
        at(17.9, 23.8),
        at(14.1, 23.8),
    ];
    painter.add(Shape::convex_polygon(keyhole, amber, Stroke::NONE));
}

/// Paint SVG path data drawn on a `grid`-unit square into `rect`, with round ends.
pub fn paint_path(
    painter: &Painter,
    rect: Rect,
    grid: f32,
    path: &str,
    stroke: f32,
    color: Color32,
) {
    let scale = rect.width().min(rect.height()) / grid;
    let origin = rect.center() - Vec2::splat(grid / 2.0 * scale);
    let width = (stroke * scale).max(1.0);
    for line in outline(path) {
        let points: Vec<Pos2> = line
            .points
            .iter()
            .map(|p| origin + p.to_vec2() * scale)
            .collect();
        if line.closed {
            painter.add(Shape::closed_line(points, Stroke::new(width, color)));
        } else {
            // egui's lines end square: a dot at each end rounds them.
            for end in [points.first(), points.last()].into_iter().flatten() {
                painter.circle_filled(*end, width / 2.0, color);
            }
            painter.add(Shape::line(points, Stroke::new(width, color)));
        }
    }
}

/// One stroke of an outline, as points on the 24-unit grid.
#[derive(Debug, PartialEq)]
pub struct Line {
    pub points: Vec<Pos2>,
    pub closed: bool,
}

/// Read SVG path data into straight-line strokes. Curves and arcs are
/// broken into short segments. Malformed data stops the reading early, so
/// a mistake shows as a missing piece of the icon, and the tests catch it.
pub fn outline(path: &str) -> Vec<Line> {
    read(path).0
}

/// The strokes, and whatever was left unread.
fn read(path: &str) -> (Vec<Line>, &str) {
    let mut tokens = Tokens::new(path);
    let mut lines: Vec<Line> = Vec::new();
    let mut current: Vec<Pos2> = Vec::new();
    let mut at = Pos2::ZERO;
    let mut start = Pos2::ZERO;
    let mut command = 'M';
    let finish = |current: &mut Vec<Pos2>, lines: &mut Vec<Line>, closed: bool| {
        if current.len() > 1 {
            lines.push(Line {
                points: std::mem::take(current),
                closed,
            });
        }
        current.clear();
    };
    while let Some(next) = tokens.command_or_repeat(command) {
        command = next;
        let relative = command.is_ascii_lowercase();
        let base = if relative { at.to_vec2() } else { Vec2::ZERO };
        match command.to_ascii_uppercase() {
            'M' => {
                let Some(p) = tokens.point() else { break };
                finish(&mut current, &mut lines, false);
                at = p + base;
                start = at;
                current.push(at);
                // Further pairs after a move are lines.
                command = if relative { 'l' } else { 'L' };
            }
            'L' => {
                let Some(p) = tokens.point() else { break };
                at = p + base;
                current.push(at);
            }
            'H' => {
                let Some(x) = tokens.number() else { break };
                at.x = x + base.x;
                current.push(at);
            }
            'V' => {
                let Some(y) = tokens.number() else { break };
                at.y = y + base.y;
                current.push(at);
            }
            'C' => {
                let (Some(c1), Some(c2), Some(end)) =
                    (tokens.point(), tokens.point(), tokens.point())
                else {
                    break;
                };
                let (c1, c2, end) = (c1 + base, c2 + base, end + base);
                current.extend(cubic(at, c1, c2, end));
                at = end;
            }
            'A' => {
                let (Some(rx), Some(ry), Some(_rotation), Some(large), Some(sweep), Some(end)) = (
                    tokens.number(),
                    tokens.number(),
                    tokens.number(),
                    tokens.flag(),
                    tokens.flag(),
                    tokens.point(),
                ) else {
                    break;
                };
                let end = end + base;
                current.extend(arc(at, end, rx, ry, large, sweep));
                at = end;
            }
            'Z' => {
                at = start;
                finish(&mut current, &mut lines, true);
                current.push(at);
                // Numbers straight after a close are a mistake: stop there.
                command = '!';
            }
            _ => break,
        }
    }
    finish(&mut current, &mut lines, false);
    (lines, tokens.rest)
}

/// A cubic Bézier curve as points after its start.
fn cubic(p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2) -> Vec<Pos2> {
    const STEPS: usize = 12;
    (1..=STEPS)
        .map(|i| {
            let t = i as f32 / STEPS as f32;
            let u = 1.0 - t;
            let v = p0.to_vec2() * (u * u * u)
                + p1.to_vec2() * (3.0 * u * u * t)
                + p2.to_vec2() * (3.0 * u * t * t)
                + p3.to_vec2() * (t * t * t);
            v.to_pos2()
        })
        .collect()
}

/// An unrotated elliptical arc as points after its start, by the SVG
/// specification's conversion from end points to a centre (appendix B.2.4).
fn arc(from: Pos2, to: Pos2, rx: f32, ry: f32, large: bool, sweep: bool) -> Vec<Pos2> {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 || from == to {
        return vec![to];
    }
    let half = (from - to) / 2.0;
    // Radii too small to reach are scaled up until they just do.
    let reach = (half.x / rx).powi(2) + (half.y / ry).powi(2);
    if reach > 1.0 {
        rx *= reach.sqrt();
        ry *= reach.sqrt();
    }
    let numerator = (rx * ry).powi(2) - (rx * half.y).powi(2) - (ry * half.x).powi(2);
    let denominator = (rx * half.y).powi(2) + (ry * half.x).powi(2);
    let mut factor = (numerator / denominator).max(0.0).sqrt();
    if large == sweep {
        factor = -factor;
    }
    let centre_offset = vec2(factor * rx * half.y / ry, -factor * ry * half.x / rx);
    let centre = from.lerp(to, 0.5) + centre_offset;
    let angle = |p: Vec2| p.y.atan2(p.x);
    let start = angle(vec2(
        (half.x - centre_offset.x) / rx,
        (half.y - centre_offset.y) / ry,
    ));
    let end = angle(vec2(
        (-half.x - centre_offset.x) / rx,
        (-half.y - centre_offset.y) / ry,
    ));
    let mut delta = end - start;
    let full = std::f32::consts::TAU;
    if sweep && delta < 0.0 {
        delta += full;
    } else if !sweep && delta > 0.0 {
        delta -= full;
    }
    let steps = ((delta.abs() / full * 48.0).ceil() as usize).max(2);
    (1..=steps)
        .map(|i| {
            let a = start + delta * i as f32 / steps as f32;
            if i == steps {
                to
            } else {
                pos2(centre.x + rx * a.cos(), centre.y + ry * a.sin())
            }
        })
        .collect()
}

/// Commands, numbers and flags out of SVG path data.
struct Tokens<'a> {
    rest: &'a str,
}

impl<'a> Tokens<'a> {
    fn new(path: &'a str) -> Self {
        Tokens { rest: path }
    }

    fn skip_separators(&mut self) {
        self.rest = self
            .rest
            .trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
    }

    /// The next command letter, or `last` again when numbers follow at
    /// once. A letter this reader does not know ends the reading, unread.
    fn command_or_repeat(&mut self, last: char) -> Option<char> {
        self.skip_separators();
        let c = self.rest.chars().next()?;
        if "MmLlHhVvCcAaZz".contains(c) {
            self.rest = &self.rest[1..];
            Some(c)
        } else if c.is_ascii_alphabetic() {
            None
        } else {
            Some(last)
        }
    }

    fn number(&mut self) -> Option<f32> {
        self.skip_separators();
        let bytes = self.rest.as_bytes();
        let mut end = 0;
        if matches!(bytes.first(), Some(b'-' | b'+')) {
            end = 1;
        }
        let mut dot = false;
        while let Some(&b) = bytes.get(end) {
            match b {
                b'0'..=b'9' => end += 1,
                // A second dot starts the next number: ".5.5" is 0.5 then 0.5.
                b'.' if !dot => {
                    dot = true;
                    end += 1;
                }
                _ => break,
            }
        }
        let value = self.rest[..end].parse().ok()?;
        self.rest = &self.rest[end..];
        Some(value)
    }

    /// An arc's flag: one character, 0 or 1, which may touch what follows.
    fn flag(&mut self) -> Option<bool> {
        self.skip_separators();
        let flag = match self.rest.as_bytes().first()? {
            b'0' => false,
            b'1' => true,
            _ => return None,
        };
        self.rest = &self.rest[1..];
        Some(flag)
    }

    fn point(&mut self) -> Option<Pos2> {
        Some(pos2(self.number()?, self.number()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Icon; 10] = [
        Icon::Lock,
        Icon::Unlock,
        Icon::Hourglass,
        Icon::Check,
        Icon::Phone,
        Icon::Settings,
        Icon::Approvals,
        Icon::People,
        Icon::History,
        Icon::Setup,
    ];

    /// Every icon is read to its end and stays on its grid.
    #[test]
    fn every_icon_reads_whole_and_fits_the_grid() {
        for icon in ALL {
            let (lines, unread) = read(icon.path());
            assert_eq!(unread.trim(), "", "{icon:?} was not read to its end");
            assert!(!lines.is_empty(), "{icon:?} drew nothing");
            for line in &lines {
                for p in &line.points {
                    assert!(
                        (0.5..=23.5).contains(&p.x) && (0.5..=23.5).contains(&p.y),
                        "{icon:?} leaves the grid at {p:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_mistake_stops_the_reading() {
        let (lines, unread) = read("M4 4h4z5 5");
        assert_eq!(lines.len(), 1);
        assert_eq!(unread, "5 5");
        assert_eq!(read("M4 4h4Q1 1").1, "Q1 1");
        assert_eq!(read("M4 4L").0.len(), 0);
    }

    #[test]
    fn lines_and_closing() {
        let lines = outline("M4.5 16.5h3v3h-3z");
        assert_eq!(lines.len(), 1);
        assert!(lines[0].closed);
        assert_eq!(
            lines[0].points,
            vec![
                pos2(4.5, 16.5),
                pos2(7.5, 16.5),
                pos2(7.5, 19.5),
                pos2(4.5, 19.5)
            ]
        );
        // Pairs after a move are lines; a new move starts a new stroke.
        let lines = outline("M4 7h9M17 7h3");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1].points, vec![pos2(17.0, 7.0), pos2(20.0, 7.0)]);
        let lines = outline("M9.5 5.5 12 3l2.5 2.5");
        assert_eq!(
            lines[0].points,
            vec![pos2(9.5, 5.5), pos2(12.0, 3.0), pos2(14.5, 5.5)]
        );
    }

    /// The lock's shackle rises from 8 to 16 across the top: the sweep
    /// flag decides which way an arc bends.
    #[test]
    fn an_arc_bends_the_way_its_sweep_flag_says() {
        let lines = outline("M8 7.5a4 4 0 0 1 8 0");
        let points = &lines[0].points;
        assert_eq!(*points.last().unwrap(), pos2(16.0, 7.5));
        let top = points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        assert!((top - 3.5).abs() < 0.05, "the shackle's top is at {top}");
        // The other sweep bends down.
        let lines = outline("M8 7.5a4 4 0 0 0 8 0");
        let bottom = lines[0].points.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!((bottom - 11.5).abs() < 0.05, "it bends down to {bottom}");
    }

    /// Two half circles with the large-arc flag make the person's head.
    #[test]
    fn a_circle_from_two_arcs() {
        let lines = outline("M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18z");
        let centre = pos2(12.0, 12.0);
        for p in &lines[0].points {
            assert!(
                (p.distance(centre) - 9.0).abs() < 0.05,
                "{p:?} is off the circle"
            );
        }
    }

    #[test]
    fn numbers_written_close_together() {
        let mut t = Tokens::new("-2.9 7.8-7 9.5.5");
        let read: Vec<f32> = std::iter::from_fn(|| t.number()).collect();
        assert_eq!(read, vec![-2.9, 7.8, -7.0, 9.5, 0.5]);
    }
}
