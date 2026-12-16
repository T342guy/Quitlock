//! The phone's event log (docs/src/protocol/event-log.md): parsing, checking
//! the hash chain, and describing each entry in plain words.
//!
//! An entry is one line of canonical JSON with `i` (its number), `t` (the
//! phone's clock, Unix milliseconds), `kind`, `prev` (SHA-256 of the previous
//! line's bytes, 64 zeros for entry 0) and `data`. The chain is checked over
//! the exact lines received; nothing is re-encoded first.
//!
//! The log is read over an unsigned session, so it is a record to look at,
//! not proof: the chain shows entries were not edited, dropped or reordered
//! after the fact by anything that did not also rewrite every later entry.

use sha2::{Digest, Sha256};

use crate::cjson::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub index: u64,
    pub time_ms: u64,
    pub kind: String,
    pub data: Value,
}

/// How an entry should be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Routine: sessions, accepted tightening changes.
    Plain,
    /// Protection went up or a problem cleared.
    Good,
    /// Something loosening started or finished, or a key changed.
    Notice,
    /// Refused bundles, self-check problems, failures, protection removed.
    Alert,
}

/// An entry described for people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Described {
    pub entry: Entry,
    pub text: String,
    /// Further lines: for a new config, what changed.
    pub details: Vec<String>,
    pub tone: Tone,
}

/// What a check of the chain found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chain {
    /// Every line follows from the one before. `from_start` is false when the
    /// first line is not entry 0: the phone dropped older entries (it keeps
    /// the last 5000), so the first link cannot be checked.
    Intact {
        from_start: bool,
    },
    /// The line at `position` (0-based) does not follow from the one before,
    /// or cannot be read.
    Broken {
        position: usize,
        why: String,
    },
    Empty,
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

pub fn parse(line: &str) -> Result<Entry, String> {
    let value = Value::parse(line.as_bytes()).map_err(|e| format!("not canonical JSON: {e}"))?;
    let int = |key: &str| match value.get(key) {
        Some(Value::Int(n)) => Ok(*n),
        _ => Err(format!("no '{key}'")),
    };
    let kind = match value.get("kind") {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("no 'kind'".into()),
    };
    let data = match value.get("data") {
        Some(data @ Value::Object(_)) => data.clone(),
        _ => return Err("no 'data'".into()),
    };
    Ok(Entry {
        index: int("i")?,
        time_ms: int("t")?,
        kind,
        data,
    })
}

fn prev_of(line: &str) -> Option<[u8; 32]> {
    match Value::parse(line.as_bytes()).ok()?.get("prev") {
        Some(Value::String(text)) => hex::decode(text).ok()?.try_into().ok(),
        _ => None,
    }
}

/// Check that `lines` form one unbroken chain.
pub fn verify(lines: &[String]) -> Chain {
    if lines.is_empty() {
        return Chain::Empty;
    }
    let mut from_start = false;
    let mut previous: Option<(u64, [u8; 32])> = None;
    for (position, line) in lines.iter().enumerate() {
        let broken = |why: &str| Chain::Broken {
            position,
            why: why.to_string(),
        };
        let entry = match parse(line) {
            Ok(entry) => entry,
            Err(e) => return broken(&e),
        };
        let Some(prev) = prev_of(line) else {
            return broken("no 'prev' hash");
        };
        match previous {
            None => {
                if entry.index == 0 {
                    if prev != [0u8; 32] {
                        return broken("entry 0 does not start the chain");
                    }
                    from_start = true;
                }
            }
            Some((index, hash)) => {
                if entry.index != index + 1 {
                    return broken("entries are missing or out of order");
                }
                if prev != hash {
                    return broken("does not follow from the entry before it");
                }
            }
        }
        previous = Some((entry.index, sha256(line.as_bytes())));
    }
    Chain::Intact { from_start }
}

mod describe;
pub use describe::{describe_all, duration, pending_kind};

#[cfg(test)]
mod tests;
