//! Thin wrapper around the `adb` program. The CLI never bundles adb; it is
//! found on `PATH` or given with `--adb`.

use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// How long one adb command may take before it is given up on. A wedged adb
/// server (often while a phone re-enumerates) would otherwise hang the CLI.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(20);
/// Installing an APK copies megabytes and lets the phone verify it.
const INSTALL_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug)]
pub enum Error {
    /// adb could not be started at all.
    NotFound(PathBuf, std::io::Error),
    /// adb ran and failed. Holds the command and its raw output.
    Failed {
        command: String,
        output: String,
    },
    Unexpected(String),
    /// adb did not finish in time.
    TimedOut(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotFound(path, e) => write!(
                f,
                "could not run adb ({}): {e}. Install Android platform-tools, or pass --adb <path>.",
                path.display()
            ),
            Error::Failed { command, output } => write!(f, "`adb {command}` failed: {output}"),
            Error::Unexpected(what) => write!(f, "unexpected output from adb: {what}"),
            Error::TimedOut(command) => write!(
                f,
                "`adb {command}` did not finish in time. Unplug the phone and plug it in again; if that does not help, run `adb kill-server`."
            ),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceState {
    /// Ready to use.
    Device,
    /// Plugged in, but this computer has not been allowed on the phone.
    Unauthorized,
    Offline,
    /// This computer's user may not open the phone over USB (Linux udev).
    NoPermissions,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub serial: String,
    pub state: DeviceState,
}

/// Parse the output of `adb devices`.
pub fn parse_devices(output: &str) -> Vec<Device> {
    output
        .lines()
        .skip_while(|line| !line.starts_with("List of devices"))
        .skip(1)
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let serial = parts.next()?;
            let state = match parts.next()? {
                "device" => DeviceState::Device,
                "unauthorized" => DeviceState::Unauthorized,
                "offline" => DeviceState::Offline,
                "no" if parts.next() == Some("permissions") => DeviceState::NoPermissions,
                _ => DeviceState::Other,
            };
            Some(Device {
                serial: serial.to_string(),
                state,
            })
        })
        .collect()
}

pub struct Adb {
    program: PathBuf,
    serial: Option<String>,
}

impl Adb {
    pub fn new(program: Option<&Path>) -> Adb {
        Adb {
            program: program.map_or_else(|| PathBuf::from("adb"), Path::to_path_buf),
            serial: None,
        }
    }

    /// Direct later commands at one device.
    pub fn select(&mut self, serial: &str) {
        self.serial = Some(serial.to_string());
    }

    fn command(&self, scoped: bool) -> Command {
        let mut command = Command::new(&self.program);
        // The desktop app has no console, so without this every adb call
        // would open a console window of its own, and take the focus.
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        if scoped && let Some(serial) = &self.serial {
            command.args(["-s", serial]);
        }
        command
    }

    /// Run adb with `args`, giving up after `limit`.
    fn output(&self, scoped: bool, args: &[&str], limit: Duration) -> Result<Output, Error> {
        let mut command = self.command(scoped);
        command.args(args);
        let started = std::time::Instant::now();
        let result = run_within(command, limit);
        // The subcommand only: an install's argument is a path in the home folder.
        let subcommand = args.first().copied().unwrap_or("");
        let ms = started.elapsed().as_millis() as u64;
        match &result {
            Ok(output) => {
                tracing::debug!(subcommand, exit = ?output.status.code(), ms, "adb ran")
            }
            Err(RunError::Spawn(e)) => {
                tracing::warn!(subcommand, error = %e, "adb could not start")
            }
            Err(RunError::TimedOut) => tracing::warn!(subcommand, ms, "adb timed out"),
        }
        result.map_err(|e| match e {
            RunError::Spawn(e) => Error::NotFound(self.program.clone(), e),
            RunError::TimedOut => Error::TimedOut(args.join(" ")),
        })
    }

    fn run(&self, args: &[&str]) -> Result<String, Error> {
        self.run_within(args, COMMAND_TIMEOUT)
    }

