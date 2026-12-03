//! Work that takes a while and needs no connection (unlocking a key, a
//! download, setting a phone up over adb) runs on its own thread, so the
//! window keeps drawing.

use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui;

/// A result on its way from another thread.
pub struct Task<T> {
    rx: Receiver<T>,
}

impl<T: Send + 'static> Task<T> {
    /// Run `work` on a new thread; the window is woken when it is done.
    pub fn spawn(ctx: &egui::Context, work: impl FnOnce() -> T + Send + 'static) -> Task<T> {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
        Task { rx }
    }

    /// The result, once there is one.
    pub fn poll(&self) -> Option<T> {
        match self.rx.try_recv() {
            Ok(value) => Some(value),
            Err(TryRecvError::Empty) => None,
            // The thread ended without an answer: it panicked.
            Err(TryRecvError::Disconnected) => None,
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
