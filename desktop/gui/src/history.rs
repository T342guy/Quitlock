//! The History page: the phone's event log, newest first, with whether its
//! hash chain holds.

use eframe::egui::{self, RichText, ScrollArea};
use quitlock_core::eventlog::{Chain, Tone};
use quitlock_core::watch::Snapshot;
use quitlock_core::{files, inspect};

use crate::app::{Intent, Shared};
use crate::theme::{self, Weight};

#[derive(Default)]
pub struct Page {
    selected: Option<usize>,
}

impl Page {
    pub fn ui(&mut self, ui: &mut egui::Ui, shared: &Shared) -> Vec<Intent> {
        theme::column(ui, |ui| self.page(ui, shared))
    }

    /// The page: its header, the entries, and the chosen one's details beside them.
    fn page(&mut self, ui: &mut egui::Ui, shared: &Shared) -> Vec<Intent> {
        let mut intents = Vec::new();
        let p = theme::palette(ui.ctx());
        let Some(snap) = shared.snap else {
            theme::page_header(ui, "History", |_| {});
            theme::island(ui, |ui| {
                theme::prose(ui, "Connect to the phone to read its history.");
            });
            return intents;
        };
        theme::page_header(ui, "History", |ui| {
            if theme::secondary(ui, "Save a copy…", !snap.lines.is_empty()) {
                let name = format!(
                    "quitlock-log-{}.txt",
                    files::compact_time(files::now_ms().unwrap_or(0))
                );
                intents.push(Intent::Save {
                    purpose: "Save the history (quitlock log verify checks it)".into(),
                    name,
                    note: Some("`quitlock log verify` on that file checks its hash chain.".into()),
                    bytes: snap
                        .lines
                        .iter()
                        .map(|l| format!("{l}\n"))
                        .collect::<String>()
                        .into_bytes(),
                });
            }
        });
        egui::Panel::right("history-detail")
            .exact_size(360.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                left: theme::GAP as i8,
                ..Default::default()
            }))
            .show(ui, |ui| {
                theme::island(ui, |ui| {
                    match self.selected.and_then(|i| snap.history.get(i)) {
                        None => theme::muted(ui, "Choose an entry to see its details."),
                        Some(d) => {
                            theme::title(ui, &d.text);
                            theme::muted(ui, inspect::format_time(d.entry.time_ms));
                            ui.add_space(4.0);
                            for detail in &d.details {
                                if let Some(rest) = detail.strip_prefix("LOOSENS ") {
                                    ui.horizontal_wrapped(|ui| {
                                        theme::change_tag(ui, false);
                                        ui.label(rest);
                                    });
                                } else if let Some(rest) = detail.strip_prefix("tightens ") {
                                    ui.horizontal_wrapped(|ui| {
                                        theme::change_tag(ui, true);
                                        ui.label(rest);
                                    });
                                } else {
                                    ui.label(detail);
                                }
                            }
                            if d.details.is_empty() {
                                theme::muted(ui, "No details.");
                            }
                        }
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show(ui, |ui| {
                theme::island(ui, |ui| {
                    chain(ui, snap);
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().interact_size.y = 32.0;
                            ui.spacing_mut().button_padding.x = 10.0;
                            for (i, d) in snap.history.iter().enumerate().rev() {
                                let color = match d.tone {
                                    Tone::Plain => p.ink,
                                    Tone::Good => p.held.text,
                                    Tone::Notice => p.waiting.text,
                                    Tone::Alert => p.loosening.text,
                                };
                                let row = ui.selectable_label(
                                    self.selected == Some(i),
                                    RichText::new(format!(
                                        "{}   {}",
                                        short_time(d.entry.time_ms),
                                        d.text
                                    ))
                                    .color(color),
                                );
                                if row.clicked() {
                                    self.selected = Some(i);
                                }
                            }
                        });
                });
            });
        intents
    }
}

/// Whether the log's hash chain holds.
fn chain(ui: &mut egui::Ui, snap: &Snapshot) {
    let p = theme::palette(ui.ctx());
    match &snap.chain {
        Chain::Empty => theme::muted(ui, "The history is empty."),
        Chain::Intact { from_start } => {
            ui.label(
                RichText::new(format!(
                    "✔ {} entries; the hash chain is intact{}.",
                    snap.lines.len(),
                    if *from_start {
                        ""
                    } else {
                        " (older entries are gone)"
                    }
                ))
                .color(p.held.text),
            );
        }
        Chain::Broken { position, why } => {
            ui.label(
                RichText::new(format!(
                    "⚠ The hash chain is broken at entry {}: {why}. Entries were changed, removed or reordered.",
                    position + 1
                ))
                .color(p.loosening.text)
                .semibold(),
            );
        }
    }
}

/// `2026-11-15 14:32` without the zone.
fn short_time(ms: u64) -> String {
    inspect::format_time(ms)
        .trim_end_matches(" UTC")
        .to_string()
}
