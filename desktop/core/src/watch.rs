//! Keeping a connection to the phone in a background thread: connect, read
//! its status, settings and log every few seconds, connect again when the
//! connection ends, and run work on it (sending a change, approving one).
//! `quitlock dash` and the desktop app both use it; the thread that draws
//! only reads [`Update`]s.

use std::net::SocketAddrV4;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::cjson::Value;
use crate::config::Config;
use crate::eventlog::{self, Chain, Described};
use crate::link::{self, Link, Reach, Via, Waiting};
use crate::session::Hello;
use crate::status::PhoneStatus;

/// Everything read from the phone in one go.
pub struct Snapshot {
    pub hello: Hello,
    pub status: PhoneStatus,
    /// The status answer as sent.
    pub raw_status: Value,
    pub config: Option<Config>,
    /// The log so far, oldest first, as sent.
    pub lines: Vec<String>,
    pub history: Vec<Described>,
    pub chain: Chain,
    /// When it was read: countdowns go on between refreshes from here.
    pub at: Instant,
}

impl Snapshot {
    /// Whether the phone is waiting for a partner key, as last read.
    pub fn partner_ready(&self) -> bool {
        self.status.partner_ready_or(self.hello.partner_ready)
    }

    /// Time left on the countdown now, counting from when it was read.
    pub fn remaining_ms(&self) -> Option<u64> {
        let left = self.status.pending.as_ref()?.remaining_ms?;
        Some(left.saturating_sub(self.at.elapsed().as_millis() as u64))
    }
}

/// Work to run on the open connection; its answer comes back as [`Update::Done`].
pub type Job<T> = Box<dyn FnOnce(&mut Link) -> T + Send>;

/// What the background thread reports.
pub enum Update<T> {
    /// Connecting waits for the person to do something on the phone.
    Waiting(Waiting),
    Connected(Via),
    Data(Box<Snapshot>),
    /// The connection ended or failed; the text says why. With `retrying`,
    /// another try follows by itself.
    Lost {
        why: String,
        retrying: bool,
    },
    /// Disconnected on request; nothing happens until [`Watch::connect`].
    Idle,
    /// A job finished, with its answer (`id` as given to [`Watch::run`]).
    Done {
        id: u64,
        answer: T,
    },
    /// A job could not run: there was no connection.
    NotRun {
        id: u64,
        why: String,
    },
    /// A job stopped on an internal error (a bug): nothing more is known of
    /// what it did. The connection is made again.
    Failed {
        id: u64,
    },
}

enum Ask<T> {
    Connect,
    Refresh,
    Disconnect,
    Run { id: u64, job: Job<T> },
}

/// Why, when the connection's own code failed (a bug, not the phone).
const INTERNAL: &str = "an internal error in this program stopped the connection";

/// How often the phone is read while connected.
pub const REFRESH: Duration = Duration::from_secs(5);
/// After a failed connection, how long before trying again.
pub const RETRY: Duration = Duration::from_secs(3);
/// While no phone is there, how often to search the local network for one
/// set up for Wi-Fi. Between searches only its last address is tried.
const SEARCH_EVERY: Duration = Duration::from_secs(10);

/// The log as read so far on this connection: entries are numbered and only
/// ever added, so each refresh asks only for those after the last one.
#[derive(Default)]
struct LogCache {
    lines: Vec<String>,
    next: u64,
}

fn fetch(link: &mut Link, log: &mut LogCache) -> Result<Snapshot, String> {
    let status = link.session.request("status").map_err(|e| e.to_string())?;
    let config = link.session.request("config").map_err(|e| e.to_string())?;
    let new = link
        .session
        .fetch_log_from(log.next)
        .map_err(|e| e.to_string())?;
    if let Some(last) = new.iter().rev().find_map(|l| eventlog::parse(l).ok()) {
        log.next = last.index + 1;
    }
    log.lines.extend(new);
    let lines = log.lines.clone();
    let entries: Vec<_> = lines
        .iter()
        .filter_map(|l| eventlog::parse(l).ok())
        .collect();
    Ok(Snapshot {
        hello: link.session.hello.clone(),
        status: PhoneStatus::parse(&status),
        raw_status: status,
        config: config
            .get("config")
            .and_then(|c| Config::from_value(c).ok()),
        chain: eventlog::verify(&lines),
        history: eventlog::describe_all(&entries),
        lines,
        at: Instant::now(),
    })
}

/// A connection kept in a background thread. Dropping it disconnects.
pub struct Watch<T: Send + 'static> {
    updates: Receiver<Update<T>>,
    asks: Sender<Ask<T>>,
    quit: Arc<AtomicBool>,
    /// Stops a connection attempt under way.
    cancel: Arc<AtomicBool>,
    address: Arc<Mutex<Option<SocketAddrV4>>>,
    handle: Option<JoinHandle<()>>,
    next_id: u64,
}

