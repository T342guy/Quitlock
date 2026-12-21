//! Working with a connected phone: what it reports, and the signed bundles
//! that change it (docs/src/protocol/bundles.md). Everything read over a
//! connection is unsigned and for display; everything that changes the
//! phone is a bundle it verifies itself.

use std::path::PathBuf;

use ed25519_dalek::SigningKey;

use crate::bundle::{self, Body, BundleType, Envelope, Payload, Role};
use crate::cjson::Value;
use crate::config::Config;
use crate::inspect::{self, KnownKey, Summary};
use crate::keystore::Entry;
use crate::link::Link;
use crate::rule::Rule;
use crate::session::{self, BundleResult, Hello};
use crate::{Error, files};

pub const DAY_MS: u64 = 24 * 60 * 60 * 1000;
/// How long a bundle waiting for the partner's signature stays valid. The
/// partner needs time to answer; an approval cannot outlive this.
pub const PARTNER_DAYS: u64 = 7;

/// Which kind of phone lock a role has (`pin` or `password`),
/// from a status answer. Only the kind: the phone never sends the PIN or
/// password itself.
pub fn phone_lock_kind(status: &Value, role: &str) -> Option<String> {
    match status.get("phone_secrets")?.get(role)? {
        Value::String(kind) => Some(kind.clone()),
        _ => None,
    }
}

/// The config the phone reports. Unsigned, like everything read over a connection.
pub fn pull_config(link: &mut Link) -> Result<Config, Error> {
    Ok(pull_config_raw(link)?.1)
}

/// The config the phone reports, also exactly as sent: a config bundle names
/// it in `replaces`, and the phone compares that by value.
pub fn pull_config_raw(link: &mut Link) -> Result<(Value, Config), Error> {
    let answer = link.session.request("config")?;
    let Some(config) = answer.get("config") else {
        return Err("this phone has no config yet; enrol it first with `quitlock enrol`".into());
    };
    let parsed = Config::from_value(config)
        .map_err(|e| format!("the phone reported a config this tool cannot read: {e}"))?;
    Ok((config.clone(), parsed))
}

/// Read the phone's settings back and check they are `expected`: the proof
/// that a change landed.
pub fn verify_config(link: &mut Link, expected: &Config) -> Result<(), Error> {
    if &pull_config(link)? != expected {
        return Err("the phone accepted the settings, but reports different ones when asked. Run `quitlock config pull` to see what it has.".into());
    }
    Ok(())
}

/// Enrolled owner keys, and the partner keys (none in solo mode).
pub type EnrolledKeys = (Vec<[u8; 32]>, Vec<[u8; 32]>);

/// The keys the phone has enrolled, from its status.
pub fn enrolled_keys(link: &mut Link) -> Result<EnrolledKeys, Error> {
    enrolled_keys_in(&link.session.request("status")?)
}

/// The keys in a status answer.
pub fn enrolled_keys_in(status: &Value) -> Result<EnrolledKeys, Error> {
    let key = |value: &Value| -> Option<[u8; 32]> {
        match value {
            Value::String(text) => hex::decode(text).ok()?.try_into().ok(),
            _ => None,
        }
    };
    let Some(Value::Array(owners)) = status.get("owner_keys") else {
        return Err(
            "the phone does not report its keys; update QuitLock on the phone first".into(),
        );
    };
    let owners = owners
        .iter()
        .map(|v| key(v).ok_or("the phone reported a malformed key"))
        .collect::<Result<Vec<_>, _>>()?;
    let partners = match status.get("partner_keys") {
        Some(Value::Array(keys)) => keys
            .iter()
            .map(|v| key(v).ok_or("the phone reported a malformed partner key"))
            .collect::<Result<Vec<_>, _>>()?,
        Some(_) => return Err("the phone reported malformed partner keys".into()),
        None => Vec::new(),
    };
    Ok((owners, partners))
}

/// The phone's device ID, from its hello.
pub fn device_id_of(hello: &Hello) -> Result<[u8; bundle::DEVICE_ID_LEN], Error> {
    let mut device_id = [0u8; bundle::DEVICE_ID_LEN];
    hex::decode_to_slice(&hello.device_id, &mut device_id)
        .map_err(|_| "the phone reported a malformed device ID")?;
    Ok(device_id)
}

