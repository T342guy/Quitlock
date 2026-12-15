//! Plain-language description of a bundle, for `quitlock inspect`,
//! `quitlock send` and `quitlock partner sign`.
//!
//! The phone decides what a bundle does. This is a faithful preview: it reads
//! the payload with the same strict parser and classifies config changes with
//! the classifier the shared vectors check against the phone's, so it cannot
//! show one thing while the phone reads another. Everything it shows comes
//! from the signed bytes; nothing is taken from outside them.

use std::fmt::Write;

use sha2::Digest;

use crate::bundle::{self, Body, Envelope, ParsedPayload, Role};
use crate::cjson::Value;
use crate::config::{self, Config};
use crate::style::{self, Paint, paint};

/// The short form people compare: the first 8 bytes of the key ID as
/// `A1B2 C3D4 E5F6 0718` (docs/src/design/authorisation.md). The phone shows the same.
pub fn fingerprint(public_key: &[u8; 32]) -> String {
    id_fingerprint(&bundle::key_id(public_key))
}

/// The fingerprint from a key ID, as signatures carry it.
pub fn id_fingerprint(key_id: &[u8]) -> String {
    let id = hex::encode_upper(&key_id[..8]);
    id.as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A public key the caller knows, with a label to show for it.
pub struct KnownKey {
    pub label: String,
    pub public_key: [u8; 32],
}

/// What a bundle is, for callers that act on it as well as show it.
pub struct Summary {
    pub payload: ParsedPayload,
    /// Key IDs of the signatures on it, in order.
    pub signer_ids: Vec<[u8; 32]>,
    pub expired: bool,
    /// Whether a phone in partner mode needs the partner's signature on it.
    pub needs_partner: bool,
    /// For an update with the APK attached: whether the APK matches the signed hash and size.
    pub apk_matches: Option<bool>,
    /// The full description, ready to print.
    pub text: String,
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

/// `text` as lines of at most `width` characters, each starting with `indent`.
fn wrap(out: &mut String, indent: &str, text: &str) {
    const WIDTH: usize = 78;
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && indent.len() + line.len() + 1 + word.chars().count() > WIDTH {
            let _ = writeln!(out, "{indent}{line}");
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        let _ = writeln!(out, "{indent}{line}");
    }
}

fn warning(out: &mut String, text: &str) {
    let mut wrapped = String::new();
    wrap(&mut wrapped, "    ", text);
    let _ = write!(out, "  {}\n{wrapped}", paint(Paint::Red, "WARNING"));
}

fn list(items: &std::collections::BTreeSet<String>) -> String {
    if items.is_empty() {
        paint(Paint::Dim, "none")
    } else {
        items.iter().cloned().collect::<Vec<_>>().join(", ")
    }
}

fn on_off(on: bool) -> String {
    if on {
        paint(Paint::Green, "on")
    } else {
        paint(Paint::Yellow, "OFF")
    }
}

/// Every setting of a config, in full.
fn describe_config(out: &mut String, config: &Config) {
    let rows = [
        ("DNS filter", config.dns_host.clone()),
        ("Delay", config.delay_text()),
        ("Installs", config.policy_name().to_string()),
        ("Trusted from", list(&config.trusted_installers)),
        ("Blocked apps", list(&config.app_blocklist)),
        ("Allowed apps", list(&config.app_allowlist)),
        ("Browsers", list(&config.browser_allowlist)),
        ("SafeSearch", on_off(config.force_safesearch)),
        ("No incognito", on_off(config.disable_incognito)),
        ("Adult sites", on_off(config.safe_sites)),
        ("Blocked URLs", list(&config.url_blocklist)),
        ("Allowed URLs", list(&config.url_allowlist)),
    ];
    for (label, value) in rows {
        let _ = writeln!(
            out,
            "    {}  {value}",
            paint(Paint::Dim, format!("{label:<13}"))
        );
    }
}

/// A config from the bundle, or a warning if it is not one this tool can read.
fn read_config(out: &mut String, value: &Value, what: &str) -> Option<Config> {
    match Config::from_value(value) {
        Ok(config) => Some(config),
        Err(why) => {
            warning(
                out,
                &format!("{what} is not a valid config, and the phone will refuse it: {why}"),
            );
            None
        }
    }
}

fn label_for<'a>(key: &[u8; 32], known: &'a [KnownKey]) -> Option<&'a str> {
    known
        .iter()
        .find(|k| &k.public_key == key)
        .map(|k| k.label.as_str())
}

