//! Reading the fields of canonical JSON. Each answers None for a field that
//! is not there or is of another kind.

use crate::cjson::Value;

pub fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    match value.get(key) {
        Some(Value::String(text)) => Some(text),
        _ => None,
    }
}

pub fn number(value: &Value, key: &str) -> Option<u64> {
    match value.get(key) {
        Some(Value::Int(number)) => Some(*number),
        _ => None,
    }
}

pub fn object<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.get(key).filter(|it| matches!(it, Value::Object(_)))
}

/// The items of a list, or none.
pub fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    match value.get(key) {
        Some(Value::Array(items)) => items,
        _ => &[],
    }
}

/// The strings in a list. Anything else in it is left out.
pub fn texts(value: &Value, key: &str) -> Vec<String> {
    list(value, key)
        .iter()
        .filter_map(|item| match item {
            Value::String(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// Bytes of an exact length, as [`from_hex`] reads them.
pub fn bytes<const N: usize>(value: &Value, key: &str) -> Option<[u8; N]> {
    from_hex(text(value, key)?)?.try_into().ok()
}

/// Bytes of any length, as [`from_hex`] reads them.
pub fn blob(value: &Value, key: &str) -> Option<Vec<u8>> {
    from_hex(text(value, key)?)
}

/// Lowercase hex, the only kind the protocol has: one way to write each value.
pub fn from_hex(text: &str) -> Option<Vec<u8>> {
    let lowercase = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    text.bytes()
        .all(lowercase)
        .then(|| hex::decode(text).ok())
        .flatten()
}

/// An object of the fields that are there: None leaves its field out.
pub(super) fn object_of<const N: usize>(fields: [(&str, Option<Value>); N]) -> Value {
    Value::object(
        fields
            .into_iter()
            .filter_map(|(key, value)| Some((key, value?))),
    )
}
