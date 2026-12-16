//! Looking for a phone stops by itself after a while, so the app does not
//! try forever when nothing is plugged in (docs/src/guide/desktop-app.md,
//! "Connecting"). It keeps looking while the only problem is USB access on
//! Linux: writing the udev rule and plugging the phone in again then
//! connects with no further click.

use std::time::{Duration, Instant};

use eframe::egui;

use super::{App, Conn};

/// How long the app looks for a phone before it stops.
pub const SEARCH_LIMIT: Duration = Duration::from_secs(120);

/// How the search for a phone is going.
#[derive(Default)]
pub struct Search {
    /// When this search started; None while not looking.
    since: Option<Instant>,
    /// Why the last search stopped by itself, until the next one starts.
    stopped: Option<String>,
}

impl Search {
    /// Why the last search stopped by itself, shown by the Connect card.
    pub fn stopped(&self) -> Option<&str> {
        self.stopped.as_deref()
    }

    /// A search is starting: forget why the last one stopped.
    pub fn restart(&mut self) {
        self.since = None;
        self.stopped = None;
    }

    /// Wind the clock back, as if this search had started `ago`.
    #[cfg(test)]
    pub fn started_ago(&mut self, ago: Duration) {
        self.since = Instant::now().checked_sub(ago);
    }
}

impl App {
    /// Stop looking once [`SEARCH_LIMIT`] has passed without reaching a phone.
    pub(super) fn limit_search(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let last_word = match &self.conn {
            Conn::Connecting(waiting) => waiting
                .clone()
                .unwrap_or_else(|| "no phone was found".into()),
            Conn::Lost(why) => why.clone(),
            Conn::Idle | Conn::Connected(_) => {
                self.search.since = None;
                return;
            }
        };
        if crate::phone::no_usb_access(&self.conn) {
            // The fix is on this computer and a replug finishes it: keep looking.
            self.search.since = None;
            return;
        }
        let since = *self.search.since.get_or_insert(now);
        if now.duration_since(since) < SEARCH_LIMIT {
            ctx.request_repaint_after(Duration::from_secs(1));
            return;
        }
        tracing::info!(
            seconds = SEARCH_LIMIT.as_secs(),
            why = %last_word,
            "stopped looking for the phone"
        );
        self.watch.disconnect();
        self.conn = Conn::Idle;
        self.search.since = None;
        self.search.stopped = Some(last_word);
    }
}
