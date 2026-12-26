//! Reaching a phone set up on this computer over Wi-Fi: where it was last,
//! then a search, or only the address a person typed; then the handshake
//! and the hello (docs/src/protocol/wifi.md).

use std::net::{SocketAddr, SocketAddrV4, TcpStream};
use std::time::{Duration, Instant};

use super::links::{Linked, Links};
use super::{PORT, noise, search};
use crate::Error;
use crate::link::{IO_TIMEOUT, POLL, Stream, UNLOCK_WAIT, Waiting};
use crate::session::{self, Session};

/// How long a phone has to take a connection. On the same network it takes
/// some milliseconds, or a few hundred when its Wi-Fi is asleep.
const DIAL: Duration = Duration::from_millis(1500);
/// How long the phone itself allows a handshake.
const HANDSHAKE: Duration = Duration::from_secs(10);

/// Why no connection came of it, for a person.
#[derive(Debug)]
pub(crate) enum Failed {
    /// No phone set up here answered.
    Silent(String),
    /// The phone answered, and this is what stands in the way.
    Answered(String),
}

/// An address a person typed: `192.168.1.20`, with or without a port.
pub fn parse_address(text: &str) -> Result<SocketAddrV4, Error> {
    let text = text.trim();
    let address = text
        .parse()
        .or_else(|_| text.parse().map(|ip| SocketAddrV4::new(ip, PORT)))
        .map_err(|_| {
            format!("'{text}' is not an address like the one QuitLock shows on the phone, for example 192.168.1.20")
        })?;
    // The phone answers on its local network only; this keeps a typing
    // mistake from reaching out to somebody else's computer.
    if !address.ip().is_private() && !address.ip().is_loopback() {
        return Err(format!(
            "{} is not on a local network. Type the address QuitLock shows on the phone.",
            address.ip()
        )
        .into());
    }
    Ok(address)
}

/// Connect to a phone set up here: at `address` if given; otherwise where
/// each was last, then, with `search`, wherever one answers on the network.
pub(crate) fn connect(
    links: &Links,
    address: Option<SocketAddrV4>,
    search: bool,
    tell: &mut dyn FnMut(Waiting),
    stop: &dyn Fn() -> bool,
) -> Result<Session<Stream>, Failed> {
    let phones = links.all().map_err(|e| Failed::Silent(e.to_string()))?;
    if phones.is_empty() {
        return Err(Failed::Silent("this computer is not set up to reach a phone over Wi-Fi. Connect with a cable, then run `quitlock wifi link`, or use Wi-Fi on the desktop app's Phone page.".into()));
    }
    // A phone that refused this computer may take it again only when a
    // person sets it up again, or asks for it by address.
    let mut usable: Vec<Linked> = phones;
    if address.is_none() {
        usable.retain(|l| !l.refused);
        if usable.is_empty() {
            return Err(Failed::Silent(REFUSED.into()));
        }
    }

    for phone in &usable {
        if let Some(at) = address.or(phone.last) {
            match dial(links, phone, at, tell, stop) {
                Ok(session) => return Ok(session),
                Err(Failed::Answered(why)) => return Err(Failed::Answered(why)),
                Err(Failed::Silent(why)) => tracing::debug!(%why, "not at that address"),
            }
        }
        if stop() {
            return Err(Failed::Silent("stopped".into()));
        }
    }
    if let Some(address) = address {
        return Err(Failed::Silent(format!(
            "no phone set up on this computer answered at {address}. Open QuitLock on the phone and check the address it shows; the phone and this computer must be on the same network."
        )));
    }
    if search && let Some((i, at)) = search::find(&usable, stop) {
        return dial(links, &usable[i], at, tell, stop);
    }
    Err(Failed::Silent("the phone did not answer. Open QuitLock on it, and check that it is on the same network as this computer.".into()))
}

