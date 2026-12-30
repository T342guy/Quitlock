//! The CLI side of a connection to the app (docs/src/protocol/sessions.md).
//!
//! Nothing received here is trusted for security. The hello is used for
//! display and to address new bundles; the phone checks every bundle itself.

use std::fmt;
use std::io::{Read, Write};

use crate::cjson::Value;

pub const PROTOCOL_VERSION: u64 = 2;
pub const MAX_FRAME: usize = 1 << 20;
const APK_CHUNK: usize = 64 * 1024;
/// Far more than a phone keeps (5000), so a misbehaving phone cannot keep the CLI reading forever.
const MAX_LOG_LINES: usize = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameType {
    Hello = 0x01,
    Request = 0x02,
    Response = 0x03,
    Bundle = 0x04,
    ApkData = 0x05,
    ApkEnd = 0x06,
    Result = 0x07,
    Bye = 0x08,
}

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    /// The stream ended where a frame was expected.
    Closed,
    /// The phone ended the connection itself, saying why (a BYE frame).
    Ended(String),
    Protocol(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "connection to the phone failed: {e}"),
            Error::Closed => f.write_str("the phone closed the connection"),
            Error::Ended(reason) => f.write_str(&ended(reason)),
            Error::Protocol(what) => write!(f, "unexpected reply from the phone: {what}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Error {
        match e.kind() {
            std::io::ErrorKind::UnexpectedEof => Error::Closed,
            _ => Error::Io(e),
        }
    }
}

pub(crate) fn write_frame(
    out: &mut impl Write,
    frame_type: FrameType,
    body: &[u8],
) -> Result<(), Error> {
    if body.len() > MAX_FRAME {
        return Err(Error::Protocol(format!(
            "{frame_type:?} of {} bytes is more than a frame can carry ({MAX_FRAME} bytes)",
            body.len()
        )));
    }
    let mut frame = Vec::with_capacity(5 + body.len());
    frame.push(frame_type as u8);
    frame.extend_from_slice(&(body.len() as u32).to_be_bytes());
    frame.extend_from_slice(body);
    out.write_all(&frame)?;
    out.flush()?;
    Ok(())
}

/// Why the phone ended a connection, in plain words.
fn ended(reason: &str) -> String {
    match reason {
        "locked" => "the phone is locked: unlock it, then run this again".into(),
        "busy" => "the phone is already busy with other connections; try again in a moment".into(),
        "error" => "the app on the phone failed while answering; try again, and if it keeps happening, look at History on the phone".into(),
        other => format!("the phone ended the connection ({other})"),
    }
}

fn read_frame(input: &mut impl Read, expect: FrameType) -> Result<Vec<u8>, Error> {
    let mut header = [0u8; 5];
    input.read_exact(&mut header)?;
    if header[0] == FrameType::Bye as u8 {
        // The phone says why it ends the connection; a missing or odd reason still ends it.
        let len = (u32::from_be_bytes(header[1..5].try_into().unwrap()) as usize).min(4096);
        let mut body = vec![0u8; len];
        let reason = input
            .read_exact(&mut body)
            .ok()
            .and_then(|_| Value::parse(&body).ok())
            .and_then(|v| match v.get("reason") {
                Some(Value::String(r)) => Some(r.clone()),
                _ => None,
            })
            .unwrap_or_else(|| "no reason given".into());
        return Err(Error::Ended(reason));
    }
    if header[0] != expect as u8 {
        return Err(Error::Protocol(format!(
            "frame type {:#04x}, expected {expect:?}",
            header[0]
        )));
    }
    let len = u32::from_be_bytes(header[1..5].try_into().unwrap()) as usize;
    if len > MAX_FRAME {
        return Err(Error::Protocol("oversized frame".into()));
    }
    let mut body = vec![0u8; len];
    input.read_exact(&mut body)?;
    Ok(body)
}

fn text(value: &Value, key: &str) -> Result<String, Error> {
    match value.get(key) {
        Some(Value::String(s)) => Ok(s.clone()),
        _ => Err(Error::Protocol(format!("missing '{key}'"))),
    }
}

fn key_from_hex(text: &str) -> Option<[u8; 32]> {
    let mut key = [0; 32];
    hex::decode_to_slice(text, &mut key).ok()?;
    Some(key)
}

