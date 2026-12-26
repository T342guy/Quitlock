//! Reaching the app over adb, the USB accessory (Linux) or Wi-Fi
//! ([`crate::wifi`]), and reading the hello. The few bounded waits are reported through a callback, so both the
//! plain commands and the dashboard can show them their own way.

use std::fmt;
use std::io::{Read, Write};
use std::net::{SocketAddrV4, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::adb::{Adb, PhoneProblem};
#[cfg(target_os = "linux")]
use crate::aoa;
use crate::session::{self, Session};
#[cfg(target_os = "linux")]
use crate::udev;
use crate::wifi::dial::{self, Failed};
use crate::wifi::links::Links;
use crate::wifi::noise::NoiseStream;

pub const RELEASE_SOCKET: &str = "org.quitlock.session";
pub const DEV_SOCKET: &str = "org.quitlock.dev.session";
const RELEASE_PACKAGE: &str = "org.quitlock";
const DEV_PACKAGE: &str = "org.quitlock.dev";
/// The broadcast that asks the app to listen for adb (android/app LinkReceiver).
const WAKE_ACTION: &str = "org.quitlock.LISTEN";

/// How long between attempts when nothing else paces the wait.
pub(crate) const POLL: Duration = Duration::from_millis(700);
/// How long one attempt may wait on the USB accessory for the phone's answer.
#[cfg(target_os = "linux")]
const USB_BUDGET: Duration = Duration::from_millis(500);

/// Which way to reach the phone (`--transport`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Transport {
    /// adb when the phone has it on; otherwise the USB accessory (Linux);
    /// otherwise Wi-Fi, when this computer is set up for it with a phone.
    #[default]
    Auto,
    /// Only the USB accessory: no adb needed, and adb stays off on an armed phone. Linux only.
    Usb,
    /// Only adb. On an armed phone, tap Allow USB debugging on it first.
    Adb,
    /// Only Wi-Fi, to a phone this computer was set up for with a cable.
    Wifi,
}

impl Transport {
    fn usb(self) -> bool {
        cfg!(target_os = "linux") && matches!(self, Transport::Auto | Transport::Usb)
    }

    fn adb(self) -> bool {
        matches!(self, Transport::Auto | Transport::Adb)
    }
}

/// Where to find the phone: the transport, and what each needs.
#[derive(Debug, Clone, Default)]
pub struct Reach {
    pub adb: Option<PathBuf>,
    pub transport: Transport,
    /// The phones this computer may reach over Wi-Fi; without it, none.
    pub links: Option<Links>,
    /// Where the phone is on Wi-Fi, when a person typed its address.
    pub address: Option<SocketAddrV4>,
    /// Do not search the network this time; only try where a phone was last.
    pub no_search: bool,
    /// The command can write its bundle to a file instead (`--to-file`), so
    /// a failed connection may suggest that.
    pub file_fallback: bool,
}

/// What the user has to do while the CLI waits. Each wait is bounded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waiting {
    /// The phone refused because it is locked.
    Unlock,
    /// The phone was switched to the USB accessory and has not answered:
    /// the first time, Android asks which app should open it.
    ChooseApp,
    /// The phone was just plugged in and the adb server has not taken it up yet.
    Adb,
}

impl Waiting {
    /// One line or a few, for the terminal.
    pub fn instruction(self) -> String {
        match self {
            Waiting::Unlock => "The phone is locked. Unlock it to go on. Waiting...".into(),
            Waiting::ChooseApp => "Connecting over USB. If the phone asks which app to open for the QuitLock CLI, choose QuitLock and Always. Waiting...".into(),
            Waiting::Adb => "Waiting for adb to see the phone...".into(),
        }
    }

    /// A few words, for the dashboard's status line.
    pub fn short(self) -> &'static str {
        match self {
            Waiting::Unlock => "unlock the phone",
            Waiting::ChooseApp => "if the phone asks which app to open, choose QuitLock and Always",
            Waiting::Adb => "waiting for adb to see the phone",
        }
    }
}

