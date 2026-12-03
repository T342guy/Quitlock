//! QuitLock desktop library: everything the `quitlock` command line and the
//! `quitlock-gui` desktop app do, without any terminal or window code. The
//! programs ask the questions and show the answers.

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
pub mod session;
pub mod style;
