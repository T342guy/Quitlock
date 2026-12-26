//! QuitLock desktop library: everything the `quitlock` command line and the
//! `quitlock-gui` desktop app do, without any terminal or window code. The
//! programs ask the questions and show the answers.

pub mod adb;
#[cfg(target_os = "linux")]
pub mod aoa;
pub mod apk;
pub mod apps;
pub mod browsers;
pub mod bundle;
pub mod change;
pub mod cjson;
pub mod config;
pub mod dnscheck;
pub mod eventlog;
#[cfg(test)]
mod fake_phone;
pub mod files;
pub mod github;
pub mod inspect;
pub mod invite;
pub mod keyfile;
pub mod keys;
pub mod keystore;
pub mod link;
pub mod logging;
pub mod phone;
pub mod phone_secret;
pub mod phrase;
pub mod preflight;
pub mod provision;
pub mod release;
pub mod rule;
pub mod services;
pub mod session;
pub mod status;
pub mod style;
pub mod tally;
pub mod udev;
pub mod update;
pub mod watch;
pub mod wifi;

/// The error the library's operations return: a message for a person,
/// which says what to do where it can. Send, so a background thread can
/// hand it to the window.
pub type Error = Box<dyn std::error::Error + Send + Sync>;