/// A list of strings, or empty when missing.
pub fn strings(value: &Value, key: &str) -> Vec<String> {
    match value.get(key) {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|v| match v {
                Value::String(s) => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn number(value: &Value, key: &str) -> Result<u64, Error> {
    match value.get(key) {
        Some(Value::Int(n)) => Ok(*n),
        _ => Err(Error::Protocol(format!("missing '{key}'"))),
    }
}

fn parse_json(body: &[u8]) -> Result<Value, Error> {
    Value::parse(body).map_err(|e| Error::Protocol(e.to_string()))
}

/// What the app says about itself when a connection opens. Unsigned; for display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    pub app_version: String,
    /// `release` or `dev`.
    pub build: String,
    /// Empty before enrolment.
    pub device_id: String,
    pub state: String,
    pub mode: String,
    pub last_seq: u64,
    /// The phone is waiting to pair a new key (a re-pair was started on it).
    /// Absent from apps before the re-pair existed, so false by default.
    pub pairing: bool,
    /// The phone is ready for a partner key (Add a partner, then Use a
    /// computer, was tapped on it). Missing in older apps, so false by default.
    pub partner_ready: bool,
    /// It answers `apps` and `app_icons` ([`crate::apps`]). An older app
    /// does not say so, and would end the connection if asked.
    pub apps: bool,
    /// The phone's static key on the Wi-Fi link (docs/src/protocol/wifi.md).
    /// An older app has no such link and does not send it.
    pub wifi_key: Option<[u8; 32]>,
}

/// The phone's answer to a bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleResult {
    /// `ok`, or a failure code from protocol section 5.
    pub code: String,
    /// `immediate`, `delayed` or `waiting`, when the code is `ok`.
    pub effect: Option<String>,
    pub deadline_ms: Option<u64>,
    /// With effect `waiting`: the roles still to approve (`owner`, `partner`).
    pub needs: Vec<String>,
}

impl BundleResult {
    pub fn accepted(&self) -> bool {
        self.code == "ok"
    }
}

/// Why the phone refused a bundle, in plain words.
pub fn explain(code: &str) -> &'static str {
    match code {
        "malformed" => "the phone could not read it as a QuitLock bundle",
        "unsupported_version" | "unsupported_type" => {
            "it was made for a different version of QuitLock"
        }
        "missing_signature" => "it carries no signature",
        "unknown_key" => "it is signed by a key this phone does not have enrolled",
        "bad_signature" => "a signature on it is not valid",
        "wrong_device" => "it was made for a different phone",
        "expired" => "it has expired; create it again",
        "stale_sequence" => {
            "it is not newer than the last change this phone accepted: something else was sent after it was made. Make it again (and, in partner mode, have it approved again)"
        }
        "sequence_in_future" => {
            "its date is more than a day ahead of the phone's clock; check this computer's clock"
        }
        "wrong_state" => "the phone is not in a state where this is possible",
        "not_permitted" => {
            "this is not allowed in the phone's current mode (a re-pair while armed cannot loosen the config)"
        }
        "insufficient_signatures" => {
            "it lacks a signature it must carry: a partner key being added signs itself, and an enrolment is signed by an owner key it lists"
        }
        "approval_pending" => {
            "another change is already waiting on the phone for approval. Approve it or cancel it on the phone first"
        }
        "config_changed" => {
            "the phone's config has changed since this bundle was made; make it again (and, in partner mode, have it approved again)"
        }
        "invalid_config" => "the config in it is not valid",
        "pending_action_exists" => {
            "another change is already counting down on the phone; cancel it or wait"
        }
        "apk_mismatch" => "the APK does not match the signed update; it was damaged on the way",
        "apk_rejected" => {
            "the phone will not install this APK: it is signed by someone else, is a different app, or is an older version"
        }
        _ => "the phone gave a reason this tool does not know; update the tool",
    }
}

pub struct Session<S: Read + Write> {
    stream: S,
    pub hello: Hello,
}

