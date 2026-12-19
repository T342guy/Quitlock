//! The Wi-Fi link's handshake and encrypted stream (docs/src/protocol/wifi.md,
//! "Handshake" and "After the handshake"), on the `snow` crate: Noise XX,
//! with the computer as initiator. After it, the same frames as over USB
//! travel in Noise transport messages, so [`crate::session::Session`] runs
//! over a [`NoiseStream`] unchanged.

use std::io::{self, Read, Write};

use curve25519_dalek::montgomery::MontgomeryPoint;

use crate::Error;
use crate::bundle::DEVICE_ID_LEN;

pub const PATTERN: &str = "Noise_XX_25519_ChaChaPoly_SHA256";
/// Before the device ID in the prologue, so a handshake meant for another
/// phone, or for anything else that speaks Noise, fails.
pub const PROLOGUE_PREFIX: &[u8] = b"QuitLock wifi 1";
/// A Noise message is at most this long, its 16-byte tag included.
const MAX_MESSAGE: usize = 65535;
const TAG_LEN: usize = 16;
const MAX_PLAINTEXT: usize = MAX_MESSAGE - TAG_LEN;

/// The prologue both sides mix into the handshake.
pub fn prologue(device_id: &[u8; DEVICE_ID_LEN]) -> Vec<u8> {
    [PROLOGUE_PREFIX, device_id.as_slice()].concat()
}

/// An X25519 key pair: a computer's link key, or a phone's static key.
#[derive(Clone)]
pub struct Keypair {
    pub private: [u8; 32],
    pub public: [u8; 32],
}

impl Keypair {
    /// A new random key pair.
    pub fn generate() -> Result<Keypair, Error> {
        let mut private = [0u8; 32];
        getrandom::fill(&mut private).map_err(|_| "could not get random bytes")?;
        Ok(Keypair::from_private(private))
    }

    pub fn from_private(private: [u8; 32]) -> Keypair {
        Keypair {
            public: MontgomeryPoint::mul_base_clamped(private).to_bytes(),
            private,
        }
    }
}

fn params() -> snow::params::NoiseParams {
    PATTERN.parse().expect("the pattern name is valid")
}

fn noise_error(e: snow::Error) -> Error {
    format!("the Wi-Fi connection's handshake failed ({e})").into()
}

/// The computer's side: run the handshake over `stream` as `local`, for the
/// phone with `device_id`. `check_phone` sees the phone's static key once
/// message 2 has proven it, and may refuse it before anything of the
/// computer's is sent. Message 3 carries `cert`, the link certificate.
pub fn connect<S: Read + Write>(
    mut stream: S,
    local: &Keypair,
    device_id: &[u8; DEVICE_ID_LEN],
    cert: &[u8],
    check_phone: impl FnOnce(&[u8; 32]) -> Result<(), Error>,
) -> Result<NoiseStream<S>, Error> {
    let prologue = prologue(device_id);
    let mut state = snow::Builder::new(params())
        .local_private_key(&local.private)
        .and_then(|b| b.prologue(&prologue))
        .and_then(|b| b.build_initiator())
        .map_err(noise_error)?;
    let mut buf = vec![0u8; MAX_MESSAGE];
    let n = state.write_message(&[], &mut buf).map_err(noise_error)?;
    send(&mut stream, &buf[..n])?;
    let message = receive(&mut stream)?;
    state
        .read_message(&message, &mut buf)
        .map_err(noise_error)?;
    let phone = remote_static(state.get_remote_static())?;
    check_phone(&phone)?;
    let n = state.write_message(cert, &mut buf).map_err(noise_error)?;
    send(&mut stream, &buf[..n])?;
    let transport = state.into_transport_mode().map_err(noise_error)?;
    Ok(NoiseStream::new(stream, transport))
}

/// What the phone learns from a handshake: the computer's link certificate
/// and the static key it proved it holds.
pub struct Accepted<S> {
    pub stream: NoiseStream<S>,
    pub cert: Vec<u8>,
    pub remote_static: [u8; 32],
}

/// The phone's side, for the tests and the fake phone; the phone has its own.
pub fn accept<S: Read + Write>(
    mut stream: S,
    local: &Keypair,
    device_id: &[u8; DEVICE_ID_LEN],
) -> Result<Accepted<S>, Error> {
    let prologue = prologue(device_id);
    let mut state = snow::Builder::new(params())
        .local_private_key(&local.private)
        .and_then(|b| b.prologue(&prologue))
        .and_then(|b| b.build_responder())
        .map_err(noise_error)?;
    let mut buf = vec![0u8; MAX_MESSAGE];
    let message = receive(&mut stream)?;
    state
        .read_message(&message, &mut buf)
        .map_err(noise_error)?;
    let n = state.write_message(&[], &mut buf).map_err(noise_error)?;
    send(&mut stream, &buf[..n])?;
    let message = receive(&mut stream)?;
    let n = state
        .read_message(&message, &mut buf)
        .map_err(noise_error)?;
    let cert = buf[..n].to_vec();
    let remote_static = remote_static(state.get_remote_static())?;
    let transport = state.into_transport_mode().map_err(noise_error)?;
    Ok(Accepted {
        stream: NoiseStream::new(stream, transport),
        cert,
        remote_static,
    })
}

fn remote_static(key: Option<&[u8]>) -> Result<[u8; 32], Error> {
    key.and_then(|k| k.try_into().ok())
        .ok_or_else(|| "the Wi-Fi connection's handshake ended without the other side's key".into())
}