/// A connection's byte stream, whichever way it goes.
pub enum Stream {
    Tcp(TcpStream),
    #[cfg(target_os = "linux")]
    Usb(Box<aoa::UsbStream>),
    Wifi(Box<NoiseStream<TcpStream>>),
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Stream::Tcp(s) => s.read(buf),
            #[cfg(target_os = "linux")]
            Stream::Usb(s) => s.read(buf),
            Stream::Wifi(s) => s.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Stream::Tcp(s) => s.write(buf),
            #[cfg(target_os = "linux")]
            Stream::Usb(s) => s.write(buf),
            Stream::Wifi(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Stream::Tcp(s) => s.flush(),
            #[cfg(target_os = "linux")]
            Stream::Usb(s) => s.flush(),
            Stream::Wifi(s) => s.flush(),
        }
    }
}

/// How a link reached the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Usb,
    Adb,
    Wifi,
}

impl fmt::Display for Via {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Via::Usb => "USB",
            Via::Adb => "adb",
            Via::Wifi => "Wi-Fi",
        })
    }
}

/// An open connection, and the adb port forward that carries it, if any.
pub struct Link {
    pub session: Session<Stream>,
    pub via: Via,
    forward: Option<(Adb, u16)>,
}

impl Link {
    /// A link over `stream`, already connected: for [`crate::fake_phone`].
    #[cfg(test)]
    pub(crate) fn over_tcp(stream: TcpStream) -> Result<Link, session::Error> {
        Ok(Link {
            session: Session::start(Stream::Tcp(stream))?,
            via: Via::Adb,
            forward: None,
        })
    }

    /// Say goodbye to the phone and remove any forward.
    pub fn finish(self) {
        tracing::debug!(via = %self.via, "closing the connection");
        self.session.finish();
        if let Some((adb, port)) = self.forward {
            adb.remove_forward(port);
        }
    }
}

/// How long a locked phone has to be unlocked.
pub(crate) const UNLOCK_WAIT: Duration = Duration::from_secs(60);
/// After the wake-up, how long the app has to start listening.
const WAKE_WAIT: Duration = Duration::from_secs(6);
/// How long the phone has to answer over the USB accessory, the app chooser included.
#[cfg(target_os = "linux")]
const USB_WAIT: Duration = Duration::from_secs(60);
/// How long the adb server has to take up a phone just plugged in, or one it
/// reports offline for a moment.
const ADB_SETTLE: Duration = Duration::from_secs(10);
/// Per read once connected. Applying a config can take a few seconds (DNS).
pub const IO_TIMEOUT: Duration = Duration::from_secs(30);

/// Reach the app (docs/src/design/connecting.md). Over adb when the phone has
/// it on; otherwise, on Linux, over the USB accessory; otherwise over Wi-Fi,
/// if this computer is set up for it. Nothing on the phone needs a tap: with
/// a cable the app serves any computer while the phone is unlocked, and over
/// Wi-Fi one set up for it, while QuitLock is open.
/// Fails at once with what to do, except for two bounded waits, each reported
/// once through `told`: for the phone to be unlocked, and for Android's
/// accessory app chooser. `stop` is checked while waiting.
pub fn connect(
    reach: &Reach,
    told: &mut dyn FnMut(Waiting),
    stop: &dyn Fn() -> bool,
) -> Result<Link, String> {
    let started = Instant::now();
    tracing::debug!(transport = ?reach.transport, "connecting");
    let result = connect_inner(reach, told, stop);
    let ms = started.elapsed().as_millis() as u64;
    match &result {
        Ok(link) => {
            tracing::info!(via = %link.via, ms, "connected");
            // A cable proves which phone this is, so its key can be trusted.
            if let (Some(links), false) = (&reach.links, link.via == Via::Wifi)
                && let Err(e) = links.learn(&link.session.hello)
            {
                tracing::warn!(error = %e, "could not look after the phones on Wi-Fi");
            }
        }
        // Debug: the desktop app retries every few seconds, and logs a
        // change of reason itself (watch.rs).
        Err(e) => tracing::debug!(ms, error = %e, "not connected"),
    }
    result.map_err(|e| {
        if reach.file_fallback {
            format!("{e}\nIf no connection works on this computer, add --to-file <file> --device-id <ID>, with the device ID QuitLock shows under Leave or recover, and import the file on the phone.")
        } else {
            e
        }
    })
}