impl<S: Read + Write> Session<S> {
    /// Read the hello the app sends first.
    pub fn start(mut stream: S) -> Result<Session<S>, Error> {
        let value = parse_json(&read_frame(&mut stream, FrameType::Hello)?)?;
        let protocol = number(&value, "protocol")?;
        if protocol != PROTOCOL_VERSION {
            tracing::warn!(
                protocol,
                ours = PROTOCOL_VERSION,
                "the app speaks another protocol"
            );
            return Err(Error::Protocol(format!(
                "the app speaks session protocol {protocol}, this tool speaks {PROTOCOL_VERSION}; update whichever is older"
            )));
        }
        let hello = Hello {
            app_version: text(&value, "app_version")?,
            build: text(&value, "build")?,
            device_id: text(&value, "device_id")?,
            state: text(&value, "state")?,
            mode: text(&value, "mode")?,
            last_seq: number(&value, "last_seq")?,
            pairing: matches!(value.get("pairing"), Some(Value::Bool(true))),
            partner_ready: matches!(value.get("partner_ready"), Some(Value::Bool(true))),
            apps: matches!(value.get("apps"), Some(Value::Bool(true))),
            wifi_key: match value.get("wifi_key") {
                Some(Value::String(key)) => key_from_hex(key),
                _ => None,
            },
        };
        // Not the device ID: it tells phones apart, and a log may be shared.
        tracing::info!(
            app = %hello.app_version,
            build = %hello.build,
            state = %hello.state,
            mode = %hello.mode,
            pairing = hello.pairing,
            apps = hello.apps,
            wifi = hello.wifi_key.is_some(),
            "hello"
        );
        Ok(Session { stream, hello })
    }

    /// A read-only request: `status`, `config`, `log`, or those of [`crate::apps`].
    pub fn request(&mut self, op: &str) -> Result<Value, Error> {
        self.request_with(op, Vec::new())
    }

    /// A read-only request with arguments beside `op`.
    pub fn request_with(&mut self, op: &str, args: Vec<(&str, Value)>) -> Result<Value, Error> {
        let mut fields = vec![("op", Value::string(op))];
        fields.extend(args);
        let body = Value::object(fields)
            .encode()
            .map_err(|e| Error::Protocol(e.to_string()))?;
        let started = std::time::Instant::now();
        write_frame(&mut self.stream, FrameType::Request, &body)?;
        let answer = read_frame(&mut self.stream, FrameType::Response);
        let ms = started.elapsed().as_millis() as u64;
        match &answer {
            Ok(bytes) => tracing::debug!(op, bytes = bytes.len(), ms, "request answered"),
            Err(e) => tracing::warn!(op, ms, error = %e, "request failed"),
        }
        parse_json(&answer?)
    }

    /// The whole event log, page by page (docs/src/protocol/event-log.md), as
    /// the exact lines the phone stored. Unverified: see `eventlog::verify`.
    pub fn fetch_log(&mut self) -> Result<Vec<String>, Error> {
        self.fetch_log_from(0)
    }

    /// The entries numbered `from` and later.
    pub fn fetch_log_from(&mut self, from: u64) -> Result<Vec<String>, Error> {
        let mut lines = Vec::new();
        let mut from = from;
        loop {
            let page = self.request_with("log", vec![("from", Value::Int(from))])?;
            let Some(Value::Array(entries)) = page.get("entries") else {
                return Err(Error::Protocol("log without entries".into()));
            };
            for entry in entries {
                match entry {
                    Value::String(line) => lines.push(line.clone()),
                    _ => return Err(Error::Protocol("log entry is not a string".into())),
                }
            }
            match page.get("next") {
                Some(Value::Int(next)) if *next > from && !entries.is_empty() => from = *next,
                Some(_) => return Err(Error::Protocol("log page does not move forward".into())),
                None => return Ok(lines),
            }
            if lines.len() > MAX_LOG_LINES {
                return Err(Error::Protocol("log is longer than any phone keeps".into()));
            }
        }
    }

    /// Send a signed bundle; for an update, `apk` is the APK that goes with it.
    pub fn send_bundle(
        &mut self,
        bundle: &[u8],
        apk: Option<&[u8]>,
    ) -> Result<BundleResult, Error> {
        write_frame(&mut self.stream, FrameType::Bundle, bundle)?;
        if let Some(apk) = apk {
            for chunk in apk.chunks(APK_CHUNK) {
                write_frame(&mut self.stream, FrameType::ApkData, chunk)?;
            }
            write_frame(&mut self.stream, FrameType::ApkEnd, &[])?;
        }
        let value = parse_json(&read_frame(&mut self.stream, FrameType::Result)?)?;
        Ok(BundleResult {
            code: text(&value, "code")?,
            effect: text(&value, "effect").ok(),
            deadline_ms: number(&value, "deadline").ok(),
            needs: strings(&value, "needs"),
        })
    }

