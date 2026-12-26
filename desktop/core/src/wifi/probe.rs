//! Finding the phone (docs/src/protocol/wifi.md, "Finding the phone"): a
//! broadcast probe that only the phone with a given device ID answers, and
//! its reply. The device ID is not secret, so this keeps the phone quiet to
//! strangers on the network but proves nothing; the handshake does that.

use sha2::{Digest, Sha256};

use crate::bundle::DEVICE_ID_LEN;

pub const NONCE_LEN: usize = 16;
const TAG_LEN: usize = 16;
const PROBE_MAGIC: [u8; 4] = *b"QLP1";
const REPLY_MAGIC: [u8; 4] = *b"QLR1";
pub const PROBE_LEN: usize = 4 + NONCE_LEN + TAG_LEN;
pub const REPLY_LEN: usize = 4 + TAG_LEN + 2;

/// The probe for the phone with `device_id`, with a fresh random `nonce`.
pub fn probe(device_id: &[u8; DEVICE_ID_LEN], nonce: &[u8; NONCE_LEN]) -> [u8; PROBE_LEN] {
    let mut out = [0u8; PROBE_LEN];
    out[..4].copy_from_slice(&PROBE_MAGIC);
    out[4..4 + NONCE_LEN].copy_from_slice(nonce);
    out[4 + NONCE_LEN..].copy_from_slice(&tag(device_id, &[b"probe", nonce.as_slice()]));
    out
}

/// The phone's side: its reply, naming TCP `port`, if `probe` is a probe for
/// `device_id`. Used by the tests and the fake phone; the phone has its own.
pub fn answer(device_id: &[u8; DEVICE_ID_LEN], probe: &[u8], port: u16) -> Option<[u8; REPLY_LEN]> {
    if probe.len() != PROBE_LEN || probe[..4] != PROBE_MAGIC {
        return None;
    }
    let nonce = &probe[4..4 + NONCE_LEN];
    if !same(&probe[4 + NONCE_LEN..], &tag(device_id, &[b"probe", nonce])) {
        return None;
    }
    let mut out = [0u8; REPLY_LEN];
    out[..4].copy_from_slice(&REPLY_MAGIC);
    out[4..4 + TAG_LEN].copy_from_slice(&tag(device_id, &[b"reply", nonce, &port.to_be_bytes()]));
    out[4 + TAG_LEN..].copy_from_slice(&port.to_be_bytes());
    Some(out)
}

/// The TCP port in `reply`, if it is the answer of the phone with
/// `device_id` to the probe with `nonce`.
pub fn read_reply(
    device_id: &[u8; DEVICE_ID_LEN],
    nonce: &[u8; NONCE_LEN],
    reply: &[u8],
) -> Option<u16> {
    if reply.len() != REPLY_LEN || reply[..4] != REPLY_MAGIC {
        return None;
    }
    let port = &reply[4 + TAG_LEN..];
    let expected = tag(device_id, &[b"reply", nonce.as_slice(), port]);
    same(&reply[4..4 + TAG_LEN], &expected).then(|| u16::from_be_bytes([port[0], port[1]]))
}

/// The first 16 bytes of HMAC-SHA256, keyed by the device ID, over `parts` in turn.
fn tag(device_id: &[u8; DEVICE_ID_LEN], parts: &[&[u8]]) -> [u8; TAG_LEN] {
    let mut out = [0u8; TAG_LEN];
    out.copy_from_slice(&hmac_sha256(device_id, &parts.concat())[..TAG_LEN]);
    out
}

/// HMAC-SHA256 (RFC 2104), for a key shorter than SHA-256's block.
pub(crate) fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    assert!(key.len() <= BLOCK);
    let mut inner_pad = [0x36u8; BLOCK];
    let mut outer_pad = [0x5cu8; BLOCK];
    for (i, b) in key.iter().enumerate() {
        inner_pad[i] ^= b;
        outer_pad[i] ^= b;
    }
    let inner = Sha256::new()
        .chain_update(inner_pad)
        .chain_update(message)
        .finalize();
    Sha256::new()
        .chain_update(outer_pad)
        .chain_update(inner)
        .finalize()
        .into()
}

/// Equal, in a time that does not depend on where they differ.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: [u8; DEVICE_ID_LEN] = [7; DEVICE_ID_LEN];
    const NONCE: [u8; NONCE_LEN] = [9; NONCE_LEN];

    #[test]
    fn only_the_phone_with_the_device_id_answers() {
        let probe = probe(&ID, &NONCE);
        let reply = answer(&ID, &probe, 45617).unwrap();
        assert_eq!(read_reply(&ID, &NONCE, &reply), Some(45617));
        assert_eq!(answer(&[8; DEVICE_ID_LEN], &probe, 45617), None);
    }

    #[test]
    fn a_reply_for_another_probe_or_altered_is_ignored() {
        let reply = answer(&ID, &probe(&ID, &NONCE), 45617).unwrap();
        assert_eq!(read_reply(&ID, &[1; NONCE_LEN], &reply), None);
        let mut moved = reply;
        moved[REPLY_LEN - 1] ^= 1;
        assert_eq!(read_reply(&ID, &NONCE, &moved), None);
        assert_eq!(
            answer(&ID, &probe(&ID, &NONCE)[..PROBE_LEN - 1], 45617),
            None
        );
    }

    #[test]
    fn hmac_matches_rfc_4231_case_2() {
        let mac = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            hex::encode(mac),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }
}