/// A new random device ID, for a phone enrolled for the first time.
pub fn new_device_id() -> Result<[u8; bundle::DEVICE_ID_LEN], Error> {
    let mut device_id = [0u8; bundle::DEVICE_ID_LEN];
    getrandom::fill(&mut device_id).map_err(|_| "could not get random bytes")?;
    Ok(device_id)
}

/// Whether the phone has keys, so it can take signed changes.
pub fn has_keys(hello: &Hello) -> bool {
    hello.state != "not_owner" && hello.mode != "none"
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

/// `["owner","partner"]` as "the owner and the partner".
pub fn roles(list: &[String]) -> String {
    let names: Vec<&str> = list
        .iter()
        .map(|r| {
            if r == "partner" {
                "the partner"
            } else {
                "the owner"
            }
        })
        .collect();
    match names.as_slice() {
        [] => "nobody".to_string(),
        [one] => one.to_string(),
        many => many.join(" and "),
    }
}

/// What became of a bundle the phone took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Applied at once.
    Applied,
    /// Counting down; it can be cancelled on the phone until `deadline`.
    Delayed { deadline: Option<u64> },
    /// Waiting on the phone for approval by these roles.
    Waiting { needs: Vec<String> },
}

/// The phone's answer: what happened, or why it refused (an error).
pub fn effect(result: &BundleResult) -> Result<Effect, Error> {
    if !result.accepted() {
        return Err(format!(
            "the phone refused the bundle ({}): {}",
            result.code,
            explain(&result.code)
        )
        .into());
    }
    Ok(match result.effect.as_deref() {
        Some("delayed") => Effect::Delayed {
            deadline: result.deadline_ms,
        },
        Some("waiting") => Effect::Waiting {
            needs: result.needs.clone(),
        },
        _ => Effect::Applied,
    })
}

/// One line on what happened, for a person.
pub fn effect_text(effect: &Effect) -> String {
    match effect {
        Effect::Applied => "Accepted and applied.".into(),
        Effect::Delayed {
            deadline: Some(deadline),
        } => format!(
            "Accepted. It takes effect after the phone's delay, at about {}. It can be cancelled on the phone until then.",
            inspect::format_time(*deadline)
        ),
        Effect::Delayed { deadline: None } => {
            "Accepted. It takes effect after the phone's delay.".into()
        }
        Effect::Waiting { needs } => format!(
            "Received. It waits on the phone for approval by {}.",
            roles(needs)
        ),
    }
}

/// What a command signs.
pub struct Outgoing<'a> {
    pub bundle_type: BundleType,
    pub body: Value,
    /// For an update: the APK, sent after the bundle.
    pub apk: Option<&'a [u8]>,
    /// The phone is in partner mode and this action needs the partner's
    /// approval: it waits on the phone, and a file is also written for a
    /// partner who approves remotely.
    pub needs_partner: bool,
    /// Loosening: ask "Send it?" first.
    pub ask_first: bool,
}

/// A bundle signed (or, for a draft, not) for one phone.
pub struct Sealed {
    /// The envelope, without any APK.
    pub bytes: Vec<u8>,
    pub created: u64,
    /// Valid for 7 days (a partner or the phone must approve it) instead of 24 hours.
    pub lasts_long: bool,
}

impl Sealed {
    /// What goes into a file: the envelope, then the APK of an update.
    pub fn with_apk(&self, apk: Option<&[u8]>) -> Vec<u8> {
        match apk {
            Some(apk) => [self.bytes.as_slice(), apk].concat(),
            None => self.bytes.clone(),
        }
    }

    /// `24 hours` or `7 days`.
    pub fn lifetime_text(&self) -> &'static str {
        if self.lasts_long {
            "7 days"
        } else {
            "24 hours"
        }
    }
}

/// A draft is approved on the phone with the owner's phone PIN or password;
/// an error when the phone has none.
pub fn check_draft_allowed(status: &Value) -> Result<(), Error> {
    if phone_lock_kind(status, "owner").is_none() {
        return Err("a draft is approved on the phone with your phone PIN or password, and this phone has none. Send your key's PIN or password to the phone with `quitlock phone-secret send` (People in the desktop app), or sign with your key instead (leave out --draft).".into());
    }
    Ok(())
}