    fn run_within(&self, args: &[&str], limit: Duration) -> Result<String, Error> {
        let output = self.output(true, args, limit)?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(Error::Failed {
                command: args.join(" "),
                output: format!("{}{}", stdout.trim(), stderr.trim()),
            });
        }
        Ok(stdout)
    }

    pub fn devices(&self) -> Result<Vec<Device>, Error> {
        // Never scoped to a serial: this is how the serial is found.
        let output = self.output(false, &["devices"], COMMAND_TIMEOUT)?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        if !output.status.success() {
            return Err(Error::Failed {
                command: "devices".into(),
                output: format!(
                    "{}{}",
                    stdout.trim(),
                    String::from_utf8_lossy(&output.stderr).trim()
                ),
            });
        }
        Ok(parse_devices(&stdout))
    }

    /// Select the one phone adb can use, or say plainly why there is none.
    /// Never waits: a phone that is not ready is an error with what to do.
    pub fn find_phone(&mut self) -> Result<(), PhoneProblem> {
        let devices = self.devices().map_err(PhoneProblem::Adb)?;
        let serial = pick_phone(&devices)?;
        self.select(&serial);
        Ok(())
    }

    /// Forward a free local TCP port to an abstract Unix socket on the phone.
    /// Returns the port.
    pub fn forward_abstract(&self, socket_name: &str) -> Result<u16, Error> {
        let output = self.run(&["forward", "tcp:0", &format!("localabstract:{socket_name}")])?;
        output
            .trim()
            .parse()
            .map_err(|_| Error::Unexpected(output.trim().to_string()))
    }

    /// Run a shell command on the phone. Returns whether it succeeded and
    /// everything it printed (stdout, then stderr): error messages from
    /// `dpm` and `pm` matter as much as their output. `command` is passed to
    /// the phone's shell as is, so callers pass only fixed text and numbers.
    pub fn shell(&self, command: &str) -> Result<(bool, String), Error> {
        // Fixed text and numbers only (see above), so safe to log whole.
        tracing::trace!(command, "adb shell");
        let output = self.output(true, &["shell", command], COMMAND_TIMEOUT)?;
        let mut text = String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n");
        text.push_str(&String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n"));
        Ok((output.status.success(), text))
    }

    /// Install an APK, replacing an installed copy. `test_only` allows a dev
    /// build, which is marked test-only. Returns adb's output on failure.
    pub fn install(&self, apk: &Path, test_only: bool) -> Result<(), Error> {
        let path = apk.to_string_lossy();
        let mut args = vec!["install", "-r"];
        if test_only {
            args.push("-t");
        }
        args.push(&path);
        let out = self.run_within(&args, INSTALL_TIMEOUT)?;
        if out.contains("Success") {
            Ok(())
        } else {
            Err(Error::Failed {
                command: args.join(" "),
                output: out.trim().to_string(),
            })
        }
    }

    pub fn remove_forward(&self, port: u16) {
        // Best effort: the forward also disappears when adb goes off.
        let _ = self.run(&["forward", "--remove", &format!("tcp:{port}")]);
    }
}

/// Why no phone can be used over adb. Each says what to do.
#[derive(Debug)]
pub enum PhoneProblem {
    /// adb itself could not be run or failed.
    Adb(Error),
    None,
    Several,
    Unauthorized,
    Offline,
    NoPermissions,
    /// A state this CLI does not know, as adb printed it.
    Other,
}

impl fmt::Display for PhoneProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PhoneProblem::Adb(e) => write!(f, "{e}"),
            PhoneProblem::None => f.write_str(
                "no phone found over adb. Plug it in and turn on USB debugging: Settings > About phone, \
                 tap Build number seven times, then Settings > System > Developer options > USB debugging.",
            ),
            PhoneProblem::Several => f.write_str(
                "more than one phone or emulator is connected; leave only one plugged in",
            ),
            PhoneProblem::Unauthorized => f.write_str(
                "the phone has not allowed USB debugging from this computer. Unlock the phone and accept \
                 \"Allow USB debugging?\" (tick \"Always allow from this computer\"), then run this again. \
                 No prompt? Unplug the phone and plug it in again, or in Developer options tap \
                 \"Revoke USB debugging authorisations\" and replug.",
            ),
            PhoneProblem::Offline => f.write_str(
                "adb reports the phone offline. Unplug it and plug it in again (or turn USB debugging \
                 off and on), then run this again.",
            ),
            PhoneProblem::NoPermissions => f.write_str(
                "this computer does not let you use the phone over USB. Run `quitlock setup --udev`, \
                 plug the phone in again, then run this again.",
            ),
            PhoneProblem::Other => f.write_str(
                "adb sees the phone but cannot use it yet. Unplug it and plug it in again, then run this again.",
            ),
        }
    }
}

impl std::error::Error for PhoneProblem {}

/// The serial of the one usable phone in `devices`, or why there is none.
/// A usable phone wins over others that are not ready, which are often
/// stale entries; two usable ones are refused.
pub fn pick_phone(devices: &[Device]) -> Result<String, PhoneProblem> {
    let ready: Vec<_> = devices
        .iter()
        .filter(|d| d.state == DeviceState::Device)
        .collect();
    match ready.as_slice() {
        [one] => return Ok(one.serial.clone()),
        [_, _, ..] => return Err(PhoneProblem::Several),
        [] => {}
    }
    let has = |state| devices.iter().any(|d| d.state == state);
    Err(if devices.is_empty() {
        PhoneProblem::None
    } else if has(DeviceState::Unauthorized) {
        PhoneProblem::Unauthorized
    } else if has(DeviceState::NoPermissions) {
        PhoneProblem::NoPermissions
    } else if has(DeviceState::Offline) {
        PhoneProblem::Offline
    } else {
        PhoneProblem::Other
    })
}

