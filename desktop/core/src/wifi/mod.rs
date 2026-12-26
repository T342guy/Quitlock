//! The Wi-Fi link (docs/src/protocol/wifi.md): reaching the phone over the
//! local network, as a peer, with nothing in between (docs/src/design/invariants.md,
//! "No third-party services"). The computer finds the phone by its device ID,
//! proves itself with a link certificate signed by an enrolled key, and then
//! carries the same frames as over USB, encrypted.

pub mod linkcert;
pub mod noise;
pub mod probe;

/// The UDP port probes go to, and the TCP port the phone listens on when it is free.
pub const PORT: u16 = 45617;
