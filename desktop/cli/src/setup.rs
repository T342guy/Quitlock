//! `quitlock setup`: a guided first run. It asks a question at each step,
//! says what it is about to do, and hands the work to the same code as the
//! single commands (`key new`, `provision`, `enrol`, `partner join`).

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::ui::{self, Paint, paint};
use quitlock_core::config::{self, Config};
use quitlock_core::inspect::fingerprint;
use quitlock_core::keystore::{Entry, KeyStore};
use quitlock_core::link::Reach;

use crate::{AnyError, ApkSource};

/// `quitlock setup`.
pub fn run(reach: &Reach, store: &KeyStore) -> Result<(), AnyError> {
    if !ui::interactive() {
        return Err("`quitlock setup` asks questions, so it needs a terminal. Without one, use `quitlock key new` and then `quitlock provision`.".into());
    }
    ui::intro("QuitLock setup");
    println!("  This sets up a phone with QuitLock, one step at a time. Each step says what");
    println!("  it will do before it does it, and you can stop at any question with Ctrl-C.");
    println!("  Nothing is enforced on the phone until you tap Arm there yourself.");
    println!();
    let what = ui::choose(
        "What would you like to do?",
        &[
            "Set up my phone",
            "Be someone's partner (they asked you to help)",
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

const STEPS: usize = 5;

fn step(n: usize, title: &str) {
    ui::step(n, STEPS, title);
}

fn owner(reach: &Reach, store: &KeyStore) -> Result<(), AnyError> {
    step(1, "Your key");
    let key = choose_key(store, "owner")?;

    step(2, "The phone");
    prepare_phone(reach)?;

    step(3, "The QuitLock app");
    let source = choose_apk()?;

    step(4, "Settings");
    let config = choose_config()?;

    step(5, "Set up the phone");
    ui::panel(
        "What happens now",
        &[
            "Check the phone and help clear what stops setup (asking before removing anything)"
                .to_string(),
            "Install the app and make it the phone's device owner".to_string(),
            format!(
                "Enrol your key '{}' with the settings above",
                paint(Paint::Bold, &key.name)
            ),
        ],
    );
    if !ui::yes_no("Go ahead?", true)? {
        return Err(stopped("the phone was not changed"));
    }
    // Saved first, so a failure on the way to the phone never loses them.
    let saved = save_config(&config)?;
    let mut source = source;
    let done = crate::provision::run(
        reach,
        store,
        crate::provision::Options {
            key: key.name.clone(),
            partners: Vec::new(),
            rule: None,
            config: Some(config.clone()),
        },
        &mut || source.take(),
    );
    if let Err(e) = done {
        if let Some(path) = saved {
            ui::info(format!(
                "Your settings are saved in {}. Once the problem is fixed, run `quitlock setup` again, or send them with `quitlock enrol --config {}`.",
                path.display(),
                path.display()
            ));
        }
        return Err(e);
    }

    println!();
    let cmd = |c: &str| paint(Paint::Cyan, c);
    ui::panel(
        "Next steps",
        &[
            format!(
                "{} When you are ready, tap Arm in QuitLock on the phone.",
                paint(Paint::Bold, "Arm:")
            ),
            "  Until then nothing is enforced.".to_string(),
            format!(
                "{} with the phone plugged in and unlocked, {} or {}",
                paint(Paint::Bold, "Look:"),
                cmd("quitlock status"),
                cmd("quitlock dash")
            ),
            format!(
                "{} {} (opens the phone's settings in your editor)",
                paint(Paint::Bold, "Change:"),
                cmd("quitlock config edit")
            ),
            "  Tightening applies at once; loosening waits out the phone's delay.".to_string(),
            format!(
                "{} on the phone, People > Add a partner",
                paint(Paint::Bold, "Partner:")
            ),
            format!(
                "{} {} (it waits out the delay too)",
                paint(Paint::Bold, "Leave:"),
                cmd("quitlock exit request")
            ),
        ],
    );
    println!(
        "  {}",
        paint(
            Paint::Yellow,
            "Keep your recovery phrase safe: it is the only way to rebuild your key."
        )
    );
    ui::outro("You are set up");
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
            println!(
                "  On their phone: People > Add a partner > With your partner's computer, in person."
            );
            println!("  Then plug it into this computer and keep it unlocked.");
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

fn prepare_phone(reach: &Reach) -> Result<(), AnyError> {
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
            if cfg!(windows) {
                "Once QuitLock is armed it turns USB debugging off again; to connect then, tap Allow USB debugging in QuitLock on the phone."
            } else {
                "Once QuitLock is armed it turns USB debugging off again, and talks over USB without it."
            }
        )
    );
    ui::press_enter("Press Enter when the phone is plugged in.")?;
    usb_access(false)?;
    // Now, not at the last step: a phone that has not allowed this computer
    // stops setup here, with what to do, before any more questions.
    crate::provision::find_phone(reach.adb.as_deref())?;
    ui::ok("Found the phone over adb.");
    Ok(())
}

/// On Linux, check this user may open the phone over USB, and offer the
/// udev rule if not. `asked`: the user ran `setup --udev`, so always show it.
#[cfg(target_os = "linux")]
fn usb_access(asked: bool) -> Result<(), AnyError> {
    use quitlock_core::aoa::{self, Access};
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
    use quitlock_core::udev::{self, Elevate};
    let path = udev::UDEV_RULES_PATH;
    let rules = udev::udev_rules(vendors);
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
    for warning in udev::install(&rules, Elevate::Sudo)? {
        ui::warn(warning);
    }
    ui::ok(format!(
        "Wrote {path}. Unplug the phone and plug it in again."
    ));
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn usb_access(asked: bool) -> Result<(), AnyError> {
    if asked {
        ui::info(
            "udev rules are a Linux thing. On this system, the CLI reaches the phone over adb.",
        );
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
            None => crate::update::fetch_matching(quitlock_core::github::DEFAULT_REPO),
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
            "The release of this CLI's version, from GitHub (checked against its SHA256SUMS)",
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
    ui::panel("The recommended settings", &crate::config_rows(&config));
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
    }
    // Arming is where the phone first tries the host; find out now instead.
    while !crate::check_dns_host(&config.dns_host) {
        if !ui::yes_no("Choose another DNS filter host?", true)? {
            break;
        }
        ask_dns_host(&mut config)?;
        ask_fallback_if_same_provider(&mut config)?;
    }
    if let Some(fallback) = &config.dns_fallback {
        crate::config::check_fallback_host(fallback);
    }
    if adjust == 1 {
        println!();
        ui::panel("Your settings", &crate::config_rows(&config));
    }
    Ok(config)
}

/// Ask for the DNS filter host; an empty answer keeps the one there is.
fn ask_dns_host(config: &mut Config) -> Result<(), AnyError> {
    loop {
        let answer = ui::ask(&format!("DNS filter host [{}]:", config.dns_host))?;
        if answer.is_empty() {
            return Ok(());
        }
        if config::host_is_valid(&answer) {
            config.dns_host = answer;
            return Ok(());
        }
        ui::warn("that is not a host name (for example family-filter-dns.cleanbrowsing.org)");
    }
}

/// Ask for the fallback filter host: an empty answer keeps the one there
/// is, `none` removes it. It must be on another provider than the DNS filter.
fn ask_fallback_host(config: &mut Config) -> Result<(), AnyError> {
    loop {
        let now = config.dns_fallback.as_deref().unwrap_or("none");
        let answer = ui::ask(&format!("Fallback DNS filter host, or none [{now}]:"))?;
        if answer.is_empty() {
            return Ok(());
        }
        if answer.eq_ignore_ascii_case("none") {
            config.dns_fallback = None;
            return Ok(());
        }
        if !config::host_is_valid(&answer) {
            ui::warn("that is not a host name (for example adult-filter-dns.cleanbrowsing.org)");
        } else if config::same_provider(&config.dns_host, &answer) {
            ui::warn(format!(
                "that is run by the same provider as {}, so it would likely fail along with it; choose another",
                config.dns_host
            ));
        } else {
            config.dns_fallback = Some(answer);
            return Ok(());
        }
    }
}

/// After the DNS filter changed: a fallback on its provider is refused, so ask again.
fn ask_fallback_if_same_provider(config: &mut Config) -> Result<(), AnyError> {
    if config.fallback_problem().is_some() {
        ui::warn("the fallback filter is run by the same provider as the new DNS filter");
        ask_fallback_host(config)?;
    }
    Ok(())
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
    println!("  It must offer DNS over TLS (Android's Private DNS).");
    ask_dns_host(config)?;
    println!();
    println!("  A fallback filter, from another provider, is used only while that one does");
    println!("  not answer, so an outage there does not leave the phone with no internet.");
    ask_fallback_host(config)?;

    println!();
    config.install_policy = ui::choose(
        "Which new apps may run?",
        &[
            "Any app (open)",
            "From the Play Store or F-Droid only (trusted_installers)",
            "None until allowed in the config (approval_required)",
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
    ui::warn_needed(config);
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

/// Save the chosen settings to quitlock.toml, for changing them later and
/// for sending them again if setup stops part-way. Returns where, if saved.
fn save_config(config: &Config) -> Result<Option<PathBuf>, AnyError> {
    let path = PathBuf::from("quitlock.toml");
    if path.exists() {
        let same = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| Config::from_toml(&text).ok())
            .is_some_and(|saved| &saved == config);
        if same {
            return Ok(Some(path));
        }
        if !ui::yes_no(
            "quitlock.toml here holds other settings. Replace it with these?",
            false,
        )? {
            ui::info("quitlock.toml is left as it is; it does not match what goes to the phone.");
            return Ok(None);
        }
        quitlock_core::files::replace_file(&path, config.to_toml().as_bytes())?;
        ui::ok(format!("Saved these settings to {}.", path.display()));
        return Ok(Some(path));
    }
    if ui::yes_no(
        "Save these settings to quitlock.toml, for changing them later?",
        true,
    )? {
        crate::write_new(&path, config.to_toml().as_bytes())?;
        ui::ok(format!("Saved these settings to {}.", path.display()));
        return Ok(Some(path));
    }
    Ok(None)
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
