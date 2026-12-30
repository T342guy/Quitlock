//! What a phone reports of itself
//! (docs/src/protocol/group-server.md, "The overview").

use super::fields::{list, object, object_of, text};
use crate::cjson::Value;

const MAX_DETAILS: usize = 40;

/// The phone as a device. No serial number, account or list of apps, ever.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Device {
    pub maker: String,
    pub model: String,
    /// Such as "Android 17 (API 37)".
    pub system: String,
    /// Such as "security patch" and "2026-12-01", in the order to show them.
    pub details: Vec<(String, String)>,
}

impl Device {
    pub fn name(&self) -> String {
        match (self.maker.as_str(), self.model.as_str()) {
            ("", "") => "Unknown phone".into(),
            (one, "") | ("", one) => one.into(),
            (maker, model) => format!("{maker} {model}"),
        }
    }

    pub fn parse(value: &Value) -> Device {
        let read = |key: &str| text(value, key).unwrap_or_default().to_string();
        Device {
            maker: read("maker"),
            model: read("model"),
            system: read("system"),
            details: list(value, "details")
                .iter()
                .take(MAX_DETAILS)
                .filter_map(|detail| {
                    let value = text(detail, "value").unwrap_or_default();
                    Some((text(detail, "name")?.to_string(), value.to_string()))
                })
                .collect(),
        }
    }

    pub fn to_value(&self) -> Value {
        let details = self.details.iter().map(|(name, value)| {
            Value::object([
                ("name", Value::string(name)),
                ("value", Value::string(value)),
            ])
        });
        Value::object([
            ("details", Value::Array(details.collect())),
            ("maker", Value::string(&self.maker)),
            ("model", Value::string(&self.model)),
            ("system", Value::string(&self.system)),
        ])
    }
}

/// Everything a phone reports except names, which the server has, and
/// history, which is sent apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overview {
    pub app_version: String,
    /// `release` or `dev`, as in QuitLock's hello.
    pub build: String,
    pub device: Device,
    /// QuitLock's own answer to `{"op":"status"}` ([`crate::status`]).
    pub status: Value,
    /// The whole config in force, or None before one has been enrolled.
    pub config: Option<Value>,
    /// Why the last sync failed, if it did.
    pub last_error: Option<String>,
}

impl Overview {
    pub fn parse(value: &Value) -> Option<Overview> {
        Some(Overview {
            app_version: text(value, "app_version")?.into(),
            build: text(value, "build")?.into(),
            device: Device::parse(object(value, "device")?),
            status: object(value, "status")?.clone(),
            config: object(value, "config").cloned(),
            last_error: text(value, "last_error").map(String::from),
        })
    }

    pub fn to_value(&self) -> Value {
        object_of([
            ("app_version", Some(Value::string(&self.app_version))),
            ("build", Some(Value::string(&self.build))),
            ("config", self.config.clone()),
            ("device", Some(self.device.to_value())),
            ("last_error", self.last_error.as_ref().map(Value::string)),
            ("status", Some(self.status.clone())),
        ])
    }
}
