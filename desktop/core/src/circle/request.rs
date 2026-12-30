//! What a phone sends a server (docs/src/protocol/group-server.md, "Requests").

use super::fields::{blob, bytes, list, number, object, text, texts};
use super::overview::{Device, Overview};
use crate::bundle::DEVICE_ID_LEN;
use crate::cjson::Value;

/// One request, inside a [`super::SignedMessage`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The name of the server it is for.
    pub server: String,
    pub device_id: [u8; DEVICE_ID_LEN],
    /// Rises with each request, so a message cannot be used again.
    pub seq: u64,
    pub ask: Ask,
}

impl Request {
    /// The request in `payload`, or None if it is not one this version reads.
    pub fn parse(payload: &[u8]) -> Option<Request> {
        let root = Value::parse(payload).ok()?;
        if number(&root, "v")? != super::VERSION {
            return None;
        }
        let body = object(&root, "body")?;
        let ask = match text(&root, "op")? {
            "join" => Ask::Join {
                alias: text(body, "alias")?.into(),
                device: Device::parse(object(body, "device")?),
            },
            "sync" => Ask::Sync(Box::new(Sync::parse(body)?)),
            "send_log" => Ask::SendLog(texts(body, "lines")),
            "sign_in_code" => Ask::SignInCode,
            "leave" => Ask::Leave,
            _ => return None,
        };
        Some(Request {
            server: text(&root, "server")?.into(),
            device_id: bytes(&root, "device_id")?,
            seq: number(&root, "seq")?,
            ask,
        })
    }
}

/// What a phone asks of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// Let this phone into the group. The alias is what the group will call
    /// it, and its name for signing in.
    Join { alias: String, device: Device },
    /// Here is how the phone is; what is new?
    Sync(Box<Sync>),
    /// The app log, sent because the member chose to, a line at a time.
    SendLog(Vec<String>),
    /// A one-time code to set a web password with: the first one, or after
    /// forgetting it.
    SignInCode,
    /// Leave the group. The server deletes what it holds of this phone.
    Leave,
}

impl Ask {
    pub fn op(&self) -> &'static str {
        match self {
            Ask::Join { .. } => "join",
            Ask::Sync(_) => "sync",
            Ask::SendLog(_) => "send_log",
            Ask::SignInCode => "sign_in_code",
            Ask::Leave => "leave",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sync {
    pub overview: Overview,
    /// New history lines, exactly as the phone stored them, so their chain
    /// can be checked.
    pub history: Vec<String>,
    /// The envelope of the change waiting on the phone, for leaders to sign.
    pub waiting: Option<Vec<u8>>,
    pub answers: Vec<Answer>,
    /// The phone's clock, Unix milliseconds.
    pub now: u64,
}

impl Sync {
    fn parse(body: &Value) -> Option<Sync> {
        Some(Sync {
            overview: Overview::parse(object(body, "overview")?)?,
            history: texts(body, "history"),
            waiting: blob(body, "waiting"),
            // One answer that cannot be read spoils the message: leaving it
            // out would lose what the holder decided.
            answers: list(body, "answers")
                .iter()
                .map(Answer::parse)
                .collect::<Option<_>>()?,
            now: number(body, "now")?,
        })
    }
}

/// What the holder did with something the group sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub item: String,
    pub step: Step,
    /// What followed (`immediate`, `delayed` or `waiting`), or QuitLock's
    /// result code.
    pub code: String,
}

impl Answer {
    fn parse(value: &Value) -> Option<Answer> {
        Some(Answer {
            item: text(value, "item")?.into(),
            step: Step::parse(text(value, "step")?)?,
            code: text(value, "code").unwrap_or_default().into(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Accepted,
    Declined,
    /// The phone could not use it.
    Failed,
}

impl Step {
    pub fn parse(wire: &str) -> Option<Step> {
        [Step::Accepted, Step::Declined, Step::Failed]
            .into_iter()
            .find(|step| step.as_str() == wire)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Step::Accepted => "accepted",
            Step::Declined => "declined",
            Step::Failed => "failed",
        }
    }
}