/// Make the bundle for `outgoing`, for the phone with `device_id`, signed
/// with `key` (none: a draft, approved on the phone).
pub fn seal(
    device_id: [u8; bundle::DEVICE_ID_LEN],
    key: Option<&SigningKey>,
    bundle_type: BundleType,
    body: Value,
    needs_partner: bool,
) -> Result<Sealed, Error> {
    let created = files::now_ms()?;
    let lasts_long = needs_partner || key.is_none();
    let payload = Payload {
        bundle_type,
        device_id,
        seq: created,
        expires: created
            + if lasts_long {
                PARTNER_DAYS * DAY_MS
            } else {
                DAY_MS
            },
        body,
    };
    let mut envelope = Envelope::new(payload.encode()?);
    if let Some(key) = key {
        envelope.sign(key);
    }
    let bytes = envelope.encode();
    // The type, size and signer only: the body may hold the person's lists.
    tracing::debug!(
        bundle = bundle_type.as_str(),
        seq = created,
        bytes = bytes.len(),
        signer = key
            .map(|k| inspect::fingerprint(&k.verifying_key().to_bytes()))
            .unwrap_or_else(|| "none (draft)".into()),
        "bundle sealed"
    );
    Ok(Sealed {
        bytes,
        created,
        lasts_long,
    })
}

/// The default file name for a bundle a partner approves remotely.
pub fn bundle_file_name(bundle_type: BundleType, created: u64) -> PathBuf {
    PathBuf::from(format!(
        "quitlock-{}-{}.qlb",
        bundle_type.as_str().replace('_', "-"),
        files::compact_time(created)
    ))
}

/// Send a sealed bundle (and an update's APK) and read what happened.
pub fn send(link: &mut Link, sealed: &Sealed, apk: Option<&[u8]>) -> Result<BundleResult, Error> {
    let started = std::time::Instant::now();
    let result = link.session.send_bundle(&sealed.bytes, apk);
    let ms = started.elapsed().as_millis() as u64;
    match &result {
        Ok(r) => tracing::info!(
            bytes = sealed.bytes.len(),
            apk_bytes = apk.map_or(0, <[u8]>::len),
            code = %r.code,
            effect = r.effect.as_deref().unwrap_or("-"),
            ms,
            "bundle sent"
        ),
        Err(e) => tracing::warn!(bytes = sealed.bytes.len(), ms, error = %e, "bundle not sent"),
    }
    Ok(result?)
}

/// Send [hashed] as [role]'s phone PIN or password, signed by [key], to the
/// phone with [device_id] ([`crate::phone_secret`]). The device ID is given,
/// not read from the hello: right after an enrolment the hello still shows
/// the phone as it was before.
pub fn send_phone_secret(
    link: &mut Link,
    key: &SigningKey,
    device_id: [u8; bundle::DEVICE_ID_LEN],
    role: crate::bundle::Role,
    hashed: &crate::phone_secret::Hashed,
) -> Result<(), Error> {
    let sealed = seal(
        device_id,
        Some(key),
        BundleType::PhoneSecret,
        hashed.body(role),
        false,
    )?;
    effect(&send(link, &sealed, None)?)?;
    Ok(())
}

/// The body of `key_add` and `key_remove`.
pub fn key_body(public_key: &[u8; 32], role: &str) -> Value {
    Value::object([
        ("public_key", Value::string(hex::encode(public_key))),
        ("role", Value::string(role)),
    ])
}

/// An `enrol` bundle: `owner` becomes the owner key (and `partners` the
/// partners', with `rule` when it is not the default), with `config`,
/// signed by the owner key.
pub fn enrol_bundle(
    owner: &SigningKey,
    partners: &[[u8; 32]],
    rule: Option<Rule>,
    device_id: [u8; bundle::DEVICE_ID_LEN],
    config: &Config,
) -> Result<Vec<u8>, Error> {
    if partners.len() as u64 > crate::rule::MAX_PARTNERS {
        return Err("a phone has at most 10 partners".into());
    }
    if let Some(rule) = rule
        && !rule.fits(partners.len() as u64)
    {
        return Err("the rule asks for more partners than there are".into());
    }
    let mut body = vec![
        ("device_id", Value::string(hex::encode(device_id))),
        (
            "owner_keys",
            Value::strings([hex::encode(owner.verifying_key().to_bytes())]),
        ),
        ("config", config.to_value()),
    ];
    if !partners.is_empty() {
        body.push((
            "partner_keys",
            Value::strings(partners.iter().map(hex::encode)),
        ));
        if let Some(rule) = rule.filter(|r| *r != Rule::default()) {
            body.push(("rule", rule.to_value()));
        }
    }
    let created = files::now_ms()?;
    let payload = Payload {
        bundle_type: BundleType::Enrol,
        device_id,
        seq: created,
        expires: created + DAY_MS,
        body: Value::object(body),
    };
    let mut envelope = Envelope::new(payload.encode()?);
    envelope.sign(owner);
    Ok(envelope.encode())
}