enum RunError {
    Spawn(std::io::Error),
    TimedOut,
}

/// Run `command` to the end, collecting its output, or kill it after `limit`.
fn run_within(mut command: Command, limit: Duration) -> Result<Output, RunError> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(RunError::Spawn)?;
    // Drain both pipes on their own threads, so a chatty adb never blocks on a full pipe.
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        let bytes = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (done, ended) = std::sync::mpsc::channel::<()>();
        let into = bytes.clone();
        std::thread::spawn(move || {
            if let Some(mut pipe) = pipe {
                let mut chunk = [0u8; 8192];
                while let Ok(n @ 1..) = pipe.read(&mut chunk) {
                    into.lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .extend_from_slice(&chunk[..n]);
                }
            }
            drop(done);
        });
        (bytes, ended)
    };
    let stdout = drain(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let stderr = drain(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let started = Instant::now();
    let status = loop {
        match child.try_wait().map_err(RunError::Spawn)? {
            Some(status) => break status,
            None if started.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RunError::TimedOut);
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    // An adb server started by this call inherits the pipes and keeps them
    // open, so their ends may never come: take what has arrived by then.
    let collect = |(bytes, ended): (
        std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
        std::sync::mpsc::Receiver<()>,
    )| {
        // Disconnected when the pipe ended; the process has exited, so what
        // is left comes at once, and a wait that runs out keeps what was read.
        let _ = ended.recv_timeout(Duration::from_secs(2));
        std::mem::take(&mut *bytes.lock().unwrap_or_else(|e| e.into_inner()))
    };
    Ok(Output {
        status,
        stdout: collect(stdout),
        stderr: collect(stderr),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_device_lists() {
        let none = "List of devices attached\n\n";
        assert!(parse_devices(none).is_empty());

        let mixed = "* daemon not running; starting now at tcp:5037\n* daemon started successfully\n\
            List of devices attached\n\
            emulator-5554\tdevice\n\
            R58M12ABCDE\tunauthorized\n\
            0123456789ABCDEF\toffline\n\
            ZY22\tno permissions (missing udev rules? user is in the plugdev group); see [http://developer.android.com/tools/device.html]\n\n";
        let devices = parse_devices(mixed);
        assert_eq!(
            devices
                .iter()
                .map(|d| (d.serial.as_str(), d.state))
                .collect::<Vec<_>>(),
            [
                ("emulator-5554", DeviceState::Device),
                ("R58M12ABCDE", DeviceState::Unauthorized),
                ("0123456789ABCDEF", DeviceState::Offline),
                ("ZY22", DeviceState::NoPermissions),
            ]
        );

        // Windows line endings.
        let crlf = "List of devices attached\r\nemulator-5554\tdevice\r\n\r\n";
        assert_eq!(parse_devices(crlf).len(), 1);
    }

    #[test]
    fn missing_adb_is_reported_plainly() {
        let adb = Adb::new(Some(Path::new("/nonexistent/adb")));
        let message = adb.devices().unwrap_err().to_string();
        assert!(message.contains("--adb"), "{message}");
    }

    fn device(serial: &str, state: DeviceState) -> Device {
        Device {
            serial: serial.into(),
            state,
        }
    }

    #[test]
    fn a_phone_that_is_not_ready_is_an_error_at_once() {
        use DeviceState::*;
        let problem = |devices: &[super::Device]| pick_phone(devices).unwrap_err();
        assert!(matches!(problem(&[]), PhoneProblem::None));
        assert!(matches!(
            problem(&[device("a", Unauthorized)]),
            PhoneProblem::Unauthorized
        ));
        assert!(matches!(
            problem(&[device("a", Offline)]),
            PhoneProblem::Offline
        ));
        assert!(matches!(
            problem(&[device("a", NoPermissions)]),
            PhoneProblem::NoPermissions
        ));
        assert!(matches!(
            problem(&[device("a", Other)]),
            PhoneProblem::Other
        ));
        assert!(matches!(
            problem(&[device("a", Device), device("b", Device)]),
            PhoneProblem::Several
        ));
        // Unauthorised is named even when another device is offline.
        assert!(matches!(
            problem(&[device("a", Offline), device("b", Unauthorized)]),
            PhoneProblem::Unauthorized
        ));
        assert!(
            problem(&[device("a", Unauthorized)])
                .to_string()
                .contains("Allow USB debugging")
        );
    }

    #[test]
    fn one_ready_phone_is_picked_beside_stale_entries() {
        let devices = [
            device("old", DeviceState::Offline),
            device("new", DeviceState::Device),
        ];
        assert_eq!(pick_phone(&devices).unwrap(), "new");
    }

    #[cfg(unix)]
    #[test]
    fn a_command_that_hangs_is_killed() {
        let mut command = Command::new("sleep");
        command.arg("5");
        let started = Instant::now();
        assert!(matches!(
            run_within(command, Duration::from_millis(200)),
            Err(RunError::TimedOut)
        ));
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}