impl<T: Send + 'static> Watch<T> {
    /// Start the thread. With `connect_now` it connects at once; otherwise
    /// it waits for [`Watch::connect`]. `wake` is called after every
    /// update, so a window can redraw.
    pub fn start(reach: Reach, connect_now: bool, wake: impl Fn() + Send + 'static) -> Watch<T> {
        let (updates_tx, updates) = mpsc::channel();
        let (asks, asks_rx) = mpsc::channel();
        let quit = Arc::new(AtomicBool::new(false));
        let cancel = Arc::new(AtomicBool::new(false));
        let address = Arc::new(Mutex::new(reach.address));
        let worker = Worker {
            reach,
            updates: updates_tx,
            asks: asks_rx,
            quit: quit.clone(),
            cancel: cancel.clone(),
            address: address.clone(),
            wake: Box::new(wake),
        };
        let handle = std::thread::spawn(move || worker.run(connect_now));
        Watch {
            updates,
            asks,
            quit,
            cancel,
            address,
            handle: Some(handle),
            next_id: 0,
        }
    }

    /// The updates since the last call.
    pub fn updates(&self) -> Vec<Update<T>> {
        self.updates.try_iter().collect()
    }

    pub fn connect(&self) {
        self.connect_at(None);
    }

    /// Connect, looking on Wi-Fi only at `address`, if one is given.
    pub fn connect_at(&self, address: Option<SocketAddrV4>) {
        *self.address.lock().unwrap_or_else(|e| e.into_inner()) = address;
        self.cancel.store(false, Ordering::Relaxed);
        let _ = self.asks.send(Ask::Connect);
    }

    /// Read the phone again now.
    pub fn refresh(&self) {
        let _ = self.asks.send(Ask::Refresh);
    }

    /// End the connection, or stop trying to make one.
    pub fn disconnect(&self) {
        self.cancel.store(true, Ordering::Relaxed);
        let _ = self.asks.send(Ask::Disconnect);
    }

    /// Run `job` on the connection; returns the id its [`Update::Done`] carries.
    pub fn run(&mut self, job: impl FnOnce(&mut Link) -> T + Send + 'static) -> u64 {
        self.next_id += 1;
        let _ = self.asks.send(Ask::Run {
            id: self.next_id,
            job: Box::new(job),
        });
        self.next_id
    }
}

impl<T: Send + 'static> Drop for Watch<T> {
    fn drop(&mut self) {
        self.quit.store(true, Ordering::Relaxed);
        self.cancel.store(true, Ordering::Relaxed);
        let _ = self.asks.send(Ask::Disconnect);
        // Wait a moment for the connection to close properly, but not for
        // an adb call or a read that may take many seconds: this runs on
        // the window's thread as it closes. A thread still busy after that
        // is left to end with the program.
        if let Some(handle) = self.handle.take() {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while !handle.is_finished() && std::time::Instant::now() < until {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            if handle.is_finished() {
                let _ = handle.join();
            }
        }
    }
}

struct Worker<T> {
    reach: Reach,
    updates: Sender<Update<T>>,
    asks: Receiver<Ask<T>>,
    quit: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
    /// Where a person said the phone is on Wi-Fi ([`Watch::connect_at`]).
    address: Arc<Mutex<Option<SocketAddrV4>>>,
    wake: Box<dyn Fn() + Send>,
}

/// What the person asked for while the thread was waiting.
enum Next {
    Go,
    Stop,
    Quit,
}

