//! A canned phone for tests of what goes over a connection, with no phone
//! or adb: it listens on the loopback, answers from a script in order, and
//! keeps every frame it is sent. Test builds only.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread::{self, JoinHandle};

use crate::link::Link;
use crate::session::{FrameType, write_frame};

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
fn frames_from(stream: &mut TcpStream) -> Vec<Sent> {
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