/// A `key_add` for `key` as the partner, signed by that key itself to prove it is held.
pub fn partner_key_add(
    key: &SigningKey,
    device_id: [u8; bundle::DEVICE_ID_LEN],
    created: u64,
    expires: u64,
) -> Result<Vec<u8>, Error> {
    let payload = Payload {
        bundle_type: BundleType::KeyAdd,
        device_id,
        seq: created,
        expires,
        body: key_body(&key.verifying_key().to_bytes(), "partner"),
    };
    let mut envelope = Envelope::new(payload.encode()?);
    envelope.sign(key);
    Ok(envelope.encode())
}

/// A reply from `partner join`: a `key_add` partner, signed by the key it adds.
pub fn check_reply(bytes: &[u8]) -> Result<([u8; 32], bundle::ParsedPayload), Error> {
    let not = "this is not a reply from `quitlock partner join`";
    let (envelope, rest) = Envelope::decode(bytes).map_err(|_| not)?;
    if !rest.is_empty() {
        return Err(not.into());
    }
    let parsed = bundle::parse_payload(&envelope.payload).map_err(|_| not)?;
    let Body::KeyAdd {
        public_key,
        role: Role::Partner,
    } = parsed.body
    else {
        return Err(not.into());
    };
    let own = bundle::key_id(&public_key);
    let proved = envelope
        .signatures
        .iter()
        .any(|s| s.key_id == own && bundle::signature_is_valid(&envelope.payload, &public_key, s));
    if !proved {
        return Err("the reply is not signed by the key it adds, so the phone would refuse it. Ask your partner to run `quitlock partner join` again.".into());
    }
    Ok((public_key, parsed))
}

/// The change waiting on the phone for approval, if any.
pub struct WaitingBundle {
    pub bytes: Vec<u8>,
    /// The roles still to approve.
    pub needs: Vec<String>,
}

/// Ask the phone for the change waiting for approval.
pub fn fetch_waiting(link: &mut Link) -> Result<Option<WaitingBundle>, Error> {
    let waiting = link.session.request("waiting")?;
    let Some(Value::String(hex_bundle)) = waiting.get("bundle") else {
        return Ok(None);
    };
    let bytes = hex::decode(hex_bundle).map_err(|_| "the phone sent a malformed waiting change")?;
    Ok(Some(WaitingBundle {
        bytes,
        needs: session::strings(&waiting, "needs"),
    }))
}

/// Describe a bundle for someone asked to approve it: keys on this computer
/// and the phone's owner keys are named.
pub fn summarise_for_approval(
    bytes: &[u8],
    local: Vec<KnownKey>,
    phone_owners: &[[u8; 32]],
) -> Result<Summary, Error> {
    let mut known = local;
    known.extend(phone_owners.iter().map(|k| KnownKey {
        label: "an owner key on the phone".into(),
        public_key: *k,
    }));
    Ok(inspect::summarise(bytes, &known, files::now_ms()?)?)
}

/// Why the phone cannot take another partner key now, if it cannot: it has
/// the most it may, or its one partner has a phone PIN or password, which
/// would not say whose it is.
pub fn another_partner_refusal(status: &crate::status::PhoneStatus) -> Option<&'static str> {
    if status.partner_keys.len() as u64 >= crate::rule::MAX_PARTNERS {
        Some("this phone has 10 partners, the most it can have. Remove one first.")
    } else if !status.partner_keys.is_empty() && status.partner_lock.is_some() {
        Some(
            "the phone's partner has a phone PIN or password, which belongs to one partner. The partner removes it first, on the phone (People, Remove the partner's phone PIN or password), and then another partner can join.",
        )
    } else {
        None
    }
}

