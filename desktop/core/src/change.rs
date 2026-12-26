//! Changing the phone's settings: what a proposed config changes, whether
//! it tightens, and what the phone will do with it. The phone's own
//! classifier decides; this mirrors it so the person knows beforehand
//! (docs/src/design/config.md, ConfigActivity on the phone).

use ed25519_dalek::SigningKey;

use crate::Error;
use crate::bundle::BundleType;
use crate::cjson::Value;
use crate::config::{self, Change, Config};
use crate::link::Link;
use crate::phone::{self, Effect, Sealed};
use crate::rule::Rule;
use crate::status::PhoneStatus;

/// A config change, worked out against the phone's current settings.
#[derive(Debug, Clone)]
pub struct ConfigPlan {
    pub changes: Vec<Change>,
    /// Every change tightens (the phone applies it at once on an armed phone).
    pub tightening: bool,
    pub armed: bool,
    /// In partner mode, loosening needs the partner's approval as well.
    pub needs_partner: bool,
    /// Loosening an armed phone: ask "Send it?" first.
    pub ask_first: bool,
    /// Check the DNS filter host answers before sending: the phone switches
    /// to it when arming (unarmed) or at once (armed, a new host).
    pub check_dns: bool,
    /// The phone's delay, in words.
    pub delay_text: String,
    /// The bundle body: the new config and the one it replaces.
    pub body: Value,
    /// The phone's partners' rule and how many partners there are; none in solo mode.
    pub rule: Option<(Rule, u64)>,
}

/// Plan the change from `current` (and `current_raw`, exactly as the phone
/// sent it, which the bundle names in `replaces`) to `proposed`.
pub fn plan_config(
    armed: bool,
    partnered: bool,
    current_raw: Value,
    current: &Config,
    proposed: &Config,
) -> ConfigPlan {
    let changes = config::diff(current, proposed);
    let tightening = changes.iter().all(|c| c.tightening);
    ConfigPlan {
        tightening,
        armed,
        needs_partner: !tightening && partnered,
        ask_first: armed && !tightening,
        check_dns: !armed || proposed.dns_host != current.dns_host,
        delay_text: current.delay_text(),
        body: Value::object([("config", proposed.to_value()), ("replaces", current_raw)]),
        rule: partnered.then(|| (Rule::default(), 1)),
        changes,
    }
}

impl ConfigPlan {
    /// Nothing differs: nothing to send.
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// The same plan under the phone's own rule (from its status), so the
    /// outcome names the partners it needs.
    pub fn under(mut self, status: &PhoneStatus) -> ConfigPlan {
        if let Some(rule) = status.rule_in_force() {
            self.rule = Some((rule, (status.partner_keys.len() as u64).max(1)));
        }
        self
    }

    /// Enough partners could make it apply at once: worth collecting their
    /// signatures in a file before sending, since sending starts the delay.
    pub fn at_once_possible(&self) -> bool {
        self.armed && self.needs_partner && matches!(self.rule, Some((r, _)) if r.at_once > 0)
    }

    /// What will happen once it is sent, in a sentence.
    pub fn outcome_text(&self) -> String {
        if !self.armed {
            "The phone is not armed, so nothing is enforced yet and this applies as soon as the phone accepts it.".into()
        } else if self.tightening {
            "Every change tightens, so this applies at once.".into()
        } else if let (true, Some((rule, partners))) = (self.needs_partner, self.rule) {
            let mut lines = rule.describe(
                Some(partners),
                &format!("out the phone's delay ({})", self.delay_text),
            );
            lines.truncate(if rule.at_once > 0 { 2 } else { 1 });
            let mut text = format!(
                "At least one change loosens. {} Until it applies, it can be cancelled on the phone.",
                lines.join(" ")
            );
            if rule.at_once > 0 {
                text.push_str(" Sending starts the delay; to have it apply at once, save it for your partners to sign first.");
            }
            text
        } else {
            format!(
                "At least one change loosens, so the whole change waits out the phone's delay ({}), and can be cancelled on the phone until then.",
                self.delay_text
            )
        }
    }
}

/// Why the phone would refuse this change now, if it would: anything while
/// another change waits for approval, and loosening while one counts down.
pub fn refusal(status: &PhoneStatus, plan: &ConfigPlan) -> Option<&'static str> {
    if status.waiting.is_some() {
        Some(
            "A change is already waiting for approval on the phone. Approve it or cancel it there first: until then, nothing else can be sent.",
        )
    } else if status.pending.is_some() && status.armed() && !plan.tightening {
        Some(
            "This loosens protection, so the phone would refuse it while another change counts down. Cancel that one on the phone first, or keep only changes that tighten.",
        )
    } else {
        None
    }
}