fn connect_inner(
    reach: &Reach,
    told: &mut dyn FnMut(Waiting),
    stop: &dyn Fn() -> bool,
) -> Result<Link, String> {
    if reach.transport == Transport::Usb && !reach.transport.usb() {
        return Err("the USB accessory transport works on Linux only; use --transport adb".into());
    }
    let mut said: Vec<Waiting> = Vec::new();
    if reach.transport == Transport::Wifi {
        return over_wifi(reach, &mut once(&mut said, told), stop).map_err(|e| match e {
            Failed::Silent(why) | Failed::Answered(why) => why,
        });
    }
    let by_cable = match over_cable(reach, &mut once(&mut said, told), stop) {
        Ok(link) => return Ok(link),
        Err(why) => why,
    };
    // A locked phone was found, and says the same on Wi-Fi.
    let locked = said.contains(&Waiting::Unlock);
    if reach.transport != Transport::Auto || locked || stop() || !has_links(reach) {
        return Err(by_cable);
    }
    tracing::debug!(why = %by_cable, "no phone on a cable; trying Wi-Fi");
    over_wifi(reach, &mut once(&mut said, told), stop).map_err(|e| match e {
        Failed::Answered(why) => why,
        Failed::Silent(why) => format!("{by_cable}\nOver Wi-Fi: {why}"),
    })
}

/// `told`, for each wait only once.
fn once<'a>(
    said: &'a mut Vec<Waiting>,
    told: &'a mut dyn FnMut(Waiting),
) -> impl FnMut(Waiting) + 'a {
    move |w| {
        if !said.contains(&w) {
            said.push(w);
            told(w);
        }
    }
}

/// Whether a phone was set up here for Wi-Fi. A file that cannot be read
/// counts, so that the attempt says what is wrong with it.
fn has_links(reach: &Reach) -> bool {
    let links = reach.links.as_ref();
    links.is_some_and(|l| l.all().map_or(true, |phones| !phones.is_empty()))
}

fn over_wifi(
    reach: &Reach,
    tell: &mut dyn FnMut(Waiting),
    stop: &dyn Fn() -> bool,
) -> Result<Link, Failed> {
    let Some(links) = &reach.links else {
        return Err(Failed::Silent("Wi-Fi is not used here".into()));
    };
    let session = dial::connect(links, reach.address, !reach.no_search, tell, stop)?;
    Ok(Link {
        session,
        via: Via::Wifi,
        forward: None,
    })
}

