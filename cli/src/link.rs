//! Reaching the app: open a session over the USB accessory (Linux) or adb,
//! and read the hello. Waiting is reported through a callback, so both the
//! plain commands and the dashboard can show it their own way.

use std::fmt;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::adb::{Adb, DeviceState};
#[cfg(target_os = "linux")]
use crate::aoa;
use crate::session::{self, Session};

pub const RELEASE_SOCKET: &str = "dev.t342.quitlock.session";
pub const DEV_SOCKET: &str = "dev.t342.quitlock.dev.session";

/// How long between attempts when nothing else paces the wait.
const POLL: Duration = Duration::from_millis(700);
/// How long one attempt may wait on the USB accessory for the phone's answer.
#[cfg(target_os = "linux")]
const USB_BUDGET: Duration = Duration::from_millis(500);

/// Which way to reach the phone (`--transport`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum Transport {
    /// The USB accessory where it works (Linux), and adb as well.
    #[default]
    Auto,
    /// Only the USB accessory: no adb needed, and adb stays off on an armed phone. Linux only.
    Usb,
    /// Only adb. On an armed phone, tap Connect with USB debugging.
    Adb,
}

impl Transport {
    fn usb(self) -> bool {
        cfg!(target_os = "linux") && self != Transport::Adb
    }

    fn adb(self) -> bool {
        self != Transport::Usb
    }
}

/// Where to find the phone: the transport, and the adb program if one is used.
#[derive(Debug, Clone, Default)]
pub struct Reach {
    pub adb: Option<PathBuf>,
    pub transport: Transport,
    /// The command can write its bundle to a file instead (`--to-file`), so
    /// a failed connection may suggest that.
    pub file_fallback: bool,
}

/// What the user has to do while the CLI waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waiting {
    /// The phone shows the "Allow USB debugging?" prompt.
    Authorise,
    /// No session is open on the phone. `usb`: the USB accessory is on offer,
    /// so the plain Connect to PC is enough even when armed.
    Connect { usb: bool },
    /// The phone is in accessory mode; no session has taken it yet.
    ConnectUsb,
    /// This user may not open the phone's USB device.
    UsbAccess { vendor: u16 },
}

impl Waiting {
    /// One line or a few, for the terminal.
    pub fn instruction(self) -> String {
        match self {
            Waiting::Authorise => "The phone is asking whether to allow USB debugging from this computer. Accept the prompt and tick \"Always allow from this computer\".".into(),
            Waiting::Connect { usb: true } => "On the phone, open QuitLock and tap Connect to PC. Waiting...".into(),
            Waiting::Connect { usb: false } => "On the phone, open QuitLock and tap Connect to PC (on an armed phone, Connect with USB debugging). Waiting...".into(),
            Waiting::ConnectUsb => "On the phone, open QuitLock and tap Connect to PC. The first time, Android asks which app to open for the QuitLock CLI: choose QuitLock and Always. Waiting...".into(),
            Waiting::UsbAccess { vendor } => {
                let rules = udev_rules(&[vendor]);
                format!(
                    "This computer does not let you use the phone over USB. Allow it with a udev rule, then plug the phone in again:\n\n    sudo tee /etc/udev/rules.d/70-quitlock.rules <<'EOF'\n{rules}EOF\n    sudo udevadm control --reload-rules\n\n(`quitlock setup --udev` can do this for you.) Or use adb instead: --transport adb, and on an armed phone tap Connect with USB debugging. Waiting..."
                )
            }
        }
    }

    /// A few words, for the dashboard's status line.
    pub fn short(self) -> &'static str {
        match self {
            Waiting::Authorise => "accept the USB debugging prompt on the phone",
            Waiting::Connect { usb: true } | Waiting::ConnectUsb => {
                "on the phone, open QuitLock and tap Connect to PC"
            }
            Waiting::Connect { usb: false } => {
                "on the phone, tap Connect to PC (armed: Connect with USB debugging)"
            }
            Waiting::UsbAccess { .. } => {
                "this computer may not open the phone over USB; quit and run `quitlock setup --udev`"
            }
        }
    }
}

/// Where the udev rule goes.
pub const UDEV_RULES_PATH: &str = "/etc/udev/rules.d/70-quitlock.rules";

/// udev rules that let the logged-in user open the phone over USB: the
/// accessory itself, plus each phone maker's vendor ID in `vendors`, which
/// the CLI needs to switch the phone into accessory mode.
pub fn udev_rules(vendors: &[u16]) -> String {
    let mut rules = String::new();
    for vendor in vendors {
        if *vendor != 0x18d1 {
            rules.push_str(&format!(
                "SUBSYSTEM==\"usb\", ATTR{{idVendor}}==\"{vendor:04x}\", TAG+=\"uaccess\"\n"
            ));
        }
    }
    rules.push_str("SUBSYSTEM==\"usb\", ATTR{idVendor}==\"18d1\", TAG+=\"uaccess\"\n");
    rules
}

/// A session's byte stream, whichever way it goes.
pub enum Stream {
    Tcp(TcpStream),
    #[cfg(target_os = "linux")]
    Usb(Box<aoa::UsbStream>),
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Stream::Tcp(s) => s.read(buf),
            #[cfg(target_os = "linux")]
            Stream::Usb(s) => s.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Stream::Tcp(s) => s.write(buf),
            #[cfg(target_os = "linux")]
            Stream::Usb(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Stream::Tcp(s) => s.flush(),
            #[cfg(target_os = "linux")]
            Stream::Usb(s) => s.flush(),
        }
    }
}

/// How a link reached the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Usb,
    Adb,
}

impl fmt::Display for Via {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Via::Usb => "USB",
            Via::Adb => "adb",
        })
    }
}