/// Why `partner` must not sign `summary`, if they must not.
pub fn approval_refusal(summary: &Summary, partner: &Entry) -> Option<String> {
    if summary.expired {
        return Some(
            "this has expired, and the phone would refuse it. Ask the owner to make it again."
                .into(),
        );
    }
    if summary
        .signer_ids
        .contains(&bundle::key_id(&partner.public_key))
    {
        return Some(format!(
            "this already carries the signature of your key '{}'",
            partner.name
        ));
    }
    if matches!(summary.payload.body, Body::Enrol { .. }) {
        return Some("an enrolment does not take a partner's signature".into());
    }
    if summary.apk_matches == Some(false) {
        return Some(
            "the APK in this file is not the one the owner signed; do not approve it".into(),
        );
    }
    None
}

/// How an enrolment went.
pub enum Enrolled {
    /// The key and settings are on the phone, read back to check.
    Fresh { armed: bool },
    /// A new key replaced the old ones (the phone was waiting to pair); the
    /// phone kept its settings.
    RePaired { armed: bool },
    /// The key was enrolled already, so the settings went as a config change.
    Updated(crate::change::ConfigSent),
}

/// Enrol `signer` as the owner key with `config` (and a partner key), on a
/// phone that is device owner. A phone that already has this key gets the
/// settings as a config change; one with other keys is refused.
///
/// [phone_secret], the key's PIN or password hashed, becomes the owner's phone
/// PIN or password right after a fresh enrolment or re-pair, which clear it,
/// and on a phone enrolled with this key already, which may lack one (a
/// setup tried again after the phone took the key but not the PIN).
pub fn enrol(
    link: &mut Link,
    signer: &crate::keys::Signer,
    partners: &[[u8; 32]],
    rule: Option<Rule>,
    config: &Config,
    phone_secret: Option<&crate::phone_secret::Hashed>,
) -> Result<Enrolled, Error> {
    let hello = link.session.hello.clone();
    if hello.state == "not_owner" {
        return Err("QuitLock is installed on the phone but is not the device owner yet. Finish setting it up first.".into());
    }
    let armed = hello.state == "armed";
    if hello.mode != "none" && !hello.pairing {
        let (owners, _) = enrolled_keys(link)?;
        if !owners.contains(&signer.entry.public_key) {
            return Err(format!("this phone already has keys enrolled, and your key '{}' is not one of them. To replace them (for example, a lost key), tap \"Pair a new key\" on the phone first.", signer.entry.name).into());
        }
        // Only the settings go, as a config change: partners and a rule
        // would be silently left out.
        if !partners.is_empty() || rule.is_some() {
            return Err("this phone is enrolled with your key already, so enrolling again cannot add partners or set their rule. Add a partner with `quitlock partner join` (or People in the desktop app), and change the rule with `quitlock partner rule`.".into());
        }
        let sent = crate::change::send_config(link, Some(&signer.key), config)?;
        if let Some(hashed) = phone_secret {
            send_phone_secret(
                link,
                &signer.key,
                device_id_of(&hello)?,
                crate::bundle::Role::Owner,
                hashed,
            )?;
        }
        return Ok(Enrolled::Updated(sent));
    }
    // A re-pair keeps the phone's config: while armed, a different one that
    // loosens would be refused, since the new keys must not skip the delay.
    // An older app gets no fallback filter, which it would keep as an
    // unknown key (Config::for_phone).
    let config = if hello.pairing {
        pull_config(link)?
    } else {
        config.for_phone(&hello.app_version)
    };
    let device_id = if hello.device_id.is_empty() {
        new_device_id()?
    } else {
        device_id_of(&hello)?
    };
    let bytes = enrol_bundle(&signer.key, partners, rule, device_id, &config)?;
    effect(&link.session.send_bundle(&bytes, None)?)?;
    verify_config(link, &config)?;
    if let Some(hashed) = phone_secret {
        send_phone_secret(
            link,
            &signer.key,
            device_id,
            crate::bundle::Role::Owner,
            hashed,
        )?;
    }
    Ok(if hello.pairing {
        Enrolled::RePaired { armed }
    } else {
        Enrolled::Fresh { armed }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enrolling_a_phone_that_has_the_key_still_sends_the_owners_phone_pin() {
        use crate::fake_phone;
        use crate::session::FrameType;
        let key = SigningKey::from_bytes(&[3; 32]);
        let public = key.verifying_key().to_bytes();
        let signer = crate::keys::Signer {
            entry: crate::keystore::Entry {
                name: "mine".into(),
                public_key: public,
                key_id: bundle::key_id(&public),
            },
            key,
        };
        let config = Config::default_config();
        let config_json = String::from_utf8(config.to_value().encode().unwrap()).unwrap();
        let status = format!(
            r#"{{"mode":"solo","owner_keys":["{}"],"state":"unarmed"}}"#,
            hex::encode(public)
        );
        let (mut link, phone) = fake_phone::connect(&[
            (
                FrameType::Hello,
                fake_phone::hello("000102030405060708090a0b0c0d0e0f"),
            ),
            (FrameType::Response, status.clone()),
            (
                FrameType::Response,
                format!(r#"{{"config":{config_json}}}"#),
            ),
            (FrameType::Response, status),
            (
                FrameType::Result,
                r#"{"code":"ok","effect":"immediate"}"#.into(),
            ),
        ]);
        let hashed = crate::phone_secret::Hashed::with_salt("7319", &[1; 16]).unwrap();
        let enrolled = enrol(&mut link, &signer, &[], None, &config, Some(&hashed)).unwrap();
        assert!(matches!(enrolled, Enrolled::Updated(ref sent) if sent.effect.is_none()));
        link.finish();
        let bundles: Vec<Vec<u8>> = phone
            .join()
            .unwrap()
            .into_iter()
            .filter(|(kind, _)| *kind == FrameType::Bundle as u8)
            .map(|(_, body)| body)
            .collect();
        assert_eq!(
            bundles.len(),
            1,
            "the settings were the same: only the PIN goes"
        );
        let (envelope, _) = Envelope::decode(&bundles[0]).unwrap();
        let payload = bundle::parse_payload(&envelope.payload).unwrap();
        assert!(matches!(
            payload.body,
            bundle::Body::PhoneSecret {
                role: crate::bundle::Role::Owner,
                ..
            }
        ));
    }

    #[test]
    fn roles_read_naturally() {
        assert_eq!(roles(&[]), "nobody");
        assert_eq!(roles(&["partner".into()]), "the partner");
        assert_eq!(
            roles(&["owner".into(), "partner".into()]),
            "the owner and the partner"
        );
    }

    #[test]
    fn effects_from_results() {
        let result = |code: &str, effect: Option<&str>| BundleResult {
            code: code.into(),
            effect: effect.map(str::to_string),
            deadline_ms: None,
            needs: vec!["partner".into()],
        };
        assert_eq!(effect(&result("ok", None)).unwrap(), Effect::Applied);
        assert!(matches!(
            effect(&result("ok", Some("waiting"))).unwrap(),
            Effect::Waiting { needs } if needs == ["partner"]
        ));
        let refused = effect(&result("expired", None)).unwrap_err().to_string();
        assert!(refused.contains("expired") && refused.contains("create it again"));
    }

    #[test]
    fn drafts_and_partner_bundles_last_a_week() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let one_day = seal(
            [1; 16],
            Some(&key),
            BundleType::Exit,
            Value::object::<String>([]),
            false,
        )
        .unwrap();
        assert_eq!(one_day.lifetime_text(), "24 hours");
        let draft = seal(
            [1; 16],
            None,
            BundleType::Exit,
            Value::object::<String>([]),
            false,
        )
        .unwrap();
        assert!(draft.lasts_long);
        let partner = seal(
            [1; 16],
            Some(&key),
            BundleType::Exit,
            Value::object::<String>([]),
            true,
        )
        .unwrap();
        assert_eq!(partner.lifetime_text(), "7 days");
        let (envelope, _) = Envelope::decode(&draft.bytes).unwrap();
        assert!(envelope.signatures.is_empty());
    }

    #[test]
    fn a_partner_reply_must_be_self_signed() {
        let key = SigningKey::from_bytes(&[9; 32]);
        let reply = partner_key_add(&key, [2; 16], 1000, 2000).unwrap();
        let (public_key, parsed) = check_reply(&reply).unwrap();
        assert_eq!(public_key, key.verifying_key().to_bytes());
        assert_eq!(parsed.device_id, [2; 16]);
        let other = SigningKey::from_bytes(&[10; 32]);
        let resigned = {
            let (mut envelope, _) = Envelope::decode(&reply).unwrap();
            envelope.signatures.clear();
            envelope.sign(&other);
            envelope.encode()
        };
        assert!(check_reply(&resigned).is_err());
    }
}
