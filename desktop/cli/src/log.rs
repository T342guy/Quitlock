//! Showing the phone's history of changes (`quitlock log pull` and
//! `log verify`; docs/src/protocol/event-log.md).

use quitlock_core::eventlog::{self, Chain, Tone};
use quitlock_core::inspect;

use crate::AnyError;
use crate::ui::{self, Paint, paint};

/// Show a log, newest last, with what each change did.
pub(crate) fn show_log(lines: &[String], last: Option<usize>) -> Result<(), AnyError> {
    let chain = eventlog::verify(lines);
    let mut entries = Vec::new();
    for line in lines {
        entries.push(
            eventlog::parse(line).map_err(|e| format!("the log has an unreadable entry: {e}"))?,
        );
    }
    let described = eventlog::describe_all(&entries);
    let skip = last.map_or(0, |n| described.len().saturating_sub(n));
    for d in &described[skip..] {
        let text = match d.tone {
            Tone::Plain => d.text.clone(),
            Tone::Good => paint(Paint::Green, &d.text),
            Tone::Notice => paint(Paint::Yellow, &d.text),
            Tone::Alert => paint(Paint::Red, &d.text),
        };
        println!(
            "{}  {text}",
            paint(Paint::Dim, inspect::format_time(d.entry.time_ms))
        );
        for detail in &d.details {
            let detail = if let Some(rest) = detail.strip_prefix("LOOSENS ") {
                format!("{} {rest}", ui::change_tag(false))
            } else if let Some(rest) = detail.strip_prefix("tightens ") {
                format!("{} {rest}", ui::change_tag(true))
            } else {
                paint(Paint::Dim, detail)
            };
            println!("                      {detail}");
        }
    }
    println!();
    match chain {
        Chain::Empty => ui::info("The log is empty."),
        Chain::Intact { from_start } => {
            ui::ok(format!("{} entries; the hash chain is intact.", lines.len()));
            if !from_start {
                println!("  The phone keeps the newest 5000 entries, so older ones are gone and the first link cannot be checked.");
            }
            println!(
                "  {}",
                paint(Paint::Dim, "The chain shows entries were not edited or removed afterwards. It is read over an unsigned connection, so it is a record, not proof.")
            );
        }
        Chain::Broken { position, why } => {
            return Err(format!(
                "the hash chain is BROKEN at line {}: {why}. Entries were changed, removed or reordered after they were written.",
                position + 1
            )
            .into())
        }
    }
    Ok(())
}
