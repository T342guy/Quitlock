//! Arrow-key prompts drawn inline in the terminal, for `ui`'s questions when
//! a person is at a colour terminal. Each one redraws itself in place while
//! it is answered and then collapses to one line, `◇ Question · answer`, so
//! the scrollback reads as a record of what was chosen. Built on crossterm
//! (through ratatui, which the dashboard already uses): no other library.
//!
//! Ctrl-C or Esc stops with an `Interrupted` error, after putting the
//! terminal back as it was.

use std::io::{self, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ratatui::crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    queue,
    style::Print,
    terminal::{self, ClearType},
};

use crate::ui::{Paint, Stream, paint, paint_for};

pub const ACTIVE: &str = "◆";
pub const DONE: &str = "◇";

/// Raw mode and a hidden cursor while it lives; both undone on drop, also on an error.
struct Raw;

impl Raw {
    fn on() -> io::Result<Raw> {
        terminal::enable_raw_mode()?;
        let guard = Raw;
        queue!(io::stdout(), cursor::Hide)?;
        Ok(guard)
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        let mut out = io::stdout();
        let _ = queue!(out, cursor::Show);
        let _ = out.flush();
        let _ = terminal::disable_raw_mode();
    }
}

fn interrupted() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "stopped")
}

fn next_key() -> io::Result<KeyEvent> {
    loop {
        if let Event::Key(key) = event::read()?
            && key.kind != KeyEventKind::Release
        {
            return Ok(key);
        }
    }
}

fn is_stop(key: &KeyEvent) -> bool {
    key.code == KeyCode::Esc
        || (key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('d')))
}

fn width() -> usize {
    terminal::size().map_or(80, |(w, _)| usize::from(w).max(20))
}

/// `text` cut to `max` characters, with an ellipsis if it was longer.
pub fn fit(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let mut cut: String = text.chars().take(max.saturating_sub(1)).collect();
        cut.push('…');
        cut
    }
}

/// Lines drawn by the last frame, so the next one can replace them.
struct Frame {
    lines: u16,
}

impl Frame {
    fn new() -> Frame {
        Frame { lines: 0 }
    }

    /// Replace what was drawn with `lines`, one terminal row each (callers fit them).
    fn draw(&mut self, lines: &[String]) -> io::Result<()> {
        let mut out = io::stdout();
        self.rewind(&mut out)?;
        for line in lines {
            queue!(out, Print(line), Print("\r\n"))?;
        }
        out.flush()?;
        self.lines = lines.len() as u16;
        Ok(())
    }

    fn rewind(&mut self, out: &mut impl Write) -> io::Result<()> {
        if self.lines > 0 {
            queue!(out, cursor::MoveToPreviousLine(self.lines))?;
        }
        queue!(
            out,
            cursor::MoveToColumn(0),
            terminal::Clear(ClearType::FromCursorDown)
        )?;
        self.lines = 0;
        Ok(())
    }
}

/// The one line a prompt leaves behind.
fn answered(question: &str, answer: &str) -> String {
    let max = width().saturating_sub(4);
    let question = question.trim().trim_end_matches(':');
    let q = fit(question, max);
    let answer = answer.split_whitespace().collect::<Vec<_>>().join(" ");
    let answer = answer.as_str();
    let room = max.saturating_sub(q.chars().count() + 3);
    if answer.is_empty() || room < 4 {
        format!("{} {}", paint(Paint::Dim, DONE), q)
    } else {
        format!(
            "{} {} {} {}",
            paint(Paint::Dim, DONE),
            q,
            paint(Paint::Dim, "·"),
            paint(Paint::Cyan, fit(answer, room))
        )
    }
}

fn hint(text: &str) -> String {
    format!(
        "  {}",
        paint(Paint::Dim, fit(text, width().saturating_sub(3)))
    )
}

/// A menu moved through with the arrow keys (or j/k, or a number); Enter chooses.
pub fn select(question: &str, options: &[&str], default: Option<usize>) -> io::Result<usize> {
    let count = options.len();
    let mut at = default.unwrap_or(0).min(count.saturating_sub(1));
    let max = width().saturating_sub(5);
    let mut frame = Frame::new();
    let chosen = {
        let _raw = Raw::on()?;
        loop {
            let mut lines = vec![format!(
                "{} {}",
                paint(Paint::Cyan, ACTIVE),
                paint(Paint::Bold, fit(question.trim(), max + 2))
            )];
            for (i, option) in options.iter().enumerate() {
                let text = fit(option, max);
                lines.push(if i == at {
                    format!("  {} {}", paint(Paint::Cyan, "●"), paint(Paint::Bold, text))
                } else {
                    format!("  {} {}", paint(Paint::Dim, "○"), text)
                });
            }
            lines.push(hint(if count < 10 {
                "↑/↓ to move, Enter to choose, or the option's number"
            } else {
                "↑/↓ to move, Enter to choose"
            }));
            frame.draw(&lines)?;
            let key = next_key()?;
            if is_stop(&key) {
                frame.rewind(&mut io::stdout())?;
                io::stdout().flush()?;
                return Err(interrupted());
            }
            match key.code {
                KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => {
                    at = (at + count - 1) % count
                }
                KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => at = (at + 1) % count,
                KeyCode::Home => at = 0,
                KeyCode::End => at = count - 1,
                KeyCode::Enter => break at,
                KeyCode::Char(c) => {
                    if let Some(n) = c.to_digit(10).map(|n| n as usize)
                        && (1..=count).contains(&n)
                        && count < 10
                    {
                        at = n - 1;
                    }
                }
                _ => {}
            }
        }
    };
    frame.draw(&[answered(question, options[chosen])])?;
    Ok(chosen)
}

