//! Canonical JSON, the restricted JSON subset used for bundle payloads.
//!
//! Defined in docs/src/protocol/bundles.md, "Canonical JSON". Every value has exactly one
//! encoding, so two parsers cannot disagree about what a signed payload says.
//! The parser accepts only that one encoding.

use std::collections::BTreeMap;
use std::fmt;

/// Largest integer allowed (2^53 - 1), so every JSON implementation agrees on it.
pub const MAX_INT: u64 = (1 << 53) - 1;
/// Deepest nesting of objects and arrays allowed.
pub const MAX_DEPTH: usize = 16;
/// Longest object key allowed, in bytes.
pub const MAX_KEY_LEN: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Object(BTreeMap<String, Value>),
    Array(Vec<Value>),
    String(String),
    Int(u64),
    Bool(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The value cannot be written as canonical JSON.
    Unencodable(&'static str),
    /// The input is not canonical JSON. `at` is a byte offset.
    Invalid { at: usize, reason: &'static str },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unencodable(reason) => write!(f, "cannot encode: {reason}"),
            Error::Invalid { at, reason } => write!(f, "not canonical JSON at byte {at}: {reason}"),
        }
    }
}

impl std::error::Error for Error {}

fn key_ok(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MAX_KEY_LEN
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

impl Value {
    /// Build an object from key/value pairs.
    pub fn object<K: Into<String>>(pairs: impl IntoIterator<Item = (K, Value)>) -> Value {
        Value::Object(pairs.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    pub fn string(s: impl Into<String>) -> Value {
        Value::String(s.into())
    }

    pub fn strings<S: Into<String>>(items: impl IntoIterator<Item = S>) -> Value {
        Value::Array(items.into_iter().map(|s| Value::String(s.into())).collect())
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(map) => map.get(key),
            _ => None,
        }
    }

    /// Encode as canonical JSON.
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        self.encode_into(&mut out, 0)?;
        Ok(out)
    }

    fn encode_into(&self, out: &mut Vec<u8>, depth: usize) -> Result<(), Error> {
        match self {
            Value::Object(map) => {
                if depth >= MAX_DEPTH {
                    return Err(Error::Unencodable("nested too deeply"));
                }
                out.push(b'{');
                // BTreeMap iterates in byte order, which is the canonical order.
                for (i, (key, value)) in map.iter().enumerate() {
                    if !key_ok(key) {
                        return Err(Error::Unencodable("object key outside [a-z0-9_]"));
                    }
                    if i > 0 {
                        out.push(b',');
                    }
                    out.push(b'"');
                    out.extend_from_slice(key.as_bytes());
                    out.extend_from_slice(b"\":");
                    value.encode_into(out, depth + 1)?;
                }
                out.push(b'}');
            }
            Value::Array(items) => {
                if depth >= MAX_DEPTH {
                    return Err(Error::Unencodable("nested too deeply"));
                }
                out.push(b'[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(b',');
                    }
                    item.encode_into(out, depth + 1)?;
                }
                out.push(b']');
            }
            Value::String(s) => {
                out.push(b'"');
                for c in s.chars() {
                    match c {
                        '"' => out.extend_from_slice(b"\\\""),
                        '\\' => out.extend_from_slice(b"\\\\"),
                        c if (c as u32) < 0x20 => {
                            return Err(Error::Unencodable("control character in string"));
                        }
                        c => out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
                    }
                }
                out.push(b'"');
            }
            Value::Int(n) => {
                if *n > MAX_INT {
                    return Err(Error::Unencodable("integer above 2^53 - 1"));
                }
                out.extend_from_slice(n.to_string().as_bytes());
            }
            Value::Bool(b) => out.extend_from_slice(if *b { b"true" } else { b"false" }),
        }
        Ok(())
    }

    /// Parse canonical JSON. Anything that is not the canonical encoding of
    /// some value is rejected, including valid JSON with different spacing,
    /// key order, escapes or number forms.
    pub fn parse(input: &[u8]) -> Result<Value, Error> {
        let text = std::str::from_utf8(input).map_err(|e| Error::Invalid {
            at: e.valid_up_to(),
            reason: "invalid UTF-8",
        })?;
        let mut parser = Parser { text, pos: 0 };
        let value = parser.value(0)?;
        if parser.pos != input.len() {
            return Err(parser.err("trailing data"));
        }
        Ok(value)
    }
}

struct Parser<'a> {
    text: &'a str,
    pos: usize,
}