/// Over adb or the USB accessory, whichever `reach` allows.
fn over_cable(
    reach: &Reach,
    mut tell: &mut dyn FnMut(Waiting),
    stop: &dyn Fn() -> bool,
) -> Result<Link, String> {
    // adb first: when it works it keeps the phone's file transfer as it is.
    let mut adb_problem: Option<PhoneProblem> = None;
    if reach.transport.adb() {
        let mut adb = Adb::new(reach.adb.as_deref());
        let started = Instant::now();
        loop {
            let problem = match adb.find_phone() {
                Ok(()) => return over_adb(adb, &mut tell, stop),
                Err(p) => p,
            };
            // Just plugged in, the adb server lists the phone a moment late,
            // or offline at first: wait for it rather than fail, or go round
            // it to the USB accessory.
            if adb_settling(&problem) && started.elapsed() < ADB_SETTLE {
                if started.elapsed() > Duration::from_secs(1) {
                    tell(Waiting::Adb);
                }
                if stop() {
                    return Err("stopped".into());
                }
                std::thread::sleep(POLL);
                continue;
            }
            match problem {
                // adb is on but cannot be used: that is the problem to fix, whatever else might work.
                p @ (PhoneProblem::Unauthorized
                | PhoneProblem::Offline
                | PhoneProblem::NoPermissions
                | PhoneProblem::Several
                | PhoneProblem::Other) => return Err(p.to_string()),
                PhoneProblem::None if phone_has_adb() => {
                    return Err("the phone has USB debugging on, but adb does not list it. Unplug it and plug it in again. If it still does not show, restart adb (`adb kill-server`), then try again.".into());
                }
                p if !reach.transport.usb() => return Err(no_adb(p)),
                // No phone over adb (an armed phone keeps it off) or no adb at all: try USB.
                p => {
                    tracing::debug!(problem = %p, "no phone over adb; trying the USB accessory");
                    adb_problem = Some(p);
                    break;
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        over_usb(reach, adb_problem.as_ref(), &mut tell, stop)
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err(no_adb(adb_problem.unwrap_or(PhoneProblem::None)))
    }
}

/// Whether adb may yet list the phone without anyone doing anything.
fn adb_settling(problem: &PhoneProblem) -> bool {
    match problem {
        PhoneProblem::Offline | PhoneProblem::Other => true,
        PhoneProblem::None => phone_has_adb(),
        _ => false,
    }
}

/// Whether a phone with USB debugging on is plugged in, as USB itself sees
/// it. Known on Linux only; elsewhere adb is the only way to the phone anyway.
fn phone_has_adb() -> bool {
    #[cfg(target_os = "linux")]
    {
        aoa::phone_has_adb()
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// adb found no phone (or none could be used) and nothing else will be tried.
fn no_adb(problem: PhoneProblem) -> String {
    match problem {
        PhoneProblem::None => format!(
            "{problem}\nIf QuitLock is armed on the phone, USB debugging stays off: open QuitLock, tap Allow USB debugging, then run this again."
        ),
        other => other.to_string(),
    }
}

/// Over adb: wake the app, then connect to its socket.
fn over_adb(
    adb: Adb,
    tell: &mut dyn FnMut(Waiting),
    stop: &dyn Fn() -> bool,
) -> Result<Link, String> {
    let started = Instant::now();
    let mut woken_at: Option<Instant> = None;
    loop {
        // The app listens for a while after each wake-up; wake it again now and then.
        if woken_at.is_none_or(|at| at.elapsed() > Duration::from_secs(10)) {
            wake(&adb)?;
            woken_at = Some(Instant::now());
        }
        match try_adb(&adb) {
            Ok(Some((session, port))) => {
                return Ok(Link {
                    session,
                    via: Via::Adb,
                    forward: Some((adb, port)),
                });
            }
            Ok(None) if started.elapsed() > WAKE_WAIT => {
                return Err("QuitLock on the phone did not answer over adb. Check that it is installed and as new as this tool (`adb install -r` the APK of this tool's version, or `quitlock setup` on a phone not set up yet), then run this again.".into());
            }
            Ok(None) => {}
            Err(session::Error::Ended(reason)) if reason == "locked" => {
                tell(Waiting::Unlock);
                if started.elapsed() > UNLOCK_WAIT {
                    return Err(session::Error::Ended(reason).to_string());
                }
            }
            Err(e) => return Err(e.to_string()),
        }
        if stop() {
            return Err("stopped".into());
        }
        std::thread::sleep(POLL);
    }
}

/// Ask the app to listen (every build; only an installed one hears it). The
/// receiver accepts only the shell user, so no other app can send this.
fn wake(adb: &Adb) -> Result<(), String> {
    let command = [RELEASE_PACKAGE, DEV_PACKAGE]
        .map(|p| {
            format!("am broadcast --include-stopped-packages -a {WAKE_ACTION} -p {p} >/dev/null")
        })
        .join("; ");
    adb.shell(&command).map(|_| ()).map_err(|e| e.to_string())
}

/// One attempt over adb: forward to the app's socket and read the hello.
/// None while the app is not listening yet.
fn try_adb(adb: &Adb) -> Result<Option<(Session<Stream>, u16)>, session::Error> {
    for name in [RELEASE_SOCKET, DEV_SOCKET] {
        let Ok(port) = adb.forward_abstract(name) else {
            continue;
        };
        let attempt = TcpStream::connect(("127.0.0.1", port)).and_then(|stream| {
            stream.set_read_timeout(Some(IO_TIMEOUT))?;
            stream.set_nodelay(true)?;
            Ok(stream)
        });
        match attempt
            .map_err(session::Error::from)
            .and_then(|stream| Session::start(Stream::Tcp(stream)))
        {
            Ok(session) => return Ok(Some((session, port))),
            // Nothing listening on this name (yet).
            Err(session::Error::Closed | session::Error::Io(_)) => adb.remove_forward(port),
            Err(e) => {
                adb.remove_forward(port);
                return Err(e);
            }
        }
    }
    Ok(None)
}

/// Over the USB accessory (Linux): switch the phone, and wait for the app to answer.
#[cfg(target_os = "linux")]
fn over_usb(
    reach: &Reach,
    adb_problem: Option<&PhoneProblem>,
    tell: &mut dyn FnMut(Waiting),
    stop: &dyn Fn() -> bool,
) -> Result<Link, String> {
    // When adb runs here, a phone with USB debugging on is adb's: see above.
    let adb_runs = !matches!(adb_problem, Some(PhoneProblem::Adb(_)));
    let mut usb = if reach.transport.adb() && adb_runs {
        aoa::Usb::new().leaving_adb_phones()
    } else {
        aoa::Usb::new()
    };
    let started = Instant::now();
    let mut locked_since: Option<Instant> = None;
    let mut seen = false;
    loop {
        match usb.step(USB_BUDGET)? {
            aoa::Step::Ready(stream) => match Session::start(Stream::Usb(stream)) {
                Ok(session) => {
                    return Ok(Link {
                        session,
                        via: Via::Usb,
                        forward: None,
                    });
                }
                Err(session::Error::Ended(reason)) if reason == "locked" => {
                    tell(Waiting::Unlock);
                    let since = *locked_since.get_or_insert_with(Instant::now);
                    if since.elapsed() > UNLOCK_WAIT {
                        return Err(session::Error::Ended(reason).to_string());
                    }
                    std::thread::sleep(POLL);
                }
                Err(e) => return Err(e.to_string()),
            },
            aoa::Step::Idle(aoa::State::NoAccess { vendor }) => {
                tracing::warn!(
                    vendor = format_args!("{vendor:04x}"),
                    "no permission to open the phone over USB"
                );
                let commands = udev::commands(&udev::udev_rules(&[vendor]));
                return Err(format!(
                    "{}. Allow it with a udev rule, then plug the phone in again:\n\n{commands}\n(`quitlock setup --udev` can do this for you.)",
                    udev::NO_ACCESS
                ));
            }
            aoa::Step::Idle(aoa::State::Nothing) => {
                let mut message = if seen {
                    "the phone did not come back as a USB accessory after the switch. Unplug it, plug it in again and run this again.".to_string()
                } else {
                    "no phone found over USB. Plug it in (any USB mode will do) and unlock it."
                        .to_string()
                };
                if let Some(problem) = usb.last_problem.take() {
                    tracing::debug!(%problem, "last USB problem");
                    message.push_str(&format!(" Last USB problem: {problem}."));
                }
                if reach.transport.adb() {
                    match adb_problem {
                        Some(PhoneProblem::None) | None => {}
                        Some(p) => message.push_str(&format!(" adb was not used: {p}")),
                    }
                }
                return Err(message);
            }
            aoa::Step::Idle(aoa::State::Switching | aoa::State::Waiting) => {
                seen = true;
                if started.elapsed() > Duration::from_secs(3) {
                    tell(Waiting::ChooseApp);
                }
            }
        }
        if started.elapsed() > USB_WAIT {
            let mut message = String::from(
                "the phone did not answer over USB. Unlock it, and if Android asks which app to open for the QuitLock CLI, choose QuitLock and Always; then run this again.",
            );
            if let Some(problem) = usb.last_problem.take() {
                message.push_str(&format!(" Last USB problem: {problem}."));
            }
            return Err(message);
        }
        if stop() {
            return Err("stopped".into());
        }
    }
}
