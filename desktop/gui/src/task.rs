//! Work that takes a while and needs no connection (unlocking a key, a
//! download, setting a phone up over adb) runs on its own thread, so the
//! window keeps drawing.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui;

/// What a task's thread stopping on a bug becomes: an answer like any
/// failure, so the window never waits for it for ever.
pub const CRASHED: &str =
    "it stopped on an internal error in this program. Nothing more is known of what it did";

/// A result that can say the work stopped on a bug.
pub trait Fallible {
    fn crashed() -> Self;
}

impl<U> Fallible for Result<U, String> {
    fn crashed() -> Self {
        Err(CRASHED.into())
    }
}

/// A key's unlocking: (only the PIN or password was wrong, why).
impl<U> Fallible for Result<U, (bool, String)> {
    fn crashed() -> Self {
        Err((false, CRASHED.into()))
    }
}

/// A result on its way from another thread.
pub struct Task<T> {
    rx: Receiver<T>,
}

impl<T: Fallible + Send + 'static> Task<T> {
    /// Run `work` on a new thread; the window is woken when it is done.
    pub fn spawn(ctx: &egui::Context, work: impl FnOnce() -> T + Send + 'static) -> Task<T> {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let answer = catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| T::crashed());
            let _ = tx.send(answer);
            ctx.request_repaint();
        });
        Task { rx }
    }

    /// The result, once there is one.
    pub fn poll(&self) -> Option<T> {
        match self.rx.try_recv() {
            Ok(value) => Some(value),
            Err(TryRecvError::Empty) => None,
            // Cannot happen: the thread always answers, even on a bug.
            Err(TryRecvError::Disconnected) => Some(T::crashed()),
        }
    }
}

/// Messages a long task sends while it runs.
pub struct Progress<M> {
    rx: Receiver<M>,
}

impl<M: Send + 'static> Progress<M> {
    /// A channel for progress messages; the sender wakes the window.
    pub fn channel(ctx: &egui::Context) -> (Reporter<M>, Progress<M>) {
        let (tx, rx) = mpsc::channel();
        (
            Reporter {
                tx,
                ctx: ctx.clone(),
            },
            Progress { rx },
        )
    }

    pub fn drain(&self) -> Vec<M> {
        self.rx.try_iter().collect()
    }
}

/// The sending end of [`Progress`].
pub struct Reporter<M> {
    tx: mpsc::Sender<M>,
    ctx: egui::Context,
}

impl<M> Reporter<M> {
    pub fn send(&self, message: M) {
        let _ = self.tx.send(message);
        self.ctx.request_repaint();
    }
}