/// Plan `proposed` against the phone's settings and seal it, signed by `key`
/// (none: a draft), without sending it. No bundle when nothing differs.
/// Refuses what the phone would refuse now. What the phone's app does not
/// know is left out ([`Config::for_phone`]).
pub fn prepare_config(
    link: &mut Link,
    key: Option<&SigningKey>,
    proposed: &Config,
) -> Result<(ConfigPlan, Option<Sealed>), Error> {
    let proposed = &proposed.for_phone(&link.session.hello);
    let (current_raw, current) = phone::pull_config_raw(link)?;
    let raw_status = link.session.request("status")?;
    let status = PhoneStatus::parse(&raw_status);
    let plan = plan_config(
        status.armed(),
        status.partnered(),
        current_raw,
        &current,
        proposed,
    )
    .under(&status);
    if plan.is_empty() {
        return Ok((plan, None));
    }
    if let Some(why) = refusal(&status, &plan) {
        return Err(why.into());
    }
    if key.is_none() {
        phone::check_draft_allowed(&raw_status)?;
    }
    let sealed = phone::seal(
        phone::device_id_of(&link.session.hello)?,
        key,
        BundleType::Config,
        plan.body.clone(),
        plan.needs_partner,
    )?;
    Ok((plan, Some(sealed)))
}

/// What became of a config sent to the phone.
pub struct ConfigSent {
    pub plan: ConfigPlan,
    /// None when nothing differed, so nothing was sent.
    pub effect: Option<Effect>,
    /// The phone was asked for its settings afterwards and reported exactly these.
    pub verified: bool,
    /// The bundle, for a partner who approves from a file.
    pub sealed: Option<Sealed>,
}