fn key_line(out: &mut String, label: &str, key: &[u8; 32], known: &[KnownKey]) {
    let whose = label_for(key, known).map_or(String::new(), |l| format!(" ({l})"));
    let _ = writeln!(
        out,
        "    {}  {}{whose}",
        paint(Paint::Dim, format!("{label:<13}")),
        fingerprint(key)
    );
}

const PARTNER_NOTE: &str = "In partner mode it needs as many partners' approvals as the phone's rule says, as well as the owner's; with enough of them, the rule may let it apply at once.";
const DELAY_NOTE: &str = "On an armed phone it waits out the phone's delay, and it can be cancelled on the phone until then.";

/// What the body asks for. Returns whether partner mode needs the partner's signature.
fn describe_body(
    out: &mut String,
    body: &Body,
    rest: &[u8],
    known: &[KnownKey],
    apk_matches: &mut Option<bool>,
) -> bool {
    let headline = |out: &mut String, text: &str| {
        let _ = writeln!(out, "{}", paint(Paint::Bold, text));
    };
    match body {
        Body::Enrol {
            owner_keys,
            partner_keys,
            rule,
            config,
        } => {
            headline(out, "Enrol keys on a phone");
            wrap(
                out,
                "  ",
                "Sets this phone's keys and its config. A phone accepts it only when it has no keys yet, or after \"Pair a new key\" was tapped on it; it then replaces every key. While armed, a re-pair cannot loosen the config.",
            );
            for key in owner_keys {
                key_line(out, "Owner key", key, known);
            }
            for key in partner_keys {
                key_line(out, "Partner key", key, known);
            }
            if partner_keys.is_empty() {
                wrap(out, "  ", "No partner key: solo mode.");
            } else {
                let rule = rule.unwrap_or_default();
                for line in rule.describe(Some(partner_keys.len() as u64), "out the delay") {
                    wrap(out, "  ", &line);
                }
            }
            if let Some(config) = read_config(out, config, "The config in it") {
                let _ = writeln!(out, "  The config it sets:");
                describe_config(out, &config);
            }
            false
        }
        Body::Config { config, replaces } => {
            headline(out, "Change the phone's config");
            let proposed = read_config(out, config, "The new config");
            let Some(replaces) = replaces else {
                warning(
                    out,
                    "It does not say which config it replaces, so what changes cannot be shown. The whole new config is below. The phone decides whether it tightens or loosens; treat it as loosening.",
                );
                if let Some(proposed) = proposed {
                    describe_config(out, &proposed);
                }
                return true;
            };
            let current = read_config(out, replaces, "The config it replaces");
            let (Some(current), Some(proposed)) = (current, proposed) else {
                return true;
            };
            let changes = config::diff(&current, &proposed);
            if changes.is_empty() {
                wrap(
                    out,
                    "  ",
                    "No changes: it is the same as the config it replaces.",
                );
                return false;
            }
            let _ = writeln!(
                out,
                "  {} {}:",
                changes.len(),
                if changes.len() == 1 {
                    "change"
                } else {
                    "changes"
                }
            );
            for change in &changes {
                let _ = writeln!(
                    out,
                    "    {}  {}",
                    style::change_tag(change.tightening),
                    change.text
                );
            }
            let tightening = changes.iter().all(|c| c.tightening);
            if tightening {
                wrap(
                    out,
                    "  ",
                    "Every change tightens protection, so it applies at once, and the owner's signature alone is enough.",
                );
            } else {
                wrap(
                    out,
                    "  ",
                    &format!(
                        "At least one change loosens protection, so the whole change counts as loosening. On an armed phone it waits out the delay of the config it replaces, {} ({}), and it can be cancelled on the phone until then. {PARTNER_NOTE}",
                        current.tier_name(),
                        current.tier_duration()
                    ),
                );
            }
            wrap(
                out,
                "  ",
                "It is accepted only while the phone still has the config it replaces. After any other config change, it has to be made again.",
            );
            !tightening
        }
        Body::Update {
            apk_sha256,
            apk_size,
        } => {
            headline(out, "Install a new version of the QuitLock app");
            wrap(
                out,
                "  ",
                &format!(
                    "An app update counts as loosening. {DELAY_NOTE} {PARTNER_NOTE} The phone installs it only if it is signed like the app it already has and is not an older version."
                ),
            );
            let _ = writeln!(
                out,
                "    {}  {apk_size} bytes",
                paint(Paint::Dim, format!("{:<13}", "APK size"))
            );
            let _ = writeln!(
                out,
                "    {}  {}",
                paint(Paint::Dim, format!("{:<13}", "APK SHA-256")),
                hex::encode(apk_sha256)
            );
            if rest.is_empty() {
                wrap(out, "  ", "The APK is not attached to this file.");
                return true;
            }
            let digest: [u8; 32] = sha2::Sha256::digest(rest).into();
            let matches = rest.len() as u64 == *apk_size && &digest == apk_sha256;
            *apk_matches = Some(matches);
            if !matches {
                warning(
                    out,
                    "The APK attached to this file is not the one that was signed. The phone will refuse it.",
                );
                return true;
            }
            let _ = writeln!(
                out,
                "  {} The attached APK matches.",
                paint(Paint::Green, "✓")
            );
            match crate::apk::signer_cert_sha256(rest) {
                Ok(signer) => {
                    let verdict = match crate::apk::release_cert_sha256() {
                        Some(release) if release == signer => {
                            paint(Paint::Green, "the QuitLock release certificate")
                        }
                        Some(_) => paint(Paint::Red, "NOT the QuitLock release certificate"),
                        None => paint(
                            Paint::Dim,
                            "this tool was built without the release certificate to compare",
                        ),
                    };
                    let _ = writeln!(
                        out,
                        "    {}  {} ({verdict})",
                        paint(Paint::Dim, format!("{:<13}", "Signed by")),
                        short(&signer)
                    );
                }
                Err(why) => warning(
                    out,
                    &format!("The APK's signer cannot be read ({why}); the phone will refuse it."),
                ),
            }
            true
        }
        Body::KeyAdd {
            public_key,
            role: Role::Partner,
        } => {
            headline(out, "Enrol a partner key");
            wrap(
                out,
                "  ",
                "Turns on partner mode, or gives a partner who has only a phone PIN or password a key as well; then it takes effect at once. From then on, every change that loosens protection, every app update, key change and exit needs the partner's approval as well as the owner's. On a phone that has partners already, it adds another, which needs the approvals the phone's rule asks for and waits out the delay. The new key must sign this bundle itself.",
            );
            key_line(out, "Partner key", public_key, known);
            // The new partner signs it in every case; on a phone with
            // partners, those the rule asks for approve it as well.
            true
        }
        Body::KeyAdd {
            public_key,
            role: Role::Owner,
        } => {
            headline(out, "Add another owner key");
            wrap(
                out,
                "  ",
                &format!(
                    "The new key can sign anything the current owner key can. That counts as loosening. {DELAY_NOTE} {PARTNER_NOTE}"
                ),
            );
            key_line(out, "New key", public_key, known);
            true
        }
        Body::KeyRemove {
            public_key,
            role: Role::Partner,
        } => {
            headline(out, "Remove the partner key (old form)");
            warning(
                out,
                "The phone no longer removes the partner this way and will refuse it. Use `quitlock partner remove`.",
            );
            key_line(out, "Partner key", public_key, known);
            true
        }
        Body::PartnerRemove { public_key: None } => {
            headline(out, "Remove the partner");
            wrap(
                out,
                "  ",
                &format!(
                    "Returns the phone to solo mode, where the owner alone can approve every change. It removes the partner's key and their phone PIN or password. {DELAY_NOTE} {PARTNER_NOTE}"
                ),
            );
            true
        }
        Body::PartnerRemove {
            public_key: Some(key),
        } => {
            headline(out, "Remove a partner");
            wrap(
                out,
                "  ",
                &format!(
                    "That partner can no longer approve anything for this phone. If it is the last partner, the phone returns to solo mode; otherwise the phone's rule is lowered as far as it must be for the partners left. {DELAY_NOTE} {PARTNER_NOTE}"
                ),
            );
            key_line(out, "Partner key", key, known);
            true
        }
        Body::SetRule { rule } => {
            headline(out, "Change how many partners changes need");
            for line in rule.describe(None, "out the delay") {
                wrap(out, "  ", &line);
            }
            wrap(
                out,
                "  ",
                &format!(
                    "If it asks no less of the partners than the phone's rule now, it takes effect at once with the owner's approval. Otherwise it is loosening: it needs the owner and the partners the current rule asks for, and always waits out the delay, however many approve. {DELAY_NOTE}"
                ),
            );
            true
        }
        Body::PhoneSecret { role, kind, .. } => {
            headline(
                out,
                match role {
                    Role::Owner => "Set the owner's phone PIN or password",
                    Role::Partner => "Set the partner's phone PIN or password",
                },
            );
            wrap(
                out,
                "  ",
                &format!(
                    "Makes the {} key's {} the {}'s phone {} too, replacing any they had. The bundle holds only a hash of it, never the {} itself. It takes effect at once.",
                    role.as_str(),
                    kind.words(),
                    role.as_str(),
                    kind.words(),
                    kind.words(),
                ),
            );
            false
        }
        Body::KeyRemove {
            public_key,
            role: Role::Owner,
        } => {
            headline(out, "Remove an owner key");
            wrap(
                out,
                "  ",
                &format!(
                    "That key can no longer sign anything for this phone. The last owner key cannot be removed. {DELAY_NOTE} {PARTNER_NOTE}"
                ),
            );
            key_line(out, "Key", public_key, known);
            true
        }
        Body::Exit => {
            headline(out, "Remove QuitLock from the phone");
            wrap(
                out,
                "  ",
                &format!(
                    "QuitLock undoes all of its settings and stops being the device owner, so the phone is no longer protected. {DELAY_NOTE} Protection stays on meanwhile. {PARTNER_NOTE}"
                ),
            );
            true
        }
    }
}

