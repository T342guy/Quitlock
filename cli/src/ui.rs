//! Terminal output: colour where it helps, plain text where it cannot be
//! shown. Colour is used only when the stream is a terminal and `NO_COLOR`
//! is not set (https://no-color.org); `CLICOLOR_FORCE=1` turns it on anyway.

use std::fmt::Display;
use std::io::IsTerminal;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Out,
    Err,
}

fn enabled(stream: Stream) -> bool {
    static OUT: OnceLock<bool> = OnceLock::new();
    static ERR: OnceLock<bool> = OnceLock::new();
    let cell = if stream == Stream::Out { &OUT } else { &ERR };
    *cell.get_or_init(|| {
        if std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()) {
            return false;
        }
        if std::env::var("CLICOLOR_FORCE").is_ok_and(|v| v != "0") {
            return true;
        }
        let tty = match stream {
            Stream::Out => std::io::stdout().is_terminal(),
            Stream::Err => std::io::stderr().is_terminal(),
        };
        tty && ansi()
    })
}

/// Older Windows consoles need escape codes switched on first.
#[cfg(windows)]
fn ansi() -> bool {
    ratatui::crossterm::ansi_support::supports_ansi()
}

#[cfg(not(windows))]
fn ansi() -> bool {
    std::env::var("TERM").map_or(true, |term| term != "dumb")
}

#[derive(Clone, Copy)]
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

impl Paint {
    fn code(self) -> &'static str {
        match self {
            Paint::Bold => "1",
            Paint::Dim => "2",
            Paint::Green => "1;32",
            Paint::Yellow => "1;33",
            Paint::Red => "1;31",
            Paint::Blue => "1;34",
            Paint::Magenta => "1;35",
            Paint::Cyan => "36",
        }
    }
}

/// `text` in `paint` for stdout.
pub fn paint(paint: Paint, text: impl Display) -> String {
    paint_for(Stream::Out, paint, text)
}

pub fn paint_for(stream: Stream, paint: Paint, text: impl Display) -> String {
    if enabled(stream) {
        format!("\x1b[{}m{text}\x1b[0m", paint.code())
    } else {
        text.to_string()
    }
}

/// A heading line: `== Title`.
pub fn heading(text: &str) {
    println!("{}", paint(Paint::Bold, text));
}

/// A `Label:  value` line with the label aligned.
pub fn field(label: &str, value: impl Display) {
    println!("  {}  {value}", paint(Paint::Dim, format!("{label:<12}")));
}

pub fn ok(text: impl Display) {
    println!("{} {text}", paint(Paint::Green, "✓"));
}

pub fn info(text: impl Display) {
    println!("{} {text}", paint(Paint::Blue, "›"));
}

/// Something the user should know before going on. To stderr.
pub fn warn(text: impl Display) {
    eprintln!(
        "{} {text}",
        paint_for(Stream::Err, Paint::Yellow, "warning:")
    );
}

pub fn error(text: impl Display) {
    eprintln!("{} {text}", paint_for(Stream::Err, Paint::Red, "error:"));
}

/// A step the CLI is waiting on, to stderr so output stays clean.
pub fn waiting(text: impl Display) {
    eprintln!("{} {text}", paint_for(Stream::Err, Paint::Cyan, "…"));
}

/// The phone's lifecycle state, coloured: armed green, unarmed amber.
pub fn state(state: &str) -> String {
    match state {
        "armed" => paint(Paint::Green, "● ARMED"),
        "unarmed" => paint(Paint::Yellow, "● not armed"),
        "not_owner" => paint(Paint::Dim, "● not set up (not device owner)"),
        other => other.to_string(),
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
