//! Reaching the app: find the phone over adb, forward the session socket,
//! read the hello. Waiting is reported through a callback, so both the plain
//! commands and the dashboard can show it their own way.

use std::net::TcpStream;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::adb::{Adb, DeviceState};
use crate::session::{self, Session};

pub const RELEASE_SOCKET: &str = "org.quitlock.app.session";
pub const DEV_SOCKET: &str = "org.quitlock.app.dev.session";

/// What the user has to do while the CLI waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waiting {
    /// The phone shows the "Allow USB debugging?" prompt.
    Authorise,
    /// No session is open on the phone.
    Connect,
}

impl Waiting {
    pub fn instruction(self) -> &'static str {
        match self {
            Waiting::Authorise => "The phone is asking whether to allow USB debugging from this computer. Accept the prompt and tick \"Always allow from this computer\".",
            Waiting::Connect => "On the phone, open QuitLock and tap Connect to PC. Waiting...",
        }
    }
}

/// An open session, with the adb port forward that carries it.
pub struct Link {
    pub session: Session<TcpStream>,
    adb: Adb,
    port: u16,
}

impl Link {
    /// End the session (the phone turns adb off again) and remove the forward.
    pub fn finish(self) {
        self.session.finish();
        self.adb.remove_forward(self.port);
    }
}

/// Reach the app over adb, waiting up to `wait` for the user. Each kind of
/// waiting is reported once through `told`. `stop` is checked between
/// attempts; when it returns true the wait ends with an error.
pub fn connect(
    adb_path: Option<&Path>,
    wait: Duration,
    told: &mut dyn FnMut(Waiting),
    stop: &dyn Fn() -> bool,
) -> Result<Link, String> {
    let mut adb = Adb::new(adb_path);
    let started = Instant::now();
    let mut told_connect = false;
    let mut told_authorise = false;
    loop {
        let devices = adb.devices().map_err(|e| e.to_string())?;
        let ready: Vec<_> = devices
            .iter()
            .filter(|d| d.state == DeviceState::Device)
            .collect();
        if ready.len() > 1 {
            return Err(
                "more than one phone or emulator is connected; leave only one plugged in".into(),
            );
        }
        if let Some(device) = ready.first() {
            adb.select(&device.serial);
            for name in [RELEASE_SOCKET, DEV_SOCKET] {
                let Ok(port) = adb.forward_abstract(name) else {
                    continue;
                };
                let attempt = TcpStream::connect(("127.0.0.1", port)).and_then(|stream| {
                    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
                    stream.set_nodelay(true)?;
                    Ok(stream)
                });
                match attempt
                    .map_err(session::Error::from)
                    .and_then(Session::start)
                {
                    Ok(session) => return Ok(Link { session, adb, port }),
                    // Nothing listening yet: no session is open on the phone.
                    Err(session::Error::Closed | session::Error::Io(_)) => adb.remove_forward(port),
                    Err(e) => {
                        adb.remove_forward(port);
                        return Err(e.to_string());
                    }
                }
            }
        } else if devices.iter().any(|d| d.state == DeviceState::Unauthorized) && !told_authorise {
            told(Waiting::Authorise);
            told_authorise = true;
        }
        if !told_connect {
            told(Waiting::Connect);
            told_connect = true;
        }
        if started.elapsed() > wait {
            return Err("gave up waiting for a session. If adb will not work on this computer, use --to-file and import the file on the phone.".into());
        }
        if stop() {
            return Err("stopped".into());
        }
        std::thread::sleep(Duration::from_millis(700));
    }
}
