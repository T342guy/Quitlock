//! Plain-language description of a bundle, for `quitlock inspect`.
//!
//! The phone decides what a bundle does. This is a faithful preview: it reads
//! the payload with the same strict parser, so it cannot show one thing while
//! the phone reads another.

use std::fmt::Write;

use crate::bundle::{self, Body, Envelope, ParsedPayload};
use crate::cjson::Value;

/// A public key the caller knows, with a label to show for it.
pub struct KnownKey {
    pub label: String,
    pub public_key: [u8; 32],
}

fn short(bytes: &[u8]) -> String {
    format!("{}…", hex::encode(&bytes[..6]))
}

/// Unix milliseconds as `YYYY-MM-DD HH:MM UTC`.
pub fn format_time(unix_ms: u64) -> String {
    let secs = unix_ms / 1000;
    let (days, rem) = (secs / 86_400, secs % 86_400);
    // Civil date from day count (Howard Hinnant's algorithm), valid from 1970 on.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        rem / 3600,
        rem % 3600 / 60
    )
}

fn duration(ms: u64) -> String {
    let minutes = ms / 60_000;
    match minutes {
        0 => "less than a minute".into(),
        1..=119 => format!("{minutes} min"),
        120..=2879 => format!("{} h", minutes / 60),
        _ => format!("{} days", minutes / 1440),
    }
}

fn text<'a>(config: &'a Value, section: &str, key: &str) -> &'a str {
    match config.get(section).and_then(|s| s.get(key)) {
        Some(Value::String(s)) => s,
        _ => "(missing)",
    }
}

fn count(config: &Value, section: &str, key: &str) -> String {
    match config.get(section).and_then(|s| s.get(key)) {
        Some(Value::Array(items)) => items.len().to_string(),
        _ => "(missing)".into(),
    }
}

fn flag(config: &Value, section: &str, key: &str) -> &'static str {
    match config.get(section).and_then(|s| s.get(key)) {
        Some(Value::Bool(true)) => "on",
        Some(Value::Bool(false)) => "OFF",
        _ => "(missing)",
    }
}

fn describe_config(out: &mut String, config: &Value) {
    match crate::config::Config::from_value(config) {
        Err(why) => {
            let _ = writeln!(
                out,
                "    WARNING: this config is not valid and the phone will refuse it: {why}"
            );
        }
        Ok(parsed) => {
            for key in &parsed.unknown_keys {
                let _ = writeln!(out, "    WARNING: unknown setting '{key}'. The phone will treat this change as loosening.");
            }
        }
    }
    let _ = writeln!(
        out,
        "    DNS filter host:    {}",
        text(config, "dns", "provider_host")
    );
    let _ = writeln!(
        out,
        "    Delay tier:         {}",
        text(config, "delay", "tier")
    );
    let _ = writeln!(
        out,
        "    App install policy: {}",
        text(config, "apps", "install_policy")
    );
    let _ = writeln!(
        out,
        "    App lists:          {} blocked, {} allowed, {} allowed browsers, {} trusted installers",
        count(config, "apps", "blocklist"),
        count(config, "apps", "allowlist"),
        count(config, "apps", "browser_allowlist"),
        count(config, "apps", "trusted_installers"),
    );
    let _ = writeln!(
        out,
        "    Chrome:             SafeSearch {}, incognito blocking {}, {} blocked URLs, {} allowed URLs",
        flag(config, "chrome", "force_safesearch"),
        flag(config, "chrome", "disable_incognito"),
        count(config, "chrome", "url_blocklist"),
        count(config, "chrome", "url_allowlist"),
    );
}