impl<T: Send + 'static> Worker<T> {
    fn send(&self, update: Update<T>) {
        let _ = self.updates.send(update);
        (self.wake)();
    }

    fn quitting(&self) -> bool {
        self.quit.load(Ordering::Relaxed)
    }

    /// A job asked for while there is no connection: say so at once.
    fn not_run(&self, id: u64) {
        self.send(Update::NotRun {
            id,
            why: "not connected to the phone".into(),
        });
    }

    /// Wait until asked to connect.
    fn idle(&self) -> Next {
        loop {
            if self.quitting() {
                return Next::Quit;
            }
            match self.asks.recv_timeout(Duration::from_millis(300)) {
                Ok(Ask::Connect | Ask::Refresh) => {
                    // Asked for now, so an earlier Disconnect no longer holds.
                    self.cancel.store(false, Ordering::Relaxed);
                    return Next::Go;
                }
                Ok(Ask::Run { id, .. }) => self.not_run(id),
                Ok(Ask::Disconnect) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Next::Quit,
            }
        }
    }

    /// Wait `how_long` before trying again, or less if asked to.
    fn pause(&self, how_long: Duration) -> Next {
        let until = Instant::now() + how_long;
        while Instant::now() < until {
            if self.quitting() {
                return Next::Quit;
            }
            match self.asks.recv_timeout(Duration::from_millis(200)) {
                Ok(Ask::Connect | Ask::Refresh) => return Next::Go,
                Ok(Ask::Disconnect) => return Next::Stop,
                Ok(Ask::Run { id, .. }) => self.not_run(id),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Next::Quit,
            }
        }
        Next::Go
    }

    fn run(self, connect_now: bool) {
        let mut connecting = connect_now;
        // The last reason a connection failed, logged only when it changes:
        // retries come every few seconds.
        let mut last_why: Option<String> = None;
        let mut reach = self.reach.clone();
        let mut searched: Option<Instant> = None;
        loop {
            if !connecting {
                self.send(Update::Idle);
                match self.idle() {
                    Next::Quit => return,
                    _ => connecting = true,
                }
            }
            // Not reset here (idle and Watch::connect do): a retry after a
            // pause would otherwise lose a Disconnect pressed just before.
            reach.address = *self.address.lock().unwrap_or_else(|e| e.into_inner());
            reach.no_search = searched.is_some_and(|at| at.elapsed() < SEARCH_EVERY);
            if !reach.no_search {
                searched = Some(Instant::now());
            }
            let link = {
                let mut told = |w: Waiting| self.send(Update::Waiting(w));
                let stop = || self.quitting() || self.cancel.load(Ordering::Relaxed);
                // A bug while connecting must not end this thread: the
                // window would wait for it for ever.
                catch_unwind(AssertUnwindSafe(|| link::connect(&reach, &mut told, &stop)))
                    .unwrap_or_else(|_| {
                        tracing::error!("a bug stopped a connection attempt");
                        Err(INTERNAL.into())
                    })
            };
            let mut link = match link {
                Ok(link) => link,
                Err(why) => {
                    if self.quitting() {
                        return;
                    }
                    if self.cancel.load(Ordering::Relaxed) {
                        connecting = false;
                        continue;
                    }
                    if last_why.as_deref() != Some(why.as_str()) {
                        tracing::info!(%why, "cannot reach the phone; trying again");
                        last_why = Some(why.clone());
                    }
                    self.send(Update::Lost {
                        why,
                        retrying: true,
                    });
                    match self.pause(RETRY) {
                        Next::Quit => return,
                        Next::Stop => connecting = false,
                        Next::Go => {}
                    }
                    continue;
                }
            };
            last_why = None;
            self.send(Update::Connected(link.via));
            match self.serve(&mut link) {
                Next::Quit => {
                    link.finish();
                    return;
                }
                Next::Stop => {
                    link.finish();
                    connecting = false;
                }
                Next::Go => {
                    // The connection failed; it is gone. Try again shortly.
                    drop(link);
                    match self.pause(RETRY) {
                        Next::Quit => return,
                        Next::Stop => connecting = false,
                        Next::Go => {}
                    }
                }
            }
        }
    }

    /// Read the phone every few seconds and run jobs, until the connection
    /// fails (Go: try again) or the person disconnects (Stop) or quits.
    fn serve(&self, link: &mut Link) -> Next {
        let mut log = LogCache::default();
        loop {
            let read =
                catch_unwind(AssertUnwindSafe(|| fetch(link, &mut log))).unwrap_or_else(|_| {
                    tracing::error!("a bug stopped reading the phone");
                    Err(INTERNAL.into())
                });
            match read {
                Ok(snapshot) => self.send(Update::Data(Box::new(snapshot))),
                Err(why) => {
                    tracing::info!(%why, "connection lost");
                    self.send(Update::Lost {
                        why,
                        retrying: true,
                    });
                    return Next::Go;
                }
            }
            match self.asks.recv_timeout(REFRESH) {
                Ok(Ask::Refresh | Ask::Connect) | Err(RecvTimeoutError::Timeout) => {}
                Ok(Ask::Run { id, job }) => match catch_unwind(AssertUnwindSafe(|| job(link))) {
                    Ok(answer) => self.send(Update::Done { id, answer }),
                    Err(_) => {
                        // The session is in an unknown state: start again.
                        tracing::error!(job = id, "a bug stopped a job on the phone");
                        self.send(Update::Failed { id });
                        self.send(Update::Lost {
                            why: INTERNAL.into(),
                            retrying: true,
                        });
                        return Next::Go;
                    }
                },
                Ok(Ask::Disconnect) | Err(RecvTimeoutError::Disconnected) => {
                    if !self.quitting() {
                        self.send(Update::Lost {
                            why: "disconnected".into(),
                            retrying: false,
                        });
                    }
                    return Next::Stop;
                }
            }
            if self.quitting() {
                return Next::Quit;
            }
        }
    }
}
