//! Emphasis in text the library writes for people (bundle summaries,
//! config rows). The library never decides how emphasis looks: each program
//! installs a painter once at start (the CLI's colours a terminal; the
//! desktop app keeps text plain and styles it itself). With no painter,
//! text stays plain.

use std::fmt::Display;
use std::sync::OnceLock;

/// The kinds of emphasis the library asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Bold,
    Dim,
    Green,
    Yellow,
    Red,
    Blue,
    Magenta,
    Cyan,
}

/// Turns text and a [`Paint`] into what the program shows.
pub type Painter = fn(Paint, &str) -> String;

static PAINTER: OnceLock<Painter> = OnceLock::new();

/// Install the program's painter. Only the first call counts.
pub fn set_painter(painter: Painter) {
    let _ = PAINTER.set(painter);
}

/// `text` with `paint`, as the installed painter shows it.
pub fn paint(paint: Paint, text: impl Display) -> String {
    let text = text.to_string();
    match PAINTER.get() {
        Some(painter) => painter(paint, &text),
        None => text,
    }
}

/// `tightens` in green, `LOOSENS` in yellow, for config diffs.
pub fn change_tag(tightening: bool) -> String {
    if tightening {
        paint(Paint::Green, "tightens")
    } else {
        paint(Paint::Yellow, "LOOSENS ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_without_a_painter() {
        assert_eq!(paint(Paint::Red, "x"), "x");
        assert_eq!(change_tag(true), "tightens");
    }
}