fn describe_body(out: &mut String, body: &Body) {
    match body {
        Body::Enrol {
            owner_keys,
            partner_key,
            config,
        } => {
            let _ = writeln!(
                out,
                "  Action: ENROL. Set up this phone's keys and first config."
            );
            let _ = writeln!(
                out,
                "    Only accepted before arming, or after a completed key replacement."
            );
            for key in owner_keys {
                let _ = writeln!(
                    out,
                    "    Owner key:          {}",
                    short(&bundle::key_id(key))
                );
            }
            match partner_key {
                Some(key) => {
                    let _ = writeln!(
                        out,
                        "    Partner key:        {}",
                        short(&bundle::key_id(key))
                    );
                    let _ = writeln!(
                        out,
                        "    Mode:               partner (loosening will need both signatures)"
                    );
                }
                None => {
                    let _ = writeln!(out, "    Mode:               solo (no partner key)");
                }
            }
            describe_config(out, config);
        }
        Body::Config { config, .. } => {
            let _ = writeln!(
                out,
                "  Action: CONFIG. Replace the phone's whole config with this one."
            );
            let _ = writeln!(
                out,
                "    If every change is a tightening one it applies at once; otherwise it"
            );
            let _ = writeln!(
                out,
                "    waits out the phone's current delay. The phone decides which."
            );
            describe_config(out, config);
        }
        Body::Update {
            apk_sha256,
            apk_size,
        } => {
            let _ = writeln!(
                out,
                "  Action: UPDATE. Install a new version of the QuitLock app. Always delayed."
            );
            let _ = writeln!(out, "    APK size:           {apk_size} bytes");
            let _ = writeln!(out, "    APK SHA-256:        {}", hex::encode(apk_sha256));
        }
        Body::KeyAdd { public_key, role } => {
            let _ = writeln!(
                out,
                "  Action: ADD KEY. Enrol another {} key on the phone.",
                role.as_str()
            );
            let _ = writeln!(
                out,
                "    Key:                {}",
                hex::encode(bundle::key_id(public_key))
            );
        }
        Body::KeyRemove { public_key, role } => {
            let _ = writeln!(
                out,
                "  Action: REMOVE KEY. Remove a {} key from the phone. Always delayed.",
                role.as_str()
            );
            let _ = writeln!(
                out,
                "    Key:                {}",
                hex::encode(bundle::key_id(public_key))
            );
        }
        Body::Exit => {
            let _ = writeln!(
                out,
                "  Action: EXIT. Remove all QuitLock protection from the phone."
            );
            let _ = writeln!(
                out,
                "    Needs an owner signature (in partner mode, the partner's too) and waits out the delay."
            );
        }
    }
}

