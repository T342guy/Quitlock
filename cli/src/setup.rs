//! `quitlock setup`: a guided first run. It asks a question at each step,
//! says what it is about to do, and hands the work to the same code as the
//! single commands (`key new`, `provision`, `enrol`, `partner join`).

use std::collections::BTreeSet;
use std::path::PathBuf;

use quitlock::config::{self, Config};
use quitlock::inspect::fingerprint;
use quitlock::keystore::{Entry, KeyStore};
use quitlock::link::Reach;
use quitlock::ui::{self, paint, Paint};

use crate::{AnyError, ApkSource};

/// `quitlock setup`.
pub fn run(reach: &Reach, store: &KeyStore) -> Result<(), AnyError> {
    if !ui::interactive() {
        return Err("`quitlock setup` asks questions, so it needs a terminal. Without one, use `quitlock key new` and then `quitlock provision`.".into());
    }
    println!();
    ui::heading("QuitLock setup");
    println!("  This sets up a phone with QuitLock, one step at a time. Each step says what");
    println!("  it will do before it does it, and you can stop at any question with Ctrl-C.");
    println!("  Nothing is enforced on the phone until you tap Arm there yourself.");
    println!();
    let what = ui::choose(
        "What would you like to do?",
        &[
            "Set up my phone",
            "Be someone's partner (they asked you to help; you need their invite file or their phone)",
            "Only check whether a phone can be set up (changes nothing)",
        ],
        Some(0),
    )?;
    match what {
        1 => partner(reach, store),
        2 => crate::provision::check(reach.adb.as_deref()),
        _ => owner(reach, store),
    }
}

fn step(n: u8, title: &str) {
    println!();
    ui::heading(&format!("Step {n} of 5: {title}"));
}

fn owner(reach: &Reach, store: &KeyStore) -> Result<(), AnyError> {
    step(1, "your key");
    let key = choose_key(store, "owner")?;

    step(2, "the phone");
    prepare_phone()?;

    step(3, "the QuitLock app");
    let source = choose_apk()?;

    step(4, "settings");
    let config = choose_config()?;

    step(5, "set up the phone");
    println!("  Now QuitLock will:");
    println!(
        "  - check the phone and help clear what stops setup (it asks before removing anything)"
    );
    println!("  - install the app and make it the phone's device owner");
    println!(
        "  - enrol your key '{}' with the settings above",
        paint(Paint::Bold, &key.name)
    );
    if !ui::yes_no("Go ahead?", true)? {
        return Err(stopped("the phone was not changed"));
    }
    let mut source = source;
    crate::provision::run(
        reach,
        store,
        crate::provision::Options {
            key: key.name.clone(),
            partner: None,
            config: Some(config.clone()),
        },
        &mut || source.take(),
    )?;
    // Only now: these are the settings the phone has.
    save_config(&config)?;

    ui::heading("You are set up");
    println!(
        "  - When you are ready, tap Arm in QuitLock on the phone. Until then nothing is enforced."
    );
    println!("  - To see the phone from here: tap Connect to PC on the phone, then run");
    println!("      quitlock status      (or  quitlock dash  for a live view)");
    println!("  - To change a setting: quitlock config pull quitlock.toml, edit it, then");
    println!("      quitlock config push quitlock.toml");
    println!("    Tightening applies at once; loosening waits out the phone's delay.");
    println!("  - To add a partner later: on the phone, People > Add a partner.");
    println!("  - To leave: quitlock exit request (it waits out the delay too).");
    println!("  Keep your recovery phrase safe: it is the only way to rebuild your key.");
    println!();
    Ok(())
}

fn partner(reach: &Reach, store: &KeyStore) -> Result<(), AnyError> {
    println!();
    println!("  As a partner you get a key of your own, and loosening changes on their phone");
    println!("  then need your approval as well.");
    let how = ui::choose(
        "How are you joining?",
        &[
            "I have an invite file they sent me",
            "I am with them and their phone, plugged into this computer",
        ],
        Some(0),
    )?;
    let key = ask_key_name("partner")?;
    match how {
        0 => {
            let file = ask_existing_file("Path to the invite file:")?;
            crate::partner::join(reach, store, Some(&file), &key, None)
        }
        _ => {
            println!("  On their phone: People > Add a partner > With your partner's computer, in person.");
            println!("  Then tap Connect to PC.");
            crate::partner::join(reach, store, None, &key, None)
        }
    }
}

// --- Step 1: the key ---------------------------------------------------------

fn choose_key(store: &KeyStore, default_name: &str) -> Result<Entry, AnyError> {
    println!("  Changes to the phone are signed with a key kept on this computer, locked by a");
    println!("  PIN or password. Its recovery phrase can rebuild it if this computer is lost.");
    let keys = store.list()?;
    let mut options: Vec<String> = keys
        .iter()
        .map(|k| format!("Use my key '{}' ({})", k.name, fingerprint(&k.public_key)))
        .collect();
    options.push("Create a new key".into());
    options.push("Restore a key from its recovery phrase".into());
    let labels: Vec<&str> = options.iter().map(String::as_str).collect();
    let default = if keys.len() == 1 { 0 } else { keys.len() };
    let pick = ui::choose("Which key?", &labels, Some(default))?;
    if pick < keys.len() {
        return Ok(keys[pick].clone());
    }
    let name = ask_key_name(default_name)?;
    if pick == keys.len() {
        crate::create_key(store, &name)
    } else {
        crate::restore_key(store, &name)
    }
}