/// One message on the wire: its length in two bytes, big-endian, then the message.
fn send(stream: &mut impl Write, message: &[u8]) -> io::Result<()> {
    let len = u16::try_from(message.len()).map_err(|_| io::Error::other("message too long"))?;
    stream.write_all(&len.to_be_bytes())?;
    stream.write_all(message)?;
    stream.flush()
}

fn receive(stream: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut len = [0u8; 2];
    stream.read_exact(&mut len)?;
    let mut message = vec![0u8; u16::from_be_bytes(len) as usize];
    stream.read_exact(&mut message)?;
    Ok(message)
}

/// The byte stream of frames, in Noise transport messages. Writes are
/// gathered until `flush`, which the session calls after every frame, so a
/// frame usually travels as one message.
pub struct NoiseStream<S> {
    inner: S,
    transport: snow::TransportState,
    /// Received plaintext not yet read, from `read_at` on.
    received: Vec<u8>,
    read_at: usize,
    pending: Vec<u8>,
}

impl<S: Read + Write> NoiseStream<S> {
    fn new(inner: S, transport: snow::TransportState) -> NoiseStream<S> {
        NoiseStream {
            inner,
            transport,
            received: Vec::new(),
            read_at: 0,
            pending: Vec::new(),
        }
    }

    /// The stream underneath, for its timeouts and for shutting it down.
    pub fn get_ref(&self) -> &S {
        &self.inner
    }

    fn send_pending(&mut self) -> io::Result<()> {
        let mut message = vec![0u8; MAX_MESSAGE];
        for chunk in self.pending.chunks(MAX_PLAINTEXT) {
            let n = self
                .transport
                .write_message(chunk, &mut message)
                .map_err(|e| io::Error::other(format!("could not encrypt: {e}")))?;
            send(&mut self.inner, &message[..n])?;
        }
        self.pending.clear();
        Ok(())
    }
}

impl<S: Read + Write> Read for NoiseStream<S> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.read_at == self.received.len() {
            let message = receive(&mut self.inner)?;
            let mut plain = vec![0u8; message.len()];
            let n = self
                .transport
                .read_message(&message, &mut plain)
                .map_err(|_| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        "a Wi-Fi message did not decrypt",
                    )
                })?;
            plain.truncate(n);
            self.received = plain;
            self.read_at = 0;
        }
        let n = out.len().min(self.received.len() - self.read_at);
        out[..n].copy_from_slice(&self.received[self.read_at..self.read_at + n]);
        self.read_at += n;
        Ok(n)
    }
}

impl<S: Read + Write> Write for NoiseStream<S> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(data);
        if self.pending.len() >= MAX_PLAINTEXT {
            self.send_pending()?;
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.send_pending()?;
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};

    const ID: [u8; DEVICE_ID_LEN] = [4; DEVICE_ID_LEN];

    /// A phone on a loopback port that accepts one handshake as `phone_id`,
    /// reads `expect` bytes, sends them back and returns the certificate.
    fn phone(
        phone_key: Keypair,
        phone_id: [u8; DEVICE_ID_LEN],
        expect: usize,
    ) -> (u16, std::thread::JoinHandle<Result<Vec<u8>, String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (tcp, _) = listener.accept().map_err(|e| e.to_string())?;
            let mut accepted = accept(tcp, &phone_key, &phone_id).map_err(|e| e.to_string())?;
            let mut data = vec![0u8; expect];
            accepted
                .stream
                .read_exact(&mut data)
                .map_err(|e| e.to_string())?;
            accepted
                .stream
                .write_all(&data)
                .map_err(|e| e.to_string())?;
            accepted.stream.flush().map_err(|e| e.to_string())?;
            Ok(accepted.cert)
        });
        (port, handle)
    }

    #[test]
    fn data_larger_than_a_message_crosses_both_ways() {
        let phone_key = Keypair::from_private([1; 32]);
        let expected_phone = phone_key.public;
        let data: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let (port, handle) = phone(phone_key, ID, data.len());
        let tcp = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let computer = Keypair::from_private([2; 32]);
        let mut stream = connect(tcp, &computer, &ID, b"the certificate", |seen| {
            assert_eq!(*seen, expected_phone);
            Ok(())
        })
        .unwrap();
        stream.write_all(&data).unwrap();
        stream.flush().unwrap();
        let mut back = vec![0u8; data.len()];
        stream.read_exact(&mut back).unwrap();
        assert_eq!(back, data);
        assert_eq!(handle.join().unwrap().unwrap(), b"the certificate");
    }

    #[test]
    fn a_phone_with_another_device_id_fails_the_handshake() {
        let (port, handle) = phone(Keypair::from_private([1; 32]), [9; DEVICE_ID_LEN], 1);
        let tcp = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let result = connect(tcp, &Keypair::from_private([2; 32]), &ID, b"cert", |_| {
            Ok(())
        });
        assert!(result.is_err());
        assert!(handle.join().unwrap().is_err());
    }

    #[test]
    fn a_refused_phone_never_sees_the_certificate() {
        let (port, handle) = phone(Keypair::from_private([1; 32]), ID, 1);
        let tcp = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let result = connect(tcp, &Keypair::from_private([2; 32]), &ID, b"cert", |_| {
            Err("not the phone this computer knows".into())
        });
        assert!(result.is_err());
        // The phone was left waiting for message 3, which never came.
        assert!(handle.join().unwrap().is_err());
    }
}