/// Describe `bytes` as a bundle. `known` is used to check signatures;
/// `now_ms` to say whether the bundle has expired.
pub fn describe(bytes: &[u8], known: &[KnownKey], now_ms: u64) -> Result<String, String> {
    let (envelope, rest) = Envelope::decode(bytes).map_err(|e| e.to_string())?;
    let parsed: ParsedPayload =
        bundle::parse_payload(&envelope.payload).map_err(|e| e.to_string())?;
    let mut out = String::new();

    let _ = writeln!(out, "QuitLock bundle");
    describe_body(&mut out, &parsed.body);
    let _ = writeln!(out, "  For device:  {}", hex::encode(parsed.device_id));
    let _ = writeln!(out, "  Created:     {}", format_time(parsed.seq));
    let state = if now_ms >= parsed.expires {
        "EXPIRED; the phone will refuse it".to_string()
    } else {
        format!("in {}", duration(parsed.expires - now_ms))
    };
    let _ = writeln!(
        out,
        "  Expires:     {} ({state})",
        format_time(parsed.expires)
    );

    if !rest.is_empty() {
        if matches!(parsed.body, Body::Update { .. }) {
            let _ = writeln!(out, "  Followed by: {} bytes (the APK)", rest.len());
        } else {
            let _ = writeln!(
                out,
                "  WARNING: {} unexpected bytes follow the bundle; the phone will refuse it",
                rest.len()
            );
        }
    }

    // An enrolment carries the keys that are allowed to sign it.
    let mut keys: Vec<KnownKey> = Vec::new();
    if let Body::Enrol {
        owner_keys,
        partner_key,
        ..
    } = &parsed.body
    {
        keys.extend(owner_keys.iter().map(|k| KnownKey {
            label: "owner key in this bundle".into(),
            public_key: *k,
        }));
        keys.extend(partner_key.iter().map(|k| KnownKey {
            label: "partner key in this bundle".into(),
            public_key: *k,
        }));
    }

    let _ = writeln!(out, "  Signatures:  {}", envelope.signatures.len());
    if envelope.signatures.is_empty() {
        let _ = writeln!(out, "    none; the phone will refuse an unsigned bundle");
    }
    for sig in &envelope.signatures {
        let found = known
            .iter()
            .chain(keys.iter())
            .find(|k| bundle::key_id(&k.public_key) == sig.key_id);
        let verdict = match found {
            Some(k) if bundle::signature_is_valid(&envelope.payload, &k.public_key, sig) => {
                format!("valid ({})", k.label)
            }
            Some(k) => format!("INVALID ({})", k.label),
            None => "cannot check: this key is not known on this computer".into(),
        };
        let _ = writeln!(out, "    {}  {verdict}", short(&sig.key_id));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle::{BundleType, Payload};
    use ed25519_dalek::SigningKey;

    const NOW: u64 = 1_800_000_000_000;

    fn exit_bundle(key: &SigningKey) -> Vec<u8> {
        let payload = Payload {
            bundle_type: BundleType::Exit,
            device_id: [0xab; 16],
            seq: NOW - 60_000,
            expires: NOW + 86_400_000,
            body: Value::object::<String>([]),
        };
        let mut envelope = Envelope::new(payload.encode().unwrap());
        envelope.sign(key);
        envelope.encode()
    }

    #[test]
    fn formats_times() {
        assert_eq!(format_time(0), "1970-01-01 00:00 UTC");
        assert_eq!(format_time(951_782_400_000), "2000-02-29 00:00 UTC");
        assert_eq!(format_time(NOW), "2027-01-15 08:00 UTC");
        assert_eq!(format_time(1_830_297_599_000), "2027-12-31 23:59 UTC");
    }

    #[test]
    fn describes_action_and_signature_state() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let bytes = exit_bundle(&key);

        let unknown = describe(&bytes, &[], NOW).unwrap();
        assert!(unknown.contains("Action: EXIT"));
        assert!(unknown.contains("abababab"));
        assert!(unknown.contains("in 24 h"));
        assert!(unknown.contains("cannot check"));

        let known = [KnownKey {
            label: "owner".into(),
            public_key: key.verifying_key().to_bytes(),
        }];
        assert!(describe(&bytes, &known, NOW)
            .unwrap()
            .contains("valid (owner)"));

        // Flip a bit in the signature: reported as invalid, never as valid.
        let mut bad = bytes.clone();
        let last = bad.len() - 1;
        bad[last] ^= 1;
        let text = describe(&bad, &known, NOW).unwrap();
        assert!(text.contains("INVALID (owner)") && !text.contains(" valid ("));

        assert!(describe(&bytes, &known, NOW + 2 * 86_400_000)
            .unwrap()
            .contains("EXPIRED"));
    }

    #[test]
    fn refuses_what_the_phone_would_not_parse() {
        assert!(describe(b"junk", &[], NOW).is_err());
        let mut envelope = Envelope::new(b"{ \"v\":1}".to_vec());
        envelope.sign(&SigningKey::from_bytes(&[7; 32]));
        assert!(describe(&envelope.encode(), &[], NOW).is_err());
    }

    #[test]
    fn describes_every_shared_vector_that_parses() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../protocol/vectors/bundles.json"
        );
        let vectors: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        for v in vectors["vectors"].as_array().unwrap() {
            let name = v["name"].as_str().unwrap();
            let bytes = hex::decode(v["bundle_hex"].as_str().unwrap()).unwrap();
            let result = describe(&bytes, &[], NOW);
            // Whatever the phone calls malformed or unsupported, inspect must refuse too.
            let unparseable = matches!(
                (name, v["expect"]["code"].as_str()),
                (
                    "config_truncated"
                        | "config_bad_magic"
                        | "config_non_canonical_payload"
                        | "config_replaces_not_an_object",
                    _
                ) | (_, Some("unsupported_version" | "unsupported_type"))
            );
            assert_eq!(result.is_err(), unparseable, "{name}: {result:?}");
        }
    }
}