    /// Tell the app this connection is done.
    pub fn finish(mut self) {
        let _ = write_frame(&mut self.stream, FrameType::Bye, &[]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// A canned phone: replies are queued up front, requests are recorded.
    struct Fake {
        replies: Cursor<Vec<u8>>,
        sent: Vec<u8>,
    }

    impl Fake {
        fn new(frames: &[(FrameType, &str)]) -> Fake {
            let mut replies = Vec::new();
            for (frame_type, body) in frames {
                write_frame(&mut replies, *frame_type, body.as_bytes()).unwrap();
            }
            Fake {
                replies: Cursor::new(replies),
                sent: Vec::new(),
            }
        }
    }

    impl Read for Fake {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.replies.read(buf)
        }
    }

    impl Write for Fake {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.sent.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    const HELLO: &str = r#"{"app_version":"0.1.0","build":"dev","device_id":"","last_seq":0,"mode":"none","protocol":2,"state":"unarmed"}"#;

    #[test]
    fn reads_hello_and_talks() {
        let fake = Fake::new(&[
            (FrameType::Hello, HELLO),
            (FrameType::Response, r#"{"state":"unarmed"}"#),
            (
                FrameType::Result,
                r#"{"code":"ok","deadline":1800000000000,"effect":"delayed"}"#,
            ),
            (FrameType::Result, r#"{"code":"expired"}"#),
        ]);
        let mut session = Session::start(fake).unwrap();
        assert_eq!(session.hello.build, "dev");
        assert_eq!(session.hello.device_id, "");

        let status = session.request("status").unwrap();
        assert_eq!(status.get("state"), Some(&Value::string("unarmed")));

        let ok = session
            .send_bundle(b"bundle", Some(&[7u8; APK_CHUNK + 1]))
            .unwrap();
        assert!(ok.accepted());
        assert_eq!(ok.effect.as_deref(), Some("delayed"));
        assert_eq!(ok.deadline_ms, Some(1_800_000_000_000));

        let refused = session.send_bundle(b"bundle", None).unwrap();
        assert!(!refused.accepted());
        assert_eq!(refused.code, "expired");

        // What went out: request, bundle, two APK chunks, end, bundle.
        let sent = std::mem::take(&mut session.stream.sent);
        let mut types = Vec::new();
        let mut at = 0;
        while at < sent.len() {
            types.push(sent[at]);
            at += 5 + u32::from_be_bytes(sent[at + 1..at + 5].try_into().unwrap()) as usize;
        }
        assert_eq!(types, [0x02, 0x04, 0x05, 0x05, 0x06, 0x04]);
        assert!(sent.starts_with(b"\x02\x00\x00\x00\x0f{\"op\":\"status\"}"));
    }

    #[test]
    fn rejects_bad_openings() {
        assert!(matches!(Session::start(Fake::new(&[])), Err(Error::Closed)));
        assert!(matches!(
            Session::start(Fake::new(&[(FrameType::Result, "{}")])),
            Err(Error::Protocol(_))
        ));
        let newer = HELLO.replace(r#""protocol":2"#, r#""protocol":3"#);
        let Err(e) = Session::start(Fake::new(&[(FrameType::Hello, &newer)])) else {
            panic!("accepted protocol 3")
        };
        assert!(e.to_string().contains("update"));
        // Non-canonical JSON from the phone is refused too.
        assert!(Session::start(Fake::new(&[(FrameType::Hello, "{ }")])).is_err());
    }

    #[test]
    fn the_phone_saying_bye_is_reported_with_its_reason() {
        let Err(e) = Session::start(Fake::new(&[(FrameType::Bye, r#"{"reason":"locked"}"#)]))
        else {
            panic!("a refusal was taken for a hello")
        };
        assert!(matches!(&e, Error::Ended(r) if r == "locked"));
        assert!(e.to_string().contains("unlock"));

        let mut session = Session::start(Fake::new(&[
            (FrameType::Hello, HELLO),
            (FrameType::Bye, r#"{"reason":"error"}"#),
        ]))
        .unwrap();
        assert!(matches!(session.request("status"), Err(Error::Ended(r)) if r == "error"));

        let mut session = Session::start(Fake::new(&[
            (FrameType::Hello, HELLO),
            (FrameType::Bye, ""),
        ]))
        .unwrap();
        assert!(matches!(
            session.send_bundle(b"b", None),
            Err(Error::Ended(_))
        ));
    }

    #[test]
    fn a_session_that_ends_early_is_reported_as_closed() {
        let mut session = Session::start(Fake::new(&[(FrameType::Hello, HELLO)])).unwrap();
        assert!(matches!(session.request("status"), Err(Error::Closed)));
    }
}
