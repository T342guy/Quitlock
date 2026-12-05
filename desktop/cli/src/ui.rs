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

pub use quitlock_core::style::{change_tag, Paint};

fn code(paint: Paint) -> &'static str {
    match paint {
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

/// Colours the library's text the way [`paint`] does (installed at start).
pub fn install_painter() {
    quitlock_core::style::set_painter(|p, text| paint(p, text));
}

/// `text` in `paint` for stdout.
pub fn paint(paint: Paint, text: impl Display) -> String {
    paint_for(Stream::Out, paint, text)
}

pub fn paint_for(stream: Stream, paint: Paint, text: impl Display) -> String {
    if enabled(stream) {
        format!("\x1b[{}m{text}\x1b[0m", code(paint))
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
    eprintln!("{} {text}", paint_for(Stream::Err, Paint::Cyan, "◌"));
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

/// Warn about blocklist entries the phone needs, and allowed browsers that
/// ignore QuitLock's settings, if any.
pub fn warn_needed(config: &quitlock_core::config::Config) {
    if let Some(warning) = quitlock_core::config::needed_warning(config) {
        warn(warning);
    }
    for warning in quitlock_core::config::browser_warnings(config) {
        warn(warning);
    }
}

// --- Questions -------------------------------------------------------------

use std::io::{BufRead, Write};

/// Whether a person is there to answer: stdin and stdout are both terminals.
pub fn interactive() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

/// Whether questions use the arrow-key prompts (`crate::prompt`): a person at
/// a terminal that shows colour. Otherwise they are numbered and typed, which
/// also works from a script or a pipe.
pub fn fancy() -> bool {
    interactive() && enabled(Stream::Out) && enabled(Stream::Err)
}

/// The error for a question that got no answer (end of input, Ctrl-D).
fn no_answer() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "stopped: no answer")
}

/// Ask on stdout and read one line from stdin, trimmed. An error at end of input.
pub fn ask(question: &str) -> std::io::Result<String> {
    if fancy() {
        return crate::prompt::text(question);
    }
    ask_from(&mut std::io::stdin().lock(), question)
}

pub fn ask_from(input: &mut impl BufRead, question: &str) -> std::io::Result<String> {
    print!("{question} ");
    std::io::stdout().flush()?;
    let mut line = String::new();
    if input.read_line(&mut line)? == 0 {
        println!();
        return Err(no_answer());
    }
    Ok(line.trim().to_string())
}

/// `y`/`yes` or `n`/`no` in any case; empty takes `default`. None for anything else.
pub fn parse_yes_no(answer: &str, default: bool) -> Option<bool> {
    match answer.trim().to_ascii_lowercase().as_str() {
        "" => Some(default),
        "y" | "yes" => Some(true),
        "n" | "no" => Some(false),
        _ => None,
    }
}

/// A yes-or-no question, `[Y/n]` or `[y/N]` after it; asked again until it is answered.
pub fn yes_no(question: &str, default: bool) -> std::io::Result<bool> {
    if fancy() {
        return crate::prompt::confirm(question, default);
    }
    yes_no_from(&mut std::io::stdin().lock(), question, default)
}

pub fn yes_no_from(
    input: &mut impl BufRead,
    question: &str,
    default: bool,
) -> std::io::Result<bool> {
    let hint = if default { "[Y/n]" } else { "[y/N]" };
    loop {
        if let Some(answer) =
            parse_yes_no(&ask_from(input, &format!("{question} {hint}"))?, default)
        {
            return Ok(answer);
        }
        println!("  Answer y or n.");
    }
}

/// Ask for `word` to be typed exactly (any case): for approving something on purpose.
pub fn confirm_typed(question: &str, word: &str) -> std::io::Result<bool> {
    Ok(ask(question)?.eq_ignore_ascii_case(word))
}

/// The number typed for a menu of `count` choices (1 to `count`), or `default` for an empty answer.
pub fn parse_choice(answer: &str, count: usize, default: Option<usize>) -> Option<usize> {
    let answer = answer.trim();
    if answer.is_empty() {
        return default;
    }
    match answer.parse::<usize>() {
        Ok(n) if (1..=count).contains(&n) => Some(n - 1),
        _ => None,
    }
}

/// A numbered menu; returns the index chosen. `default` is taken on Enter.
pub fn choose(question: &str, options: &[&str], default: Option<usize>) -> std::io::Result<usize> {
    if fancy() {
        return crate::prompt::select(question, options, default);
    }
    choose_from(&mut std::io::stdin().lock(), question, options, default)
}

pub fn choose_from(
    input: &mut impl BufRead,
    question: &str,
    options: &[&str],
    default: Option<usize>,
) -> std::io::Result<usize> {
    println!("{question}");
    for (i, option) in options.iter().enumerate() {
        let mark = if Some(i) == default {
            paint(Paint::Dim, " (default)")
        } else {
            String::new()
        };
        println!("  {}  {option}{mark}", paint(Paint::Bold, i + 1));
    }
    let prompt = match default {
        Some(d) => format!("Choose 1-{} [{}]:", options.len(), d + 1),
        None => format!("Choose 1-{}:", options.len()),
    };
    loop {
        if let Some(i) = parse_choice(&ask_from(input, &prompt)?, options.len(), default) {
            return Ok(i);
        }
        println!("  Type a number from 1 to {}.", options.len());
    }
}

/// Wait for Enter, on a terminal only.
pub fn press_enter(text: &str) -> std::io::Result<()> {
    if fancy() {
        return crate::prompt::pause(text);
    }
    if std::io::stdin().is_terminal() {
        ask_from(&mut std::io::stdin().lock(), text)?;
    }
    Ok(())
}

/// Ask for a PIN or password without echoing it.
pub fn secret(question: &str) -> std::io::Result<String> {
    if fancy() {
        crate::prompt::secret(question)
    } else {
        rpassword::prompt_password(question)
    }
}

/// Run `work` with a turning mark beside `text` on a terminal, and quietly
/// otherwise. `work` must not print.
pub fn spin<T>(text: &str, work: impl FnOnce() -> T) -> T {
    if fancy() {
        crate::prompt::spin(text, work)
    } else {
        work()
    }
}

// --- Guided flows ------------------------------------------------------------

/// The opening line of a guided flow such as `quitlock setup`.
pub fn intro(title: &str) {
    println!();
    println!("{} {}", paint(Paint::Cyan, "┌"), paint(Paint::Bold, title));
}

/// The closing line of a guided flow.
pub fn outro(text: &str) {
    println!();
    println!("{} {}", paint(Paint::Green, "└"), paint(Paint::Bold, text));
    println!();
}

/// `◆ Step 2 of 5 · The phone`, with a blank line before it.
pub fn step(n: usize, of: usize, title: &str) {
    println!();
    println!(
        "{} {} {}",
        paint(Paint::Cyan, crate::prompt::ACTIVE),
        paint(Paint::Dim, format!("Step {n} of {of} ·")),
        paint(Paint::Bold, title)
    );
}

/// Rows under a title, with a rule down the left: a summary to read before
/// going on. No right edge, so long rows never break the frame.
pub fn panel(title: &str, rows: &[String]) {
    println!(
        "  {} {}",
        paint(Paint::Dim, "╭─"),
        paint(Paint::Bold, title)
    );
    for row in rows {
        println!("  {} {row}", paint(Paint::Dim, "│"));
    }
    println!("  {}", paint(Paint::Dim, "╰─"));
}

/// A `label  value` row for [panel], the label aligned.
pub fn row(label: &str, value: impl Display) -> String {
    format!("{}  {value}", paint(Paint::Dim, format!("{label:<12}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yes_no_answers() {
        assert_eq!(parse_yes_no("", true), Some(true));
        assert_eq!(parse_yes_no("  ", false), Some(false));
        assert_eq!(parse_yes_no("Y", false), Some(true));
        assert_eq!(parse_yes_no("yes", false), Some(true));
        assert_eq!(parse_yes_no("No", true), Some(false));
        assert_eq!(parse_yes_no("maybe", true), None);
    }

    #[test]
    fn yes_no_asks_again_until_answered() {
        let mut input = std::io::Cursor::new("what\ny\n");
        assert!(yes_no_from(&mut input, "Go?", false).unwrap());
        let mut empty = std::io::Cursor::new("");
        assert_eq!(
            yes_no_from(&mut empty, "Go?", true).unwrap_err().kind(),
            std::io::ErrorKind::UnexpectedEof
        );
    }

    #[test]
    fn menu_choices() {
        assert_eq!(parse_choice("2", 3, None), Some(1));
        assert_eq!(parse_choice("", 3, Some(0)), Some(0));
        assert_eq!(parse_choice("", 3, None), None);
        assert_eq!(parse_choice("0", 3, None), None);
        assert_eq!(parse_choice("4", 3, None), None);
        assert_eq!(parse_choice("two", 3, None), None);
        let mut input = std::io::Cursor::new("9\n\n3\n");
        assert_eq!(
            choose_from(&mut input, "Pick", &["a", "b", "c"], None).unwrap(),
            2
        );
    }
}
