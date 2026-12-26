//! A canned phone for tests of what goes over a connection, with no phone
//! or adb: it listens on the loopback, answers from a script in order, and
//! keeps every frame it is sent. Test builds only.

use std::io::{Read, Write};
use std::net::{SocketAddr, SocketAddrV4, TcpListener, TcpStream};
use std::thread::{self, JoinHandle};

use crate::link::Link;
use crate::session::{FrameType, Hello, Session, write_frame};
use crate::wifi::linkcert;
use crate::wifi::noise::{self, Keypair};

/// A frame the computer sent: its type byte and body.
pub(crate) type Sent = (u8, Vec<u8>);

/// Connect to a phone that answers with `replies` (the hello first), in
/// order. Join the handle, after dropping or finishing the link, for the
/// frames it was sent.
pub(crate) fn connect(replies: &[(FrameType, String)]) -> (Link, JoinHandle<Vec<Sent>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let mut script = Vec::new();
    for (frame_type, body) in replies {
        write_frame(&mut script, *frame_type, body.as_bytes()).unwrap();
    }
    let phone = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        // Small enough to sit in the socket's buffer until read.
        stream.write_all(&script).unwrap();
        frames_from(&mut stream)
    });
    let link = Link::over_tcp(TcpStream::connect(address).unwrap()).unwrap();
    (link, phone)
}

/// Every frame until the computer says goodbye or hangs up.
fn frames_from(stream: &mut impl Read) -> Vec<Sent> {
    let mut frames = Vec::new();
    loop {
        let mut header = [0u8; 5];
        if stream.read_exact(&mut header).is_err() || header[0] == FrameType::Bye as u8 {
            return frames;
        }
        let len = u32::from_be_bytes(header[1..5].try_into().unwrap()) as usize;
        let mut body = vec![0u8; len];
        if stream.read_exact(&mut body).is_err() {
            return frames;
        }
        frames.push((header[0], body));
    }
}

/// The hello of an enrolled, unarmed phone in solo mode.
pub(crate) fn hello(device_id: &str) -> String {
    format!(
        r#"{{"app_version":"1.0.0","build":"dev","device_id":"{device_id}","last_seq":0,"mode":"solo","protocol":{},"state":"unarmed"}}"#,
        crate::session::PROTOCOL_VERSION
    )
}

/// The same hello, as the desktop programs read it.
pub(crate) fn parsed_hello() -> Hello {
    let mut bytes = Vec::new();
    write_frame(
        &mut bytes,
        FrameType::Hello,
        hello(&"ab".repeat(16)).as_bytes(),
    )
    .unwrap();
    Session::start(std::io::Cursor::new(bytes)).unwrap().hello
}

/// What a phone on Wi-Fi knows, for [`on_wifi`].
pub(crate) struct WifiPhone {
    pub key: Keypair,
    pub device_id: [u8; 16],
    pub enrolled: Vec<[u8; 32]>,
    pub now_ms: u64,
    pub forget_ms: Option<u64>,
}

/// A phone listening on the loopback as over Wi-Fi: one connection for each
/// script, with the real handshake and certificate check. A computer it does
/// not take gets `not_linked` in place of its script. Join the handle for
/// the frames of each connection; one whose handshake failed has none.
pub(crate) fn on_wifi(
    phone: WifiPhone,
    scripts: Vec<Vec<(FrameType, String)>>,
) -> (SocketAddrV4, JoinHandle<Vec<Vec<Sent>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let SocketAddr::V4(address) = listener.local_addr().unwrap() else {
        unreachable!()
    };
    let serve = move || {
        let one = |script: Vec<(FrameType, String)>| {
            let (tcp, _) = listener.accept().unwrap();
            let Ok(mut accepted) = noise::accept(tcp, &phone.key, &phone.device_id) else {
                return Vec::new();
            };
            let checks = linkcert::Phone {
                device_id: phone.device_id,
                enrolled: &phone.enrolled,
                now_ms: phone.now_ms,
                forget_ms: phone.forget_ms,
            };
            let stream = &mut accepted.stream;
            if linkcert::check(&accepted.cert, &accepted.remote_static, &checks).is_err() {
                write_frame(stream, FrameType::Bye, br#"{"reason":"not_linked"}"#).unwrap();
                return Vec::new();
            }
            for (frame_type, body) in script {
                write_frame(stream, frame_type, body.as_bytes()).unwrap();
            }
            frames_from(stream)
        };
        scripts.into_iter().map(one).collect()
    };
    (address, thread::spawn(serve))
}
