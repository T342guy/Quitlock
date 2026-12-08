//! Whether a DNS filter host answers DNS over TLS, checked from this
//! computer before the phone is asked to use it.
//!
//! The phone checks a host only when it switches to it: when arming, or when
//! a config change arrives. A host that does not answer then makes arming
//! fail, or leaves an armed phone with no working DNS. Android's check is a
//! TLS connection to port 853 with a certificate for the host name, then a
//! query; this does the same, so a typo is caught while it is still easy to
//! fix. A failure here can also be this computer's network (port 853
//! blocked), so callers warn rather than refuse.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

const PORT: u16 = 853;
const TIMEOUT: Duration = Duration::from_secs(6);
/// Asked for in the test query: any answer, even "no such name", will do.
const PROBE_NAME: &str = "example.com";

/// Ok when `host` answered a DNS query over TLS; otherwise why not, in plain words.
pub fn check(host: &str) -> Result<(), String> {
    let mut addresses: Vec<_> = (host, PORT)
        .to_socket_addrs()
        .map_err(|_| {
            "this name does not exist (check the spelling), or this computer is offline".to_string()
        })?
        .collect();
    if addresses.is_empty() {
        return Err("this name does not exist (check the spelling)".into());
    }
    // IPv4 first: many computers have no IPv6 route, and that error says nothing about the host.
    addresses.sort_by_key(|a| a.is_ipv6());
    let mut first = None;
    let tcp = addresses
        .iter()
        .find_map(|a| match TcpStream::connect_timeout(a, TIMEOUT) {
            Ok(s) => Some(s),
            Err(e) => {
                first.get_or_insert(e);
                None
            }
        })
        .ok_or_else(|| {
            format!(
                "nothing answers DNS over TLS (port {PORT}) there: {}",
                first.map(|e| e.to_string()).unwrap_or_default()
            )
        })?;
    tcp.set_read_timeout(Some(TIMEOUT))
        .map_err(|e| e.to_string())?;
    tcp.set_write_timeout(Some(TIMEOUT))
        .map_err(|e| e.to_string())?;

    let provider = tls_provider();
    let roots = rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from(host.to_string())
        .map_err(|_| "this is not a host name".to_string())?;
    let connection =
        rustls::ClientConnection::new(Arc::new(config), name).map_err(|e| e.to_string())?;
    let mut tls = rustls::StreamOwned::new(connection, tcp);

    let mut id = [0u8; 2];
    getrandom::fill(&mut id).map_err(|e| e.to_string())?;
    let message = query(id, PROBE_NAME);
    let mut framed = (message.len() as u16).to_be_bytes().to_vec();
    framed.extend_from_slice(&message);
    tls.write_all(&framed)
        .and_then(|_| tls.flush())
        .map_err(|e| format!("the secure connection failed: {e}"))?;

    let mut length = [0u8; 2];
    tls.read_exact(&mut length)
        .map_err(|e| format!("no answer to a DNS query: {e}"))?;
    let mut reply = vec![0u8; u16::from_be_bytes(length) as usize];
    tls.read_exact(&mut reply)
        .map_err(|e| format!("no answer to a DNS query: {e}"))?;
    if is_answer(&reply, id) {
        Ok(())
    } else {
        Err("it answered, but not with DNS".into())
    }
}

/// A standard query for the A record of `name`, with recursion desired.
fn query(id: [u8; 2], name: &str) -> Vec<u8> {
    let mut message = Vec::with_capacity(32);
    message.extend_from_slice(&id);
    message.extend_from_slice(&[0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0]);
    for label in name.split('.') {
        message.push(label.len() as u8);
        message.extend_from_slice(label.as_bytes());
    }
    message.extend_from_slice(&[0, 0, 1, 0, 1]);
    message
}

/// A response (QR set) to the query with this ID.
fn is_answer(reply: &[u8], id: [u8; 2]) -> bool {
    reply.len() >= 12 && reply[..2] == id && reply[2] & 0x80 != 0
}

/// The TLS crypto provider for both of the desktop's network uses, this
/// check and the GitHub download (github.rs): ring, which builds with nothing
/// but Rust on Windows and Linux (Cargo.toml).
///
/// rustls 0.23.48 deprecates ring's provider because it has no post-quantum
/// key exchange; aws-lc-rs has it but needs a C toolchain and CMake. What
/// these connections carry is short-lived (at most a GitHub token, which can
/// be revoked) or checked by other means (the downloaded APK against the
/// release certificate hash), so ring stays until the owner decides
/// otherwise (docs/src/dev/decisions.md, "ring or aws-lc-rs for the desktop's TLS (2026-12-07)").
#[allow(deprecated)]
pub(crate) fn tls_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_is_a_standard_a_query() {
        let q = query([0x12, 0x34], "example.com");
        assert_eq!(
            q,
            b"\x12\x34\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\x07example\x03com\x00\x00\x01\x00\x01"
        );
    }

    #[test]
    fn only_a_response_to_our_query_counts() {
        let mut reply = query([1, 2], "example.com");
        assert!(!is_answer(&reply, [1, 2]), "a query is not an answer");
        reply[2] |= 0x80;
        assert!(is_answer(&reply, [1, 2]));
        assert!(!is_answer(&reply, [9, 9]), "another query's answer");
        assert!(!is_answer(&reply[..5], [1, 2]), "too short");
    }

    #[test]
    fn a_name_that_does_not_exist_is_reported() {
        let e = check("does-not-exist.invalid").unwrap_err();
        assert!(e.contains("does not exist"), "{e}");
    }

    /// Needs the internet, so not run by default: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn the_default_host_answers() {
        check(crate::config::DEFAULT_DNS_HOST).unwrap();
    }
}