/// An open session, and the adb port forward that carries it, if any.
pub struct Link {
    pub session: Session<Stream>,
    pub via: Via,
    forward: Option<(Adb, u16)>,
}

impl Link {
    /// End the session (an adb session turns adb off again on an armed phone) and remove any forward.
    pub fn finish(self) {
        self.session.finish();
        if let Some((adb, port)) = self.forward {
            adb.remove_forward(port);
        }
    }
}

/// Reach the app, waiting up to `wait` for the user. Each kind of waiting is
/// reported once through `told`. `stop` is checked between attempts; when it
/// returns true the wait ends with an error.
pub fn connect(
    reach: &Reach,
    wait: Duration,
    told: &mut dyn FnMut(Waiting),
    stop: &dyn Fn() -> bool,
) -> Result<Link, String> {
    if reach.transport == Transport::Usb && !reach.transport.usb() {
        return Err("the USB accessory transport works on Linux only; use --transport adb".into());
    }
    let mut adb = Adb::new(reach.adb.as_deref());
    // With the USB accessory on offer, a missing adb is fine.
    let mut adb_problem: Option<String> = None;
    #[cfg(target_os = "linux")]
    let mut usb = aoa::Usb::new();
    let started = Instant::now();
    let mut said: Vec<Waiting> = Vec::new();
    let mut tell = |w: Waiting| {
        if !said.contains(&w) {
            said.push(w);
            told(w);
        }
    };

    loop {
        // Whether this round already spent its time waiting on USB.
        #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
        let mut paced = false;
        #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
        let mut waiting = Waiting::Connect {
            usb: reach.transport.usb(),
        };

        #[cfg(target_os = "linux")]
        if reach.transport.usb() {
            // With adb on offer too, a USB problem is reported only if nothing works.
            let only_usb = reach.transport == Transport::Usb;
            let step = match usb.step(USB_BUDGET) {
                Ok(step) => step,
                Err(e) if only_usb => return Err(e),
                Err(e) => {
                    usb.last_problem = Some(e);
                    aoa::Step::Idle(aoa::State::Nothing)
                }
            };
            match step {
                aoa::Step::Ready(stream) => match Session::start(Stream::Usb(stream)) {
                    Ok(session) => {
                        return Ok(Link {
                            session,
                            via: Via::Usb,
                            forward: None,
                        })
                    }
                    Err(e) if only_usb => return Err(e.to_string()),
                    Err(e) => usb.last_problem = Some(e.to_string()),
                },
                aoa::Step::Idle(aoa::State::Waiting) => {
                    paced = true;
                    waiting = Waiting::ConnectUsb;
                }
                aoa::Step::Idle(aoa::State::Switching) => waiting = Waiting::ConnectUsb,
                aoa::Step::Idle(aoa::State::NoAccess { vendor }) => {
                    waiting = Waiting::UsbAccess { vendor }
                }
                aoa::Step::Idle(aoa::State::Nothing) => {}
            }
        }

        if reach.transport.adb() && adb_problem.is_none() {
            match adb.devices() {
                Err(e) if reach.transport.usb() => adb_problem = Some(e.to_string()),
                Err(e) => return Err(e.to_string()),
                Ok(devices) => {
                    let ready: Vec<_> = devices
                        .iter()
                        .filter(|d| d.state == DeviceState::Device)
                        .collect();
                    if ready.len() > 1 {
                        return Err(
                            "more than one phone or emulator is connected; leave only one plugged in"
                                .into(),
                        );
                    }
                    if let Some(device) = ready.first() {
                        adb.select(&device.serial);
                        if let Some((session, port)) = try_adb(&adb)? {
                            return Ok(Link {
                                session,
                                via: Via::Adb,
                                forward: Some((adb, port)),
                            });
                        }
                    } else if devices.iter().any(|d| d.state == DeviceState::Unauthorized) {
                        tell(Waiting::Authorise);
                    }
                }
            }
        }

        tell(waiting);
        if started.elapsed() > wait {
            #[cfg(target_os = "linux")]
            let usb_problem = usb.last_problem.take();
            #[cfg(not(target_os = "linux"))]
            let usb_problem: Option<String> = None;
            return Err(gave_up(
                reach,
                adb_problem.as_deref(),
                usb_problem.as_deref(),
            ));
        }
        if stop() {
            return Err("stopped".into());
        }
        if !paced {
            std::thread::sleep(POLL);
        }
    }
}

/// One attempt over adb: forward to the app's socket and read the hello.
/// None while no session is open on the phone.
fn try_adb(adb: &Adb) -> Result<Option<(Session<Stream>, u16)>, String> {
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
            .and_then(|stream| Session::start(Stream::Tcp(stream)))
        {
            Ok(session) => return Ok(Some((session, port))),
            // Nothing listening yet, or the session went over USB instead.
            Err(session::Error::Closed | session::Error::Io(_)) => adb.remove_forward(port),
            Err(e) => {
                adb.remove_forward(port);
                return Err(e.to_string());
            }
        }
    }
    Ok(None)
}

fn gave_up(reach: &Reach, adb_problem: Option<&str>, usb_problem: Option<&str>) -> String {
    let mut message = String::from("gave up waiting for a session.");
    if let Some(problem) = usb_problem {
        message.push_str(&format!(" Last USB problem: {problem}."));
    }
    if reach.transport.adb() {
        if let Some(problem) = adb_problem {
            message.push_str(&format!(" adb was not used: {problem}"));
        }
    }
    if reach.file_fallback {
        message.push_str(
            " If no connection works on this computer, use --to-file and import the file on the phone.",
        );
    }
    message
}