/// Plan `proposed` against the phone's settings, sign it with `key` (none:
/// a draft, approved on the phone), send it, and read it back when it
/// applied at once. Refuses what the phone would refuse, before sending.
pub fn send_config(
    link: &mut Link,
    key: Option<&SigningKey>,
    proposed: &Config,
) -> Result<ConfigSent, Error> {
    // As prepare_config sends it, so the read-back compares the same config.
    let proposed = &proposed.for_phone(&link.session.hello);
    let (plan, sealed) = prepare_config(link, key, proposed)?;
    let Some(sealed) = sealed else {
        return Ok(ConfigSent {
            plan,
            effect: None,
            verified: true,
            sealed: None,
        });
    };
    let effect = phone::effect(&phone::send(link, &sealed, None)?)?;
    let verified = if effect == Effect::Applied {
        phone::verify_config(link, proposed)?;
        true
    } else {
        false
    };
    Ok(ConfigSent {
        plan,
        effect: Some(effect),
        verified,
        sealed: Some(sealed),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::{Pending, Waiting};

    fn plan(armed: bool, partnered: bool, edit: impl FnOnce(&mut Config)) -> ConfigPlan {
        let current = Config::default_config();
        let mut proposed = current.clone();
        edit(&mut proposed);
        plan_config(armed, partnered, current.to_value(), &current, &proposed)
    }

    #[test]
    fn nothing_changed() {
        assert!(plan(true, false, |_| {}).is_empty());
    }

    /// What `prepare_config` would send a phone whose app is `version`,
    /// with no fallback filter, asked to add one.
    fn prepared_for(version: &str) -> (ConfigPlan, Option<Sealed>) {
        use crate::fake_phone;
        use crate::session::FrameType;
        let current = Config {
            dns_fallback: None,
            ..Config::default_config()
        };
        let proposed = Config {
            dns_fallback: Some("filter.example.net".into()),
            ..current.clone()
        };
        let hello = fake_phone::hello("000102030405060708090a0b0c0d0e0f").replace(
            r#""app_version":"1.0.0""#,
            &format!(r#""app_version":"{version}""#),
        );
        let config_json = String::from_utf8(current.to_value().encode().unwrap()).unwrap();
        let (mut link, _phone) = fake_phone::connect(&[
            (FrameType::Hello, hello),
            (
                FrameType::Response,
                format!(r#"{{"config":{config_json}}}"#),
            ),
            (
                FrameType::Response,
                r#"{"mode":"solo","state":"unarmed"}"#.into(),
            ),
        ]);
        let key = SigningKey::from_bytes(&[3; 32]);
        prepare_config(&mut link, Some(&key), &proposed).unwrap()
    }

    /// 1.0.0-rc1 and rc2 would keep a fallback as an unknown key, and count
    /// every later change as loosening: it is left out for them.
    #[test]
    fn a_fallback_is_left_out_for_an_app_that_does_not_know_it() {
        let (plan, sealed) = prepared_for("1.0.0-rc2");
        assert!(plan.is_empty() && sealed.is_none());

        let (plan, sealed) = prepared_for("1.0.0");
        assert_eq!(plan.changes.len(), 1);
        assert!(plan.changes[0].text.contains("fallback DNS filter"));
        assert!(!plan.tightening && sealed.is_some());
    }

    /// The same for Wi-Fi, which a phone that sends no `wifi_key` lacks.
    #[test]
    fn wifi_is_left_out_for_an_app_that_does_not_know_it() {
        let older = crate::fake_phone::parsed_hello();
        let newer = crate::session::Hello {
            wifi_key: Some([1; 32]),
            ..older.clone()
        };
        let wanted = Config {
            wifi: true,
            ..Config::default_config()
        };
        assert!(!wanted.for_phone(&older).wifi);
        assert!(wanted.for_phone(&newer).wifi);
        assert_eq!(crate::config::left_out_notes(&older, &wanted).len(), 1);
        assert!(crate::config::left_out_notes(&newer, &wanted).is_empty());
    }

    #[test]
    fn the_rule_says_who_must_approve() {
        let loosen = |c: &mut Config| c.dns_host = "other.example.org".into();
        let one = plan(true, true, loosen);
        assert!(one.outcome_text().contains("you and your partner"));
        assert!(!one.at_once_possible());

        let status = PhoneStatus {
            mode: "partner".into(),
            partner_keys: vec![[1; 32], [2; 32]],
            rule: Some(Rule {
                delayed: 1,
                at_once: 2,
                tighten: 0,
            }),
            ..PhoneStatus::default()
        };
        let two = plan(true, true, loosen).under(&status);
        let text = two.outcome_text();
        assert!(text.contains("any 1 partner"), "{text}");
        assert!(
            text.contains("With you and both partners, it applies at once."),
            "{text}"
        );
        assert!(
            text.contains("save it for your partners to sign first"),
            "{text}"
        );
        assert!(two.at_once_possible());
        // Tightening needs no partner, and an unarmed phone applies at once anyway.
        assert!(
            !plan(true, true, |c| {
                c.app_blocklist.insert("com.example.x".into());
            })
            .under(&status)
            .at_once_possible()
        );
        assert!(!plan(false, true, loosen).under(&status).at_once_possible());
    }

    #[test]
    fn tightening_applies_at_once() {
        let p = plan(true, true, |c| {
            c.app_blocklist.insert("com.example.game".into());
        });
        assert!(p.tightening && !p.needs_partner && !p.ask_first && !p.check_dns);
        assert!(p.outcome_text().contains("at once"));
    }

    #[test]
    fn loosening_waits_and_needs_the_partner() {
        let p = plan(true, true, |c| c.force_safesearch = !c.force_safesearch);
        // Whichever way SafeSearch went, compare with the classifier.
        if !p.tightening {
            assert!(p.needs_partner && p.ask_first);
            assert!(p.outcome_text().contains("needs you and your partner"));
        }
        let p = plan(true, false, |c| c.dns_host = "other.example".into());
        assert!(!p.tightening && !p.needs_partner && p.ask_first && p.check_dns);
        assert!(p.outcome_text().contains("waits out"));
    }

    #[test]
    fn unarmed_checks_the_dns_host_and_applies() {
        let p = plan(false, false, |c| c.dns_host = "other.example".into());
        assert!(p.check_dns && !p.ask_first);
        assert!(p.outcome_text().contains("not armed"));
    }

    #[test]
    fn the_phone_would_refuse() {
        let loosen = plan(true, false, |c| c.dns_host = "other.example".into());
        let tighten = plan(true, false, |c| {
            c.app_blocklist.insert("com.example.game".into());
        });
        let mut status = PhoneStatus {
            state: "armed".into(),
            ..PhoneStatus::default()
        };
        assert!(refusal(&status, &loosen).is_none());
        status.pending = Some(Pending {
            kind: "exit".into(),
            remaining_ms: None,
            deadline: None,
        });
        assert!(refusal(&status, &loosen).is_some());
        assert!(refusal(&status, &tighten).is_none());
        status.pending = None;
        status.waiting = Some(Waiting {
            kind: "config".into(),
            approved: vec![],
            needs: vec!["partner".into()],
            expires: None,
            approved_partners: vec![],
            partners_needed: 1,
        });
        assert!(refusal(&status, &tighten).is_some());
    }
}
