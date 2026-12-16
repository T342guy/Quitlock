//! The udev rule that lets the person at this computer open the phone over
//! USB on Linux, which the USB accessory needs (docs/src/guide/install.md,
//! "With the command line", step 4). Writing it needs root. The CLI runs `sudo`, which
//! asks in the terminal; the desktop app runs `pkexec`, which asks in a
//! window of the desktop's own, once for every step
//! (docs/src/dev/decisions.md, "Made for the first release (2026-12-15)").

use std::io::Write;
use std::process::{Command, Stdio};

/// Where the udev rule goes.
pub const UDEV_RULES_PATH: &str = "/etc/udev/rules.d/70-quitlock.rules";

/// How every "may not open the phone over USB" message starts, so the
/// desktop app can offer the rule when a connection fails for that reason.
pub const NO_ACCESS: &str = "this computer does not let you use the phone over USB";

/// udev rules that let the logged-in user open the phone over USB: the
/// accessory itself, plus each phone maker's vendor ID in `vendors`, which
/// is needed to switch the phone into accessory mode.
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

/// The commands that write `rules` and load them, to run by hand.
pub fn commands(rules: &str) -> String {
    format!(
        "sudo tee {UDEV_RULES_PATH} <<'EOF'\n{rules}EOF\nsudo udevadm control --reload-rules\nsudo udevadm trigger --subsystem-match=usb\n"
    )
}

/// How [`install`] gets root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Elevate {
    /// `sudo`, which asks in the terminal this program runs in.
    Sudo,
    /// `pkexec`, which asks in a window, for a program with no terminal.
    Pkexec,
}

/// Whether `pkexec` is installed, so the desktop app can offer to use it.
pub fn pkexec_found() -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join("pkexec").is_file()))
}

/// Write `rules` to [`UDEV_RULES_PATH`] as root, then reload udev and apply
/// it to what is plugged in. Ok holds what went wrong after the rule was
/// written (it is in place, but may need the phone plugged in again or a
/// restart); Err means it was not written.
pub fn install(rules: &str, how: Elevate) -> Result<Vec<String>, String> {
    tracing::info!(?how, "writing the udev rule");
    let result = match how {
        Elevate::Sudo => install_with_sudo(rules),
        Elevate::Pkexec => install_with_pkexec(rules),
    };
    match &result {
        Ok(warnings) => tracing::info!(warnings = warnings.len(), "udev rule written"),
        Err(why) => tracing::warn!(%why, "udev rule not written"),
    }
    result
}

fn install_with_sudo(rules: &str) -> Result<Vec<String>, String> {
    let mut tee = Command::new("sudo")
        .args(["tee", UDEV_RULES_PATH])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not run sudo: {e}"))?;
    tee.stdin
        .take()
        .ok_or("could not write to sudo")?
        .write_all(rules.as_bytes())
        .map_err(|e| format!("could not write to sudo: {e}"))?;
    let written = tee.wait().map_err(|e| format!("sudo failed: {e}"))?;
    if !written.success() {
        return Err(format!("could not write {UDEV_RULES_PATH}"));
    }
    let mut warnings = Vec::new();
    for args in [RELOAD, TRIGGER] {
        let ok = Command::new("sudo")
            .args(args)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            tracing::warn!(command = args.join(" "), "udevadm failed");
            warnings.push(format!("`sudo {}` failed", args.join(" ")));
        }
    }
    Ok(warnings)
}

const RELOAD: &[&str] = &["udevadm", "control", "--reload-rules"];
const TRIGGER: &[&str] = &["udevadm", "trigger", "--subsystem-match=usb"];

/// The shell run as root by pkexec. The rule and the path come in as `$1`
/// and `$2`, never as part of the script, so nothing in them is run. The
/// exit code says which step failed.
const PKEXEC_SCRIPT: &str = "printf '%s' \"$1\" > \"$2\" || exit 3; udevadm control --reload-rules || exit 4; udevadm trigger --subsystem-match=usb || exit 5";

