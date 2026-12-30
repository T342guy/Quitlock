//! QuitLock's library: everything the `quitlock` command line and the
//! `quitlock-gui` desktop app do, without any terminal or window code. The
//! programs ask the questions and show the answers.
//!
//! What only reads and judges is always there: [`bundle`], [`config`],
//! [`rule`], [`eventlog`], [`status`]. The rest comes with the feature
//! `desktop`, which is on unless turned off. QuitLock Circle, a group's own
//! server, turns it off and uses `circle` instead, so that no code of its
//! reaches a phone or the network by way of this library.

#[cfg(feature = "desktop")]
pub mod adb;
#[cfg(all(feature = "desktop", target_os = "linux"))]
pub mod aoa;
pub mod apk;
pub mod apps;
pub mod browsers;
pub mod bundle;
#[cfg(feature = "desktop")]
pub mod change;
#[cfg(feature = "circle")]
pub mod circle;
pub mod cjson;
pub mod config;
#[cfg(feature = "desktop")]
pub mod dnscheck;
pub mod eventlog;
#[cfg(all(test, feature = "desktop"))]
mod fake_phone;
#[cfg(feature = "desktop")]
pub mod files;
#[cfg(feature = "desktop")]
pub mod github;
pub mod inspect;
#[cfg(feature = "desktop")]
pub mod invite;
#[cfg(feature = "desktop")]
pub mod keyfile;
#[cfg(feature = "desktop")]
pub mod keys;
#[cfg(feature = "desktop")]
pub mod keystore;
#[cfg(feature = "desktop")]
pub mod link;
#[cfg(feature = "desktop")]
pub mod logging;
#[cfg(feature = "desktop")]
pub mod phone;
pub mod phone_secret;
#[cfg(feature = "desktop")]
pub mod phrase;
#[cfg(feature = "desktop")]
pub mod preflight;
#[cfg(feature = "desktop")]
pub mod provision;
#[cfg(feature = "desktop")]
pub mod release;
pub mod rule;
pub mod services;
pub mod session;
pub mod status;
pub mod style;
pub mod tally;
#[cfg(feature = "desktop")]
pub mod udev;
#[cfg(feature = "desktop")]
pub mod update;
#[cfg(feature = "desktop")]
pub mod watch;
#[cfg(feature = "desktop")]
pub mod wifi;

/// The error the library's operations return: a message for a person,
/// which says what to do where it can. Send, so a background thread can
/// hand it to the window.
pub type Error = Box<dyn std::error::Error + Send + Sync>;