/// Describe `bytes` as a bundle. `known` labels and checks signatures;
/// `now_ms` says whether it has expired.
pub fn summarise(bytes: &[u8], known: &[KnownKey], now_ms: u64) -> Result<Summary, String> {
    let (envelope, rest) = Envelope::decode(bytes).map_err(|e| e.to_string())?;
    let parsed: ParsedPayload =
        bundle::parse_payload(&envelope.payload).map_err(|e| e.to_string())?;
    let is_update = matches!(parsed.body, Body::Update { .. });
    let mut out = String::new();
    let mut apk_matches = None;
    let needs_partner = describe_body(
        &mut out,
        &parsed.body,
        if is_update { rest } else { &[] },
        known,
        &mut apk_matches,
    );
    if !rest.is_empty() && !is_update {
        warning(
            &mut out,
            &format!(
                "{} unexpected bytes follow the bundle; the phone will refuse it.",
                rest.len()
            ),
        );
    }

    let _ = writeln!(out);
    let row = |out: &mut String, label: &str, value: String| {
        let _ = writeln!(
            out,
            "  {}  {value}",
            paint(Paint::Dim, format!("{label:<11}"))
        );
    };
    row(&mut out, "For phone", hex::encode(parsed.device_id));
    row(&mut out, "Created", format_time(parsed.seq));
    let expired = now_ms >= parsed.expires;
    let state = if expired {
        paint(Paint::Red, "EXPIRED; the phone will refuse it")
    } else {
        format!("in {}", duration(parsed.expires - now_ms))
    };
    row(
        &mut out,
        "Expires",
        format!("{} ({state})", format_time(parsed.expires)),
    );

    // An enrolment carries the keys that are allowed to sign it.
    let mut keys: Vec<KnownKey> = Vec::new();
    if let Body::Enrol {
        owner_keys,
        partner_keys,
        ..
    } = &parsed.body
    {
        keys.extend(owner_keys.iter().map(|k| KnownKey {
            label: "owner key in this bundle".into(),
            public_key: *k,
        }));
        keys.extend(partner_keys.iter().map(|k| KnownKey {
            label: "partner key in this bundle".into(),
            public_key: *k,
        }));
    }

    row(
        &mut out,
        "Signatures",
        match envelope.signatures.len() {
            0 => match parsed.body {
                Body::Enrol { .. } => paint(
                    Paint::Red,
                    "none; the phone will refuse an unsigned enrolment",
                ),
                _ => paint(
                    Paint::Yellow,
                    "none: a draft, to be approved on the phone with a PIN or password",
                ),
            },
            n => n.to_string(),
        },
    );
    for sig in &envelope.signatures {
        let found = known
            .iter()
            .chain(keys.iter())
            .find(|k| bundle::key_id(&k.public_key) == sig.key_id);
        let verdict = match found {
            Some(k) if bundle::signature_is_valid(&envelope.payload, &k.public_key, sig) => {
                format!("{} valid ({})", paint(Paint::Green, "✓"), k.label)
            }
            Some(k) => format!("{} INVALID ({})", paint(Paint::Red, "✗"), k.label),
            None => format!(
                "{} cannot check: not a key on this computer (the phone checks it)",
                paint(Paint::Dim, "?")
            ),
        };
        let _ = writeln!(out, "    {}  {verdict}", id_fingerprint(&sig.key_id));
    }
    Ok(Summary {
        signer_ids: envelope.signatures.iter().map(|s| s.key_id).collect(),
        payload: parsed,
        expired,
        needs_partner,
        apk_matches,
        text: out,
    })
}