/// pkexec's arguments. `--disable-internal-agent`: with no password window
/// to show, fail rather than ask on a terminal the desktop app has not got
/// (docs/src/dev/platform-facts.md, item 26).
fn pkexec_args(rules: &str) -> Vec<&str> {
    vec![
        "--disable-internal-agent",
        "/bin/sh",
        "-c",
        PKEXEC_SCRIPT,
        "sh",
        rules,
        UDEV_RULES_PATH,
    ]
}

fn install_with_pkexec(rules: &str) -> Result<Vec<String>, String> {
    let status = Command::new("pkexec")
        .args(pkexec_args(rules))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()
        .map_err(|e| format!("could not run pkexec: {e}"))?;
    tracing::debug!(code = ?status.code(), "pkexec finished");
    pkexec_outcome(status.code())
}

/// What pkexec's exit code means. 126 and 127 are pkexec's own
/// (docs/src/dev/platform-facts.md, item 26); 3 to 5 are [`PKEXEC_SCRIPT`]'s.
fn pkexec_outcome(code: Option<i32>) -> Result<Vec<String>, String> {
    match code {
        Some(0) => Ok(Vec::new()),
        Some(4) => Ok(vec![
            "udev did not reload its rules. If plugging the phone in again is not enough, restart the computer".into(),
        ]),
        Some(5) => Ok(vec![
            "udev did not apply the rule to what is plugged in. Plugging the phone in again does".into(),
        ]),
        Some(3) => Err(format!("could not write {UDEV_RULES_PATH}")),
        Some(126) => Err("the password window was closed, so nothing was changed".into()),
        Some(127) => Err(
            "pkexec could not get permission: no password window could be shown, or this account may not do this. Nothing was changed".into(),
        ),
        Some(other) => Err(format!("pkexec stopped with code {other}")),
        None => Err("pkexec was stopped by a signal".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rule_covers_the_accessory_and_each_maker_once() {
        let rules = udev_rules(&[0x04e8, 0x18d1]);
        assert_eq!(rules.lines().count(), 2);
        assert!(rules.contains("\"04e8\""));
        assert!(rules.ends_with("ATTR{idVendor}==\"18d1\", TAG+=\"uaccess\"\n"));
        assert_eq!(udev_rules(&[]).lines().count(), 1);
    }

    #[test]
    fn the_commands_write_the_rule_where_it_goes_and_load_it() {
        let rules = udev_rules(&[0x04e8]);
        let commands = commands(&rules);
        assert!(commands.starts_with(&format!("sudo tee {UDEV_RULES_PATH} <<'EOF'\n{rules}EOF\n")));
        assert!(commands.contains("sudo udevadm control --reload-rules\n"));
        assert!(commands.contains("sudo udevadm trigger --subsystem-match=usb\n"));
    }

    #[test]
    fn pkexec_gets_the_rule_as_an_argument_not_as_script() {
        let rules = "SUBSYSTEM==\"usb\"; rm -rf / $(reboot)\n";
        let args = pkexec_args(rules);
        assert_eq!(args[0], "--disable-internal-agent");
        assert_eq!(args[1], "/bin/sh");
        assert_eq!(args[3], PKEXEC_SCRIPT);
        assert!(!PKEXEC_SCRIPT.contains("SUBSYSTEM"));
        assert_eq!(&args[5..], &[rules, UDEV_RULES_PATH]);
    }

    #[test]
    fn pkexec_codes_say_what_happened() {
        assert_eq!(pkexec_outcome(Some(0)), Ok(Vec::new()));
        assert_eq!(pkexec_outcome(Some(4)).unwrap().len(), 1);
        assert_eq!(pkexec_outcome(Some(5)).unwrap().len(), 1);
        assert!(
            pkexec_outcome(Some(3))
                .unwrap_err()
                .contains(UDEV_RULES_PATH)
        );
        assert!(pkexec_outcome(Some(126)).unwrap_err().contains("closed"));
        assert!(
            pkexec_outcome(Some(127))
                .unwrap_err()
                .contains("Nothing was changed")
        );
        assert!(pkexec_outcome(None).is_err());
    }

    #[test]
    fn the_messages_about_usb_access_start_alike() {
        assert!(
            crate::adb::PhoneProblem::NoPermissions
                .to_string()
                .starts_with(NO_ACCESS)
        );
    }
}
