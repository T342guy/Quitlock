//! What a server answers a phone (docs/src/protocol/group-server.md, "Replies").

use super::fields::object_of;
use super::names::{self, Role};
use crate::cjson::{self, Value};

/// A leader as the phone shows them. The key is what counts; the rest is for
/// reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leader {
    pub id: String,
    pub nickname: String,
    pub title: String,
    pub role: Role,
    /// None until they have made their key.
    pub public_key: Option<[u8; 32]>,
}

impl Leader {
    pub fn full_name(&self) -> String {
        names::full(&self.nickname, &self.title, self.role)
    }

    fn to_value(&self) -> Value {
        let key = self.public_key.map(|key| Value::string(hex::encode(key)));
        object_of([
            ("id", Some(Value::string(&self.id))),
            ("nickname", Some(Value::string(&self.nickname))),
            ("public_key", key),
            ("role", Some(Value::string(self.role.as_str()))),
            ("title", Some(Value::string(&self.title))),
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    /// A `key_add` that makes a leader a partner on this phone.
    AddLeader,
    /// A `config` change.
    Suggestion,
    /// Please send the app log.
    LogRequest,
}

impl ItemKind {
    pub fn parse(wire: &str) -> Option<ItemKind> {
        [
            ItemKind::AddLeader,
            ItemKind::Suggestion,
            ItemKind::LogRequest,
        ]
        .into_iter()
        .find(|kind| kind.as_str() == wire)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ItemKind::AddLeader => "add_leader",
            ItemKind::Suggestion => "suggestion",
            ItemKind::LogRequest => "log_request",
        }
    }
}

/// Something the group sent, which the holder accepts or declines on the
/// phone. Nothing happens until then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub kind: ItemKind,
    /// The [`Leader::id`] of who sent it, or None when the holder did, on the web.
    pub from: Option<String>,
    /// The change, for a leader to add or a suggestion.
    pub bundle: Option<Vec<u8>>,
    /// A few words from whoever sent it.
    pub note: String,
}

impl Item {
    fn to_value(&self) -> Value {
        object_of([
            ("bundle", self.bundle.as_ref().map(hex_value)),
            ("from", self.from.as_ref().map(Value::string)),
            ("id", Some(Value::string(&self.id))),
            ("kind", Some(Value::string(self.kind.as_str()))),
            ("note", Some(Value::string(&self.note))),
        ])
    }
}

/// Why a server would not do what a phone asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// This server does not know the phone: it was declined or removed, or
    /// never joined.
    UnknownPhone,
    AliasTaken,
    AliasInvalid,
    /// The group is not taking new phones now.
    Closed,
    /// Too many phones are asking, or this one asks too often.
    TooMany,
    /// An old message, or the phone's clock is far behind.
    Stale,
    /// Meant for another server, so the address was typed differently from
    /// what the server is set to.
    WrongServer,
}

impl Refusal {
    pub const ALL: [Refusal; 7] = [
        Refusal::UnknownPhone,
        Refusal::AliasTaken,
        Refusal::AliasInvalid,
        Refusal::Closed,
        Refusal::TooMany,
        Refusal::Stale,
        Refusal::WrongServer,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Refusal::UnknownPhone => "unknown_phone",
            Refusal::AliasTaken => "alias_taken",
            Refusal::AliasInvalid => "alias_invalid",
            Refusal::Closed => "closed",
            Refusal::TooMany => "too_many",
            Refusal::Stale => "stale",
            Refusal::WrongServer => "wrong_server",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Refused(Refusal),
    /// The phone has asked to join, and a leader has yet to accept.
    Asked {
        group: String,
    },
    /// The answer to a member's sync.
    Synced {
        group: String,
        /// What the group calls this phone now.
        alias: String,
        leaders: Vec<Leader>,
        /// Everything still unanswered.
        items: Vec<Item>,
        /// The waiting change with the leaders' new signatures, if there are any.
        signatures: Option<Vec<u8>>,
        /// The first history entry the server lacks.
        history_from: u64,
    },
    SignInCode {
        alias: String,
        code: String,
        expires: u64,
    },
    /// Done, with nothing more to say.
    Done,
}

impl Reply {
    fn name(&self) -> &'static str {
        match self {
            Reply::Refused(_) => "refused",
            Reply::Asked { .. } => "asked",
            Reply::Synced { .. } => "synced",
            Reply::SignInCode { .. } => "sign_in_code",
            Reply::Done => "done",
        }
    }

    /// The reply as sent. Fails only for text canonical JSON cannot hold,
    /// which the server never stores.
    pub fn encode(&self) -> Result<Vec<u8>, cjson::Error> {
        let mut fields = match self {
            Reply::Refused(why) => vec![("why", Value::string(why.as_str()))],
            Reply::Asked { group } => vec![("group", Value::string(group))],
            Reply::Synced {
                group,
                alias,
                leaders,
                items,
                signatures,
                history_from,
            } => {
                let leaders = leaders.iter().map(Leader::to_value).collect();
                let items = items.iter().map(Item::to_value).collect();
                let mut fields = vec![
                    ("alias", Value::string(alias)),
                    ("group", Value::string(group)),
                    ("history_from", Value::Int(*history_from)),
                    ("items", Value::Array(items)),
                    ("leaders", Value::Array(leaders)),
                ];
                fields.extend(signatures.as_ref().map(|it| ("signatures", hex_value(it))));
                fields
            }
            Reply::SignInCode {
                alias,
                code,
                expires,
            } => vec![
                ("alias", Value::string(alias)),
                ("code", Value::string(code)),
                ("expires", Value::Int(*expires)),
            ],
            Reply::Done => vec![],
        };
        fields.push(("reply", Value::string(self.name())));
        fields.push(("v", Value::Int(super::VERSION)));
        Value::object(fields).encode()
    }
}

fn hex_value(bytes: &Vec<u8>) -> Value {
    Value::string(hex::encode(bytes))
}