/// [summarise], as text only.
pub fn describe(bytes: &[u8], known: &[KnownKey], now_ms: u64) -> Result<String, String> {
    summarise(bytes, known, now_ms).map(|s| s.text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle::{BundleType, Payload};
    use ed25519_dalek::SigningKey;

    const NOW: u64 = 1_800_000_000_000;

    fn bundle_of(body_type: BundleType, body: Value, key: &SigningKey) -> Vec<u8> {
        let payload = Payload {
            bundle_type: body_type,
            device_id: [0xab; 16],
            seq: NOW - 60_000,
            expires: NOW + 86_400_000,
            body,
        };
        let mut envelope = Envelope::new(payload.encode().unwrap());
        envelope.sign(key);
        envelope.encode()
    }

    fn exit_bundle(key: &SigningKey) -> Vec<u8> {
        bundle_of(BundleType::Exit, Value::object::<String>([]), key)
    }

    fn config_bundle(proposed: &Config, replaces: Option<&Config>) -> Vec<u8> {
        let mut body = vec![("config", proposed.to_value())];
        if let Some(current) = replaces {
            body.push(("replaces", current.to_value()));
        }
        bundle_of(
            BundleType::Config,
            Value::object(body),
            &SigningKey::from_bytes(&[7; 32]),
        )
    }

    #[test]
    fn formats_times() {
        assert_eq!(format_time(0), "1970-01-01 00:00 UTC");
        assert_eq!(format_time(951_782_400_000), "2000-02-29 00:00 UTC");
        assert_eq!(format_time(NOW), "2027-01-15 08:00 UTC");
        assert_eq!(format_time(1_830_297_599_000), "2027-12-31 23:59 UTC");
    }

    #[test]
    fn wraps_at_word_boundaries() {
        let mut out = String::new();
        wrap(&mut out, "  ", &"word ".repeat(40));
        assert!(
            out.lines()
                .all(|l| l.len() <= 78 && l.starts_with("  word"))
        );
        assert_eq!(out.split_whitespace().count(), 40);
    }

    #[test]
    fn describes_action_and_signature_state() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let bytes = exit_bundle(&key);

        let summary = summarise(&bytes, &[], NOW).unwrap();
        assert!(summary.needs_partner && !summary.expired);
        let unknown = summary.text;
        assert!(unknown.contains("Remove QuitLock from the phone"));
        assert!(unknown.contains("abababab"));
        assert!(unknown.contains("in 24 h"));
        assert!(unknown.contains("cannot check"));

        let known = [KnownKey {
            label: "owner".into(),
            public_key: key.verifying_key().to_bytes(),
        }];
        assert!(
            describe(&bytes, &known, NOW)
                .unwrap()
                .contains("valid (owner)")
        );

        // Flip a bit in the signature: reported as invalid, never as valid.
        let mut bad = bytes.clone();
        let last = bad.len() - 1;
        bad[last] ^= 1;
        let text = describe(&bad, &known, NOW).unwrap();
        assert!(text.contains("INVALID (owner)") && !text.contains(" valid ("));

        let late = summarise(&bytes, &known, NOW + 2 * 86_400_000).unwrap();
        assert!(late.expired && late.text.contains("EXPIRED"));
    }

    #[test]
    fn a_config_that_names_what_it_replaces_shows_the_changes() {
        let current = Config::default_config();
        let mut looser = current.clone();
        looser.dns_host = "dns.example.org".into();
        looser.app_blocklist.insert("com.example.game".into());
        let summary = summarise(&config_bundle(&looser, Some(&current)), &[], NOW).unwrap();
        assert!(summary.needs_partner);
        assert!(summary.text.contains("2 changes"), "{}", summary.text);
        assert!(summary.text.contains("dns.example.org"));
        assert!(summary.text.contains("com.example.game"));
        assert!(summary.text.contains("long (24 hours)"));
        assert!(summary.text.contains("still has the config it replaces"));

        let mut tighter = current.clone();
        tighter.app_blocklist.insert("com.example.game".into());
        let summary = summarise(&config_bundle(&tighter, Some(&current)), &[], NOW).unwrap();
        assert!(!summary.needs_partner);
        assert!(summary.text.contains("1 change:") && summary.text.contains("applies at once"));

        let same = summarise(&config_bundle(&current, Some(&current)), &[], NOW).unwrap();
        assert!(same.text.contains("No changes"));
    }

    #[test]
    fn a_config_without_replaces_is_shown_in_full_and_treated_as_loosening() {
        let mut config = Config::default_config();
        config.app_blocklist.insert("com.example.game".into());
        let summary = summarise(&config_bundle(&config, None), &[], NOW).unwrap();
        assert!(summary.needs_partner);
        assert!(
            summary
                .text
                .contains("does not say which config it replaces")
        );
        assert!(summary.text.contains("com.example.game"));
    }

    #[test]
    fn partner_and_key_bundles() {
        let owner = SigningKey::from_bytes(&[7; 32]);
        let partner = SigningKey::from_bytes(&[8; 32]).verifying_key().to_bytes();
        let body = |role: &str| {
            Value::object([
                ("public_key", Value::string(hex::encode(partner))),
                ("role", Value::string(role)),
            ])
        };
        let known = [KnownKey {
            label: "your key 'pat'".into(),
            public_key: partner,
        }];
        let add = summarise(
            &bundle_of(BundleType::KeyAdd, body("partner"), &owner),
            &known,
            NOW,
        )
        .unwrap();
        assert!(add.needs_partner);
        assert!(add.text.contains("Enrol a partner") && add.text.contains("(your key 'pat')"));
        assert!(add.text.contains(&fingerprint(&partner)));
        let remove = summarise(
            &bundle_of(
                BundleType::PartnerRemove,
                Value::object::<String>([]),
                &owner,
            ),
            &known,
            NOW,
        )
        .unwrap();
        assert!(remove.needs_partner && remove.text.contains("Remove the partner"));
        let old_remove = summarise(
            &bundle_of(BundleType::KeyRemove, body("partner"), &owner),
            &known,
            NOW,
        )
        .unwrap();
        assert!(old_remove.text.contains("partner remove"));
        let secret = summarise(
            &bundle_of(
                BundleType::PhoneSecret,
                crate::phone_secret::Hashed::with_salt("1234567890", &[1; 16])
                    .unwrap()
                    .body(Role::Partner),
                &owner,
            ),
            &[],
            NOW,
        )
        .unwrap();
        assert!(!secret.needs_partner && secret.text.contains("partner's phone PIN too"));
        let add_owner = summarise(
            &bundle_of(BundleType::KeyAdd, body("owner"), &owner),
            &[],
            NOW,
        )
        .unwrap();
        assert!(add_owner.needs_partner && add_owner.text.contains("Add another owner key"));
    }

    #[test]
    fn an_update_checks_the_attached_apk() {
        let apk = b"not really an apk".to_vec();
        let hash: [u8; 32] = sha2::Sha256::digest(&apk).into();
        let body = Value::object([
            ("apk_sha256", Value::string(hex::encode(hash))),
            ("apk_size", Value::Int(apk.len() as u64)),
        ]);
        let bundle = bundle_of(BundleType::Update, body, &SigningKey::from_bytes(&[7; 32]));

        let bare = summarise(&bundle, &[], NOW).unwrap();
        assert_eq!(bare.apk_matches, None);
        assert!(bare.text.contains("not attached"));

        let good = summarise(&[bundle.as_slice(), &apk].concat(), &[], NOW).unwrap();
        assert_eq!(good.apk_matches, Some(true));
        // Matches the hash, but is no APK: the signer cannot be read.
        assert!(good.text.contains("signer cannot be read"));

        let other = summarise(
            &[bundle.as_slice(), b"something else entirely"].concat(),
            &[],
            NOW,
        )
        .unwrap();
        assert_eq!(other.apk_matches, Some(false));
        assert!(other.text.contains("not the one that was signed"));
    }

    #[test]
    fn fingerprints_are_four_groups_of_the_key_id() {
        let key = SigningKey::from_bytes(&[7; 32]).verifying_key().to_bytes();
        let print = fingerprint(&key);
        assert_eq!(print.len(), 19);
        assert_eq!(
            print.replace(' ', ""),
            hex::encode_upper(&bundle::key_id(&key)[..8])
        );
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
            "/../../protocol/vectors/bundles.json"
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
                        | "config_replaces_not_an_object"
                        | "enrol_rule_without_partners"
                        | "enrol_rule_does_not_fit"
                        | "enrol_duplicate_partner_key"
                        | "rule_malformed"
                        | "phone_secret_weak_parameters"
                        | "group_seventeen_signatures",
                    _
                ) | (_, Some("unsupported_version" | "unsupported_type"))
            );
            assert_eq!(result.is_err(), unparseable, "{name}: {result:?}");
        }
    }
}