/// Yes or no: ←/→ to switch, Enter to take it, or y/n at once.
pub fn confirm(question: &str, default: bool) -> io::Result<bool> {
    let mut yes = default;
    let mut frame = Frame::new();
    let max = width().saturating_sub(20);
    let answer = {
        let _raw = Raw::on()?;
        loop {
            let (y, n) = if yes {
                (
                    format!("{} {}", paint(Paint::Cyan, "●"), paint(Paint::Bold, "Yes")),
                    format!("{} No", paint(Paint::Dim, "○")),
                )
            } else {
                (
                    format!("{} Yes", paint(Paint::Dim, "○")),
                    format!("{} {}", paint(Paint::Cyan, "●"), paint(Paint::Bold, "No")),
                )
            };
            frame.draw(&[
                format!(
                    "{} {}",
                    paint(Paint::Cyan, ACTIVE),
                    paint(Paint::Bold, fit(question.trim(), max))
                ),
                format!("  {y}  {n}"),
            ])?;
            let key = next_key()?;
            if is_stop(&key) {
                frame.rewind(&mut io::stdout())?;
                io::stdout().flush()?;
                return Err(interrupted());
            }
            match key.code {
                KeyCode::Left | KeyCode::Right | KeyCode::Tab | KeyCode::Char('h' | 'l') => {
                    yes = !yes
                }
                KeyCode::Char('y' | 'Y') => break true,
                KeyCode::Char('n' | 'N') => break false,
                KeyCode::Enter => break yes,
                _ => {}
            }
        }
    };
    frame.draw(&[answered(question, if answer { "Yes" } else { "No" })])?;
    Ok(answer)
}

/// Wait for Enter, with the reason shown; it collapses to a done line.
pub fn pause(text: &str) -> io::Result<()> {
    let mut frame = Frame::new();
    let max = width().saturating_sub(3);
    {
        let _raw = Raw::on()?;
        frame.draw(&[
            format!(
                "{} {}",
                paint(Paint::Cyan, ACTIVE),
                paint(Paint::Bold, fit(text, max))
            ),
            hint("Enter to go on"),
        ])?;
        loop {
            let key = next_key()?;
            if is_stop(&key) {
                frame.rewind(&mut io::stdout())?;
                io::stdout().flush()?;
                return Err(interrupted());
            }
            if key.code == KeyCode::Enter {
                break;
            }
        }
    }
    frame.draw(&[answered(text, "")])
}

/// A line of text, typed in the terminal's own line editing (so paste and
/// backspace work as usual), then collapsed like the other prompts.
pub fn text(question: &str) -> io::Result<String> {
    let mut out = io::stdout();
    let max = width().saturating_sub(3);
    queue!(
        out,
        Print(format!(
            "{} {}\r\n  {} ",
            paint(Paint::Cyan, ACTIVE),
            paint(Paint::Bold, fit(question.trim(), max)),
            paint(Paint::Cyan, "›")
        ))
    )?;
    out.flush()?;
    let mut line = String::new();
    if io::stdin().read_line(&mut line)? == 0 {
        println!();
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "stopped: no answer",
        ));
    }
    let answer = line.trim().to_string();
    // Two rows, unless the answer wrapped; then leave it as typed.
    if answer.chars().count() + 4 < width() {
        let mut frame = Frame { lines: 2 };
        frame.draw(&[answered(question, &answer)])?;
    }
    Ok(answer)
}

/// A PIN or password, not echoed. It collapses to a row of dots that does
/// not give away its length.
pub fn secret(question: &str) -> io::Result<String> {
    let max = width().saturating_sub(6);
    let label = question.trim().trim_end_matches(':');
    let value = rpassword::prompt_password(format!(
        "{} {} {} ",
        paint(Paint::Cyan, ACTIVE),
        paint(Paint::Bold, fit(label, max)),
        paint(Paint::Cyan, "›")
    ))?;
    let mut frame = Frame { lines: 1 };
    frame.draw(&[answered(label, "••••••••")])?;
    Ok(value)
}

/// Show `text` with a turning mark on stderr while `work` runs, then clear
/// it: whether the work succeeded is for the caller to say.
/// `work` must not print: its output would land in the middle of the line.
pub fn spin<T>(text: &str, work: impl FnOnce() -> T) -> T {
    let stop = Arc::new(AtomicBool::new(false));
    let shown = fit(text, width().saturating_sub(4));
    let drawer = {
        let stop = Arc::clone(&stop);
        let shown = shown.clone();
        std::thread::spawn(move || {
            let frames = ['◐', '◓', '◑', '◒'];
            let mut i = 0;
            let mut err = io::stderr();
            let _ = queue!(err, cursor::Hide);
            while !stop.load(Ordering::Relaxed) {
                let _ = queue!(
                    err,
                    cursor::MoveToColumn(0),
                    Print(format!(
                        "{} {shown}",
                        paint_for(Stream::Err, Paint::Cyan, frames[i % frames.len()])
                    ))
                );
                let _ = err.flush();
                i += 1;
                std::thread::sleep(Duration::from_millis(90));
            }
            let _ = queue!(
                err,
                cursor::MoveToColumn(0),
                terminal::Clear(ClearType::CurrentLine),
                cursor::Show
            );
            let _ = err.flush();
        })
    };
    let result = work();
    stop.store(true, Ordering::Relaxed);
    let _ = drawer.join();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_cut_with_an_ellipsis() {
        assert_eq!(fit("short", 10), "short");
        assert_eq!(fit("exactly ten", 11), "exactly ten");
        assert_eq!(fit("much too long for this", 8), "much to…");
        assert_eq!(fit("ünïcödé text", 5), "ünïc…");
    }
}
