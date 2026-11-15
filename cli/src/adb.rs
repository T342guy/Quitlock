//! Thin wrapper around the `adb` program. The CLI never bundles adb; it is
//! found on `PATH` or given with `--adb`.

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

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

    fn run(&self, args: &[&str]) -> Result<String, Error> {
        let mut command = Command::new(&self.program);
        if let Some(serial) = &self.serial {
            command.args(["-s", serial]);
        }
        let output = command
            .args(args)
            .output()
            .map_err(|e| Error::NotFound(self.program.clone(), e))?;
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
        let output = Command::new(&self.program)
            .arg("devices")
            .output()
            .map_err(|e| Error::NotFound(self.program.clone(), e))?;
        Ok(parse_devices(&String::from_utf8_lossy(&output.stdout)))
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
        let mut process = Command::new(&self.program);
        if let Some(serial) = &self.serial {
            process.args(["-s", serial]);
        }
        let output = process
            .args(["shell", command])
            .output()
            .map_err(|e| Error::NotFound(self.program.clone(), e))?;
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
        let out = self.run(&args)?;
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
                ("ZY22", DeviceState::Other),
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
}
