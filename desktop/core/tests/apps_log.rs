//! What the log says of the phone's apps: how many, never which
//! (docs/src/design/invariants.md, "No monitoring"). In a program of its own:
//! `tracing` remembers across threads whether anyone listens to a line, so
//! tests running beside this one could hide some.

use std::io::{self, Cursor, Read, Write};
use std::sync::{Arc, Mutex};

use quitlock_core::apps;
use quitlock_core::session::{FrameType, PROTOCOL_VERSION, Session};

/// A phone whose answers are ready, and that ignores what it is sent.
struct Phone(Cursor<Vec<u8>>);

impl Read for Phone {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.0.read(into)
    }
}

impl Write for Phone {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Lines of the log, kept to look at.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// One frame as the phone sends it (docs/src/protocol/sessions.md, "Frames").
fn frame(kind: FrameType, body: &str) -> Vec<u8> {
    let length = (body.len() as u32).to_be_bytes();
    [&[kind as u8][..], &length, body.as_bytes()].concat()
}

#[test]
fn the_log_holds_how_many_apps_and_never_which() {
    let hello = format!(
        r#"{{"app_version":"1.0.0","apps":true,"build":"dev","device_id":"00","last_seq":0,"mode":"solo","protocol":{PROTOCOL_VERSION},"state":"armed"}}"#
    );
    let listed = r#"{"apps":[{"package":"com.example.notes","source":"Play Store"},{"package":"org.mozilla.firefox","title":"Firefox","why":"browser"}]}"#;
    let icons = r#"{"icons":[{"package":"org.mozilla.firefox","png":"0102"}]}"#;
    let mut answers = frame(FrameType::Hello, &hello);
    for body in [listed, icons, "{}"] {
        answers.extend(frame(FrameType::Response, body));
    }

    let lines = Lines::default();
    let writer = lines.clone();
    let log = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::with_default(log, || {
        let mut session = Session::start(Phone(Cursor::new(answers))).unwrap();
        assert_eq!(apps::fetch(&mut session).unwrap().len(), 2);
        let asked = ["org.mozilla.firefox".to_string()];
        assert_eq!(apps::icons(&mut session, &asked).unwrap().len(), 1);
        assert!(apps::fetch(&mut session).is_err(), "no list");
    });

    let written = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    assert!(written.contains("apps=2"), "{written}");
    for word in ["irefox", "example", "Play Store"] {
        assert!(!written.contains(word), "{word} is in the log: {written}");
    }
}
