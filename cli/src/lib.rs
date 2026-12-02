//! QuitLock desktop library: the code behind the `quitlock` binary.

pub mod adb;
#[cfg(target_os = "linux")]
pub mod aoa;
pub mod apk;
pub mod bundle;
pub mod cjson;
pub mod config;
pub mod dnscheck;
pub mod eventlog;
pub mod github;
pub mod inspect;
pub mod invite;
pub mod keyfile;
pub mod keystore;
pub mod link;
pub mod phrase;
pub mod preflight;
mod prompt;
pub mod session;
pub mod tui;
pub mod ui;
