//! Finding the phone on the local network (docs/src/protocol/wifi.md,
//! "Finding the phone"): probes to the broadcast address of each network
//! this computer is on, which only a phone set up here answers.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

use if_addrs::IfAddr;

use super::PORT;
use super::links::Linked;
use super::probe::{self, NONCE_LEN};

/// How long a search takes when nothing answers.
const SEARCH: Duration = Duration::from_secs(3);
/// How often the probes are sent again: a broadcast is easily lost on Wi-Fi.
const AGAIN: Duration = Duration::from_millis(500);

/// A socket on one of this computer's networks, and where probes go from it.
struct Network {
    socket: UdpSocket,
    to: Vec<SocketAddrV4>,
}

/// The first of `phones` to answer, by its place in the list, and where.
pub(super) fn find(phones: &[Linked], stop: &dyn Fn() -> bool) -> Option<(usize, SocketAddrV4)> {
    let networks = networks();
    tracing::debug!(
        networks = networks.len(),
        phones = phones.len(),
        "searching the local network"
    );
    find_on(&networks, phones, SEARCH, stop)
}

/// Every network with private addresses this computer is on. One that cannot
/// be used (a virtual adapter, say) is left out.
fn networks() -> Vec<Network> {
    let interfaces = if_addrs::get_if_addrs().unwrap_or_else(|e| {
        tracing::warn!(error = %e, "could not list this computer's networks");
        Vec::new()
    });
    interfaces
        .into_iter()
        .filter_map(|i| match i.addr {
            IfAddr::V4(v4) if v4.ip.is_private() => Some((v4.ip, v4.broadcast?)),
            _ => None,
        })
        .filter_map(|(ip, broadcast)| {
            // Bound to its own address, so the probe leaves by that network.
            let socket = UdpSocket::bind((ip, 0)).ok()?;
            socket.set_broadcast(true).ok()?;
            socket.set_nonblocking(true).ok()?;
            let to = [broadcast, Ipv4Addr::BROADCAST].map(|a| SocketAddrV4::new(a, PORT));
            Some(Network {
                socket,
                to: to.to_vec(),
            })
        })
        .collect()
}

fn find_on(
    networks: &[Network],
    phones: &[Linked],
    limit: Duration,
    stop: &dyn Fn() -> bool,
) -> Option<(usize, SocketAddrV4)> {
    if networks.is_empty() || phones.is_empty() {
        return None;
    }
    let started = Instant::now();
    let mut sent_at: Option<Instant> = None;
    let mut sent: Vec<(usize, [u8; NONCE_LEN])> = Vec::new();
    while started.elapsed() < limit && !stop() {
        if sent_at.is_none_or(|at| at.elapsed() >= AGAIN) {
            sent_at = Some(Instant::now());
            for (i, phone) in phones.iter().enumerate() {
                // New each time: the phone answers a nonce only once, and
                // that one answer may be what was lost.
                let mut nonce = [0u8; NONCE_LEN];
                getrandom::fill(&mut nonce).ok()?;
                sent.push((i, nonce));
                let probe = probe::probe(&phone.device_id, &nonce);
                for network in networks {
                    for to in &network.to {
                        // One network may refuse; the others may still work.
                        let _ = network.socket.send_to(&probe, to);
                    }
                }
            }
        }
        for network in networks {
            let mut reply = [0u8; probe::REPLY_LEN + 1];
            while let Ok((n, from)) = network.socket.recv_from(&mut reply) {
                let SocketAddr::V4(from) = from else { continue };
                let answered = sent.iter().find_map(|(i, nonce)| {
                    let port = probe::read_reply(&phones[*i].device_id, nonce, &reply[..n])?;
                    Some((*i, SocketAddrV4::new(*from.ip(), port)))
                });
                if answered.is_some() {
                    return answered;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wifi::noise::Keypair;

    fn phone(id: u8) -> Linked {
        Linked {
            device_id: [id; 16],
            phone_key: [0; 32],
            link: Keypair::from_private([1; 32]),
            cert: Vec::new(),
            last: None,
            refused: false,
        }
    }

    /// This computer's side and a phone's, both on the loopback.
    fn pair() -> (Vec<Network>, UdpSocket) {
        let there = UdpSocket::bind("127.0.0.1:0").unwrap();
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let SocketAddr::V4(to) = there.local_addr().unwrap() else {
            unreachable!()
        };
        (
            vec![Network {
                socket,
                to: vec![to],
            }],
            there,
        )
    }

    #[test]
    fn the_phone_that_answers_is_found_with_its_port() {
        let (networks, there) = pair();
        let answering = std::thread::spawn(move || {
            let mut probe = [0u8; 64];
            loop {
                let (n, from) = there.recv_from(&mut probe).unwrap();
                // Noise from the network first: ignored.
                there.send_to(b"hello", from).unwrap();
                if let Some(reply) = probe::answer(&[2; 16], &probe[..n], 5000) {
                    there.send_to(&reply, from).unwrap();
                    return;
                }
            }
        });
        let limit = Duration::from_secs(5);
        let found = find_on(&networks, &[phone(1), phone(2)], limit, &|| false);
        answering.join().unwrap();
        assert_eq!(found, Some((1, "127.0.0.1:5000".parse().unwrap())));
    }

    #[test]
    fn a_lost_answer_is_made_up_for_by_the_next_probe() {
        let (networks, there) = pair();
        let answering = std::thread::spawn(move || {
            let mut nonces = Vec::new();
            let mut probe = [0u8; 64];
            for _ in 0..2 {
                let (n, from) = there.recv_from(&mut probe).unwrap();
                nonces.push(probe[4..20].to_vec());
                if nonces.len() == 2 {
                    let reply = probe::answer(&[1; 16], &probe[..n], 5000).unwrap();
                    there.send_to(&reply, from).unwrap();
                }
            }
            nonces
        });
        let limit = Duration::from_secs(5);
        assert!(find_on(&networks, &[phone(1)], limit, &|| false).is_some());
        let nonces = answering.join().unwrap();
        assert_ne!(nonces[0], nonces[1], "a phone answers each nonce once");
    }

    #[test]
    fn silence_ends_the_search_and_so_does_stopping() {
        let (networks, _there) = pair();
        let short = Duration::from_millis(100);
        assert_eq!(find_on(&networks, &[phone(1)], short, &|| false), None);
        let started = Instant::now();
        assert_eq!(find_on(&networks, &[phone(1)], SEARCH, &|| true), None);
        assert!(started.elapsed() < Duration::from_secs(1));
    }
}