fn ask_key_name(default: &str) -> Result<String, AnyError> {
    loop {
        let answer = ui::ask(&format!("Name for the key [{default}]:"))?;
        let name = if answer.is_empty() {
            default.to_string()
        } else {
            answer
        };
        match KeyStore::check_name(&name) {
            Ok(()) => return Ok(name),
            Err(e) => ui::warn(e),
        }
    }
}

// --- Step 2: the phone -------------------------------------------------------

fn prepare_phone() -> Result<(), AnyError> {
    println!("  Setup talks to the phone over adb, so turn on USB debugging:");
    println!("  1. Settings > About phone: tap Build number seven times.");
    println!("  2. Settings > System > Developer options: turn on USB debugging.");
    println!("  3. Plug the phone into this computer with a USB cable.");
    println!(
        "  When the phone asks \"Allow USB debugging?\", tick \"Always allow from this computer\"."
    );
    println!(
        "  {}",
        paint(
            Paint::Dim,
            "Once QuitLock is armed it turns USB debugging off again, and talks over USB without it."
        )
    );
    ui::press_enter("Press Enter when the phone is plugged in.")?;
    usb_access(false)
}

/// On Linux, check this user may open the phone over USB, and offer the
/// udev rule if not. `asked`: the user ran `setup --udev`, so always show it.
#[cfg(target_os = "linux")]
fn usb_access(asked: bool) -> Result<(), AnyError> {
    use quitlock::aoa::{self, Access};
    let vendors = match aoa::access()? {
        Access::Fine if !asked => return Ok(()),
        Access::Fine => {
            ui::ok("This computer can already open the phone over USB.");
            if !ui::yes_no("Install the udev rule anyway?", false)? {
                return Ok(());
            }
            Vec::new()
        }
        Access::NoPhone if !asked => return Ok(()),
        Access::NoPhone => {
            ui::info("No phone is plugged in, so the rule covers the USB accessory only. With the");
            println!("  phone plugged in, it also covers switching your phone's model into it.");
            Vec::new()
        }
        Access::Denied(vendors) => {
            println!();
            println!("  Linux does not let you open the phone over USB yet. On an armed phone,");
            println!("  QuitLock talks over USB without adb, so this needs a udev rule.");
            vendors
        }
    };
    install_udev(&vendors)
}

#[cfg(target_os = "linux")]
fn install_udev(vendors: &[u16]) -> Result<(), AnyError> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let path = quitlock::link::UDEV_RULES_PATH;
    let rules = quitlock::link::udev_rules(vendors);
    println!();
    println!("  The rule, for {path}:");
    for line in rules.lines() {
        println!("    {}", paint(Paint::Dim, line));
    }
    if !ui::yes_no(
        "Write it now? This runs sudo, which may ask for your password.",
        true,
    )? {
        println!("  To do it yourself later: quitlock setup --udev");
        return Ok(());
    }
    let mut tee = Command::new("sudo")
        .args(["tee", path])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not run sudo: {e}"))?;
    tee.stdin
        .take()
        .ok_or("could not write to sudo")?
        .write_all(rules.as_bytes())?;
    if !tee.wait()?.success() {
        return Err(format!("could not write {path}").into());
    }
    for args in [
        &["udevadm", "control", "--reload-rules"][..],
        &["udevadm", "trigger", "--subsystem-match=usb"][..],
    ] {
        let ok = Command::new("sudo").args(args).status()?.success();
        if !ok {
            ui::warn(format!("`sudo {}` failed", args.join(" ")));
        }
    }
    ui::ok(format!(
        "Wrote {path}. Unplug the phone and plug it in again."
    ));
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn usb_access(asked: bool) -> Result<(), AnyError> {
    if asked {
        ui::info("udev rules are a Linux thing. On this system, sessions go over adb.");
    }
    Ok(())
}

/// `quitlock setup --udev`.
pub fn udev() -> Result<(), AnyError> {
    usb_access(true)
}

// --- Step 3: the app ---------------------------------------------------------

/// An APK source chosen now and fetched when provisioning needs it (it is
/// not needed when QuitLock is already the phone's device owner).
pub struct LazyApk {
    path: Option<PathBuf>,
}

impl LazyApk {
    fn take(&mut self) -> Result<ApkSource, AnyError> {
        match self.path.take() {
            Some(path) => Ok(ApkSource {
                apk: std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?,
                label: format!("file {}", path.display()),
            }),
            None => crate::fetch_from_github(quitlock::github::DEFAULT_REPO, None),
        }
    }
}

