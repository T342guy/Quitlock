//! Closing the window while work runs. Closing stops a send, a setup or a
//! download part way, so the person is asked first
//! (docs/src/guide/desktop-app.md, "Closing the window").

use eframe::egui::{self, ViewportCommand};

use super::App;

/// Where a request to close the window stands.
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Closing {
    /// No close asked for, or it was turned down.
    #[default]
    No,
    /// Work runs: asking whether to close anyway.
    Asking,
    /// The person chose to close anyway: let the window go.
    Anyway,
}

/// Work that closing would cut short, and what that means for the person.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Running {
    Job,
    Setup,
    Download,
}

impl Running {
    fn words(self) -> &'static str {
        match self {
            Running::Job => {
                "QuitLock is still talking to the phone. If you close now you will not see whether it got what was sent; connect again afterwards and look."
            }
            Running::Setup => {
                "Setup is still working on the phone. Stopping it part way can leave the phone half set up."
            }
            Running::Download => {
                "The QuitLock app is still downloading for an update. Closing stops the download; nothing has been sent to the phone yet."
            }
        }
    }
}

impl App {
    /// The work running now that closing would stop.
    fn running(&mut self, ctx: &egui::Context) -> Vec<Running> {
        let mut running = Vec::new();
        if !self.jobs.is_empty() {
            running.push(Running::Job);
        }
        if self.setup.busy() {
            running.push(Running::Setup);
        }
        if self.phone.busy(ctx, self.snap.as_deref()) {
            running.push(Running::Download);
        }
        running
    }

    /// Hold a close back while work runs, and ask whether to close anyway.
    pub(super) fn guard_close(&mut self, ctx: &egui::Context) {
        let requested = ctx.input(|i| i.viewport().close_requested());
        if requested && self.closing != Closing::Anyway {
            let running = self.running(ctx);
            if !running.is_empty() {
                tracing::info!(?running, "close held back while work runs");
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.closing = Closing::Asking;
            }
        }
        if self.closing != Closing::Asking {
            return;
        }
        let running = self.running(ctx);
        if running.is_empty() {
            // It finished while the question was up: stay open, so its
            // outcome shows. The person can close again.
            tracing::info!("work finished while asking to close; staying open");
            self.closing = Closing::No;
            return;
        }
        let text = running
            .iter()
            .map(|r| r.words())
            .collect::<Vec<_>>()
            .join(" ");
        match crate::dialogs::confirm(
            ctx,
            "close-while-busy",
            "Close QuitLock now?",
            &text,
            "Close anyway",
        ) {
            Some(true) => {
                tracing::info!(?running, "closing anyway");
                self.closing = Closing::Anyway;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Some(false) => self.closing = Closing::No,
            None => {}
        }
    }
}