const REFUSED: &str = "the phone no longer accepts this computer over Wi-Fi: computers were forgotten on it, or the key that set this one up was removed. Connect with a cable and set up Wi-Fi again.";

/// One phone at one address. Waits while it is locked.
fn dial(
    links: &Links,
    phone: &Linked,
    at: SocketAddrV4,
    tell: &mut dyn FnMut(Waiting),
    stop: &dyn Fn() -> bool,
) -> Result<Session<Stream>, Failed> {
    let mut locked_since: Option<Instant> = None;
    loop {
        let why = match start(phone, at)? {
            Ok(session) => {
                if let Err(e) = links.reached(&phone.device_id, at) {
                    tracing::warn!(error = %e, "could not save where the phone was");
                }
                return Ok(session);
            }
            Err(why) => why,
        };
        match why {
            session::Error::Ended(reason) if reason == "locked" => {
                tell(Waiting::Unlock);
                if locked_since.get_or_insert_with(Instant::now).elapsed() > UNLOCK_WAIT {
                    return Err(Failed::Answered(session::Error::Ended(reason).to_string()));
                }
            }
            session::Error::Ended(reason) if reason == "not_linked" => {
                tracing::warn!("the phone does not accept this computer over Wi-Fi");
                if let Err(e) = links.mark_refused(&phone.device_id) {
                    tracing::warn!(error = %e, "could not save that");
                }
                return Err(Failed::Answered(REFUSED.into()));
            }
            other => return Err(Failed::Answered(other.to_string())),
        }
        if stop() {
            return Err(Failed::Answered("stopped".into()));
        }
        std::thread::sleep(POLL);
    }
}

/// Connect, prove both sides, and read the hello. The outer error is one
/// that trying again does not help.
fn start(
    phone: &Linked,
    at: SocketAddrV4,
) -> Result<Result<Session<Stream>, session::Error>, Failed> {
    let silent = |e: std::io::Error| Failed::Silent(e.to_string());
    let tcp = TcpStream::connect_timeout(&SocketAddr::V4(at), DIAL).map_err(silent)?;
    tcp.set_nodelay(true).map_err(silent)?;
    tcp.set_read_timeout(Some(HANDSHAKE)).map_err(silent)?;
    tcp.set_write_timeout(Some(IO_TIMEOUT)).map_err(silent)?;
    let mut another_key = false;
    let stream = noise::connect(tcp, &phone.link, &phone.device_id, &phone.cert, |key| {
        another_key = key != &phone.phone_key;
        match another_key {
            true => Err("another key".into()),
            false => Ok(()),
        }
    });
    let stream = match stream {
        Ok(stream) => stream,
        // It knows the phone's device ID, but does not hold its key.
        Err(_) if another_key => {
            tracing::warn!("what answered for the phone has another key; nothing was sent");
            return Err(Failed::Answered("a device on this network answered as your phone, but with another key, so nothing was sent to it. If you changed something on the phone, connect it with a cable once, then try again.".into()));
        }
        // Something else has the address now, or it is another phone.
        Err(e) => return Err(Failed::Silent(e.to_string())),
    };
    stream
        .get_ref()
        .set_read_timeout(Some(IO_TIMEOUT))
        .map_err(silent)?;
    Ok(Session::start(Stream::Wifi(Box::new(stream))))
}

#[cfg(test)]
#[path = "dial_tests.rs"]
mod connecting;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_may_leave_out_the_port() {
        let parsed = |t| parse_address(t).unwrap().to_string();
        assert_eq!(parsed(" 192.168.1.20 "), "192.168.1.20:45617");
        assert_eq!(parsed("10.0.0.4:5000"), "10.0.0.4:5000");
    }

    #[test]
    fn an_address_that_is_not_local_is_refused() {
        for text in ["8.8.8.8", "quitlock.org", "", "100.64.0.1", "::1"] {
            assert!(parse_address(text).is_err(), "{text}");
        }
    }
}