fn choose_apk() -> Result<LazyApk, AnyError> {
    println!(
        "  The CLI checks the app is signed with the QuitLock release key before installing it."
    );
    let pick = ui::choose(
        "Where should the app come from?",
        &[
            "Download the latest release from GitHub (checked against its SHA256SUMS)",
            "An APK file I already downloaded",
        ],
        Some(0),
    )?;
    Ok(LazyApk {
        path: if pick == 1 {
            Some(ask_existing_file("Path to the APK:")?)
        } else {
            None
        },
    })
}

fn ask_existing_file(question: &str) -> Result<PathBuf, AnyError> {
    loop {
        let answer = ui::ask(question)?;
        let path = PathBuf::from(answer.trim_matches(['"', '\'']));
        if path.is_file() {
            return Ok(path);
        }
        ui::warn(format!("{} is not a file", path.display()));
    }
}

// --- Step 4: settings ---------------------------------------------------------

fn choose_config() -> Result<Config, AnyError> {
    let mut config = Config::default_config();
    println!("  The recommended settings:");
    crate::show_config(&config);
    println!(
        "  {}",
        paint(
            Paint::Dim,
            "You can change any of them later. Tightening applies at once; loosening waits out the delay."
        )
    );
    let adjust = ui::choose(
        "Settings",
        &["Use the recommended settings", "Adjust them now"],
        Some(0),
    )?;
    if adjust == 1 {
        adjust_config(&mut config)?;
        println!();
        println!("  Your settings:");
        crate::show_config(&config);
    }
    Ok(config)
}

fn adjust_config(config: &mut Config) -> Result<(), AnyError> {
    println!();
    println!("  The delay is how long any loosening change (and leaving QuitLock) waits on the");
    println!("  phone before it applies. Longer is stronger; you can raise it at once later,");
    println!("  but lowering it waits out the current delay.");
    let tiers: Vec<String> = config::TIERS
        .iter()
        .map(|(name, length)| format!("{name:<10} {length}"))
        .collect();
    let labels: Vec<&str> = tiers.iter().map(String::as_str).collect();
    config.delay_tier = ui::choose("Delay", &labels, Some(config.delay_tier))?;

    println!();
    println!("  The phone's DNS goes to a filtering service. The default blocks adult sites.");
    loop {
        let answer = ui::ask(&format!("DNS filter host [{}]:", config.dns_host))?;
        if answer.is_empty() {
            break;
        }
        if config::host_is_valid(&answer) {
            config.dns_host = answer;
            break;
        }
        ui::warn("that is not a host name (for example family-filter-dns.cleanbrowsing.org)");
    }

    println!();
    config.install_policy = ui::choose(
        "Which new apps may run?",
        &[
            "open: any app",
            "trusted_installers: apps from the Play Store or F-Droid; others are suspended",
            "approval_required: none until you allow it in the config",
        ],
        Some(config.install_policy),
    )?;

    println!();
    println!("  Lists take entries separated by commas or spaces; leave empty for none.");
    config.app_blocklist = ask_list(
        "Apps to block, by package name (e.g. com.example.app):",
        config,
        |c, list| c.app_blocklist = list,
    )?;
    config.url_blocklist = ask_list(
        "Websites to block in Chrome (e.g. example.com):",
        config,
        |c, list| c.url_blocklist = list,
    )?;
    Ok(())
}

/// Ask for a list until the config with it is valid. `set` puts it in place for the check.
fn ask_list(
    question: &str,
    config: &Config,
    set: impl Fn(&mut Config, BTreeSet<String>),
) -> Result<BTreeSet<String>, AnyError> {
    loop {
        let list = parse_list(&ui::ask(question)?);
        let mut trial = config.clone();
        set(&mut trial, list.clone());
        match Config::from_toml(&trial.to_toml()) {
            Ok(_) => return Ok(list),
            Err(e) => ui::warn(format!("{e}; try again")),
        }
    }
}

/// Entries separated by commas and/or whitespace.
pub fn parse_list(text: &str) -> BTreeSet<String> {
    text.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn save_config(config: &Config) -> Result<(), AnyError> {
    let path = PathBuf::from("quitlock.toml");
    if path.exists() {
        ui::info(format!(
            "{} already exists here and is left as it is. `quitlock config pull` fetches the phone's settings any time.",
            path.display()
        ));
        return Ok(());
    }
    if ui::yes_no(
        "Save these settings to quitlock.toml, for changing them later?",
        true,
    )? {
        crate::write_new(&path, config.to_toml().as_bytes())?;
        ui::ok(format!("Wrote {}.", path.display()));
    }
    Ok(())
}

fn stopped(what: &str) -> AnyError {
    format!("stopped; {what}").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_split_on_commas_and_spaces() {
        let list = parse_list(" a.b, c.d  e.f,,a.b ");
        assert_eq!(list.into_iter().collect::<Vec<_>>(), ["a.b", "c.d", "e.f"]);
        assert!(parse_list("   ").is_empty());
    }

    #[test]
    fn a_bad_list_entry_fails_the_config_check() {
        let mut config = Config::default_config();
        config.app_blocklist = parse_list("not a package");
        assert!(Config::from_toml(&config.to_toml()).is_err());
        config.app_blocklist = parse_list("com.example.app");
        assert!(Config::from_toml(&config.to_toml()).is_ok());
    }
}