impl Parser<'_> {
    fn err(&self, reason: &'static str) -> Error {
        Error::Invalid {
            at: self.pos,
            reason,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.pos).copied()
    }

    fn expect(&mut self, byte: u8, reason: &'static str) -> Result<(), Error> {
        if self.peek() == Some(byte) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.err(reason))
        }
    }

    fn literal(&mut self, word: &str, value: Value) -> Result<Value, Error> {
        if self.text[self.pos..].starts_with(word) {
            self.pos += word.len();
            Ok(value)
        } else {
            Err(self.err("unexpected token"))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, Error> {
        match self.peek() {
            Some(b'{') => self.object(depth),
            Some(b'[') => self.array(depth),
            Some(b'"') => Ok(Value::String(self.string()?)),
            Some(b't') => self.literal("true", Value::Bool(true)),
            Some(b'f') => self.literal("false", Value::Bool(false)),
            Some(b'0'..=b'9') => self.int(),
            Some(_) => Err(self.err("unexpected token")),
            None => Err(self.err("unexpected end")),
        }
    }

    fn object(&mut self, depth: usize) -> Result<Value, Error> {
        if depth >= MAX_DEPTH {
            return Err(self.err("nested too deeply"));
        }
        self.pos += 1; // '{'
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Value::Object(map));
        }
        let mut last_key: Option<String> = None;
        loop {
            let key_at = self.pos;
            let key = self.string()?;
            if !key_ok(&key) {
                self.pos = key_at;
                return Err(self.err("object key outside [a-z0-9_]"));
            }
            // Strictly ascending order also rules out duplicate keys.
            if last_key.as_deref().is_some_and(|last| last >= key.as_str()) {
                self.pos = key_at;
                return Err(self.err("object keys not in strictly ascending order"));
            }
            self.expect(b':', "expected ':'")?;
            let value = self.value(depth + 1)?;
            map.insert(key.clone(), value);
            last_key = Some(key);
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Value::Object(map));
                }
                _ => return Err(self.err("expected ',' or '}'")),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, Error> {
        if depth >= MAX_DEPTH {
            return Err(self.err("nested too deeply"));
        }
        self.pos += 1; // '['
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Value::Array(items));
        }
        loop {
            items.push(self.value(depth + 1)?);
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Value::Array(items));
                }
                _ => return Err(self.err("expected ',' or ']'")),
            }
        }
    }

    fn string(&mut self) -> Result<String, Error> {
        self.expect(b'"', "expected string")?;
        let mut out = String::new();
        let mut chars = self.text[self.pos..].chars();
        loop {
            let Some(c) = chars.next() else {
                return Err(self.err("unterminated string"));
            };
            match c {
                '"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                '\\' => {
                    let escaped = match chars.next() {
                        Some(e @ ('"' | '\\')) => e,
                        _ => return Err(self.err("escape other than \\\" or \\\\")),
                    };
                    out.push(escaped);
                    self.pos += 2;
                }
                c if (c as u32) < 0x20 => return Err(self.err("control character in string")),
                c => {
                    out.push(c);
                    self.pos += c.len_utf8();
                }
            }
        }
    }

    fn int(&mut self) -> Result<Value, Error> {
        let start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        let digits = &self.text[start..self.pos];
        if digits.len() > 1 && digits.starts_with('0') {
            self.pos = start;
            return Err(self.err("leading zero"));
        }
        // 2^53 - 1 has 16 digits, so anything longer is out of range.
        match digits.parse::<u64>() {
            Ok(n) if digits.len() <= 16 && n <= MAX_INT => Ok(Value::Int(n)),
            _ => {
                self.pos = start;
                Err(self.err("integer above 2^53 - 1"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        Value::object([
            ("b", Value::Array(vec![Value::Int(0), Value::Bool(false)])),
            ("a", Value::string("q\"\\ é")),
            ("c_1", Value::object::<String>([])),
        ])
    }

    #[test]
    fn encodes_sorted_and_compact() {
        let bytes = sample().encode().unwrap();
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            r#"{"a":"q\"\\ é","b":[0,false],"c_1":{}}"#
        );
    }

    #[test]
    fn round_trips() {
        let bytes = sample().encode().unwrap();
        assert_eq!(Value::parse(&bytes).unwrap(), sample());
    }

    #[test]
    fn rejects_everything_non_canonical() {
        let bad: &[&[u8]] = &[
            b"",
            b" {}",
            b"{} ",
            b"{ }",
            b"{\"a\": 1}",
            b"{\"a\":1 ,\"b\":2}",
            b"{\"b\":1,\"a\":2}",
            b"{\"a\":1,\"a\":2}",
            b"{\"A\":1}",
            b"{\"\":1}",
            b"{\"a-b\":1}",
            b"{\"a\":1,}",
            b"[1,]",
            b"[1 ,2]",
            b"01",
            b"-1",
            b"1.0",
            b"1e3",
            b"9007199254740992",
            b"99999999999999999999999999",
            b"null",
            b"True",
            b"\"a\\n\"",
            b"\"a\\u0041\"",
            b"\"a\\/\"",
            b"\"a\nb\"",
            b"\"a",
            b"\"\xff\"",
            b"{\"a\":1}{\"a\":1}",
        ];
        for input in bad {
            assert!(
                Value::parse(input).is_err(),
                "accepted {:?}",
                String::from_utf8_lossy(input)
            );
        }
    }

    #[test]
    fn accepts_boundary_values() {
        assert_eq!(
            Value::parse(b"9007199254740991").unwrap(),
            Value::Int(MAX_INT)
        );
        assert_eq!(Value::parse(b"0").unwrap(), Value::Int(0));
        assert_eq!(Value::parse(b"[]").unwrap(), Value::Array(vec![]));
        assert_eq!(Value::parse(b"\"\x7f\"").unwrap(), Value::string("\x7f"));
    }

    #[test]
    fn enforces_depth_limit() {
        let ok = "[".repeat(MAX_DEPTH) + &"]".repeat(MAX_DEPTH);
        let too_deep = "[".repeat(MAX_DEPTH + 1) + &"]".repeat(MAX_DEPTH + 1);
        assert!(Value::parse(ok.as_bytes()).is_ok());
        assert!(Value::parse(too_deep.as_bytes()).is_err());
    }

    #[test]
    fn refuses_to_encode_what_it_would_not_parse() {
        assert!(Value::object([("Bad", Value::Int(1))]).encode().is_err());
        assert!(Value::string("a\nb").encode().is_err());
        assert!(Value::Int(MAX_INT + 1).encode().is_err());
    }
}
