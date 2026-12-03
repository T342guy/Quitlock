//! Changing the phone's settings: what a proposed config changes, whether
//! it tightens, and what the phone will do with it. The phone's own
//! classifier decides; this mirrors it so the person knows beforehand
//! (docs/src/design/config.md, ConfigActivity on the phone).

use ed25519_dalek::SigningKey;

use crate::bundle::BundleType;
use crate::cjson::Value;
use crate::config::{self, Change, Config};
use crate::link::Link;
use crate::phone::{self, Effect, Sealed};
use crate::status::PhoneStatus;
use crate::Error;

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
        changes,
    }
}

impl ConfigPlan {
    /// Nothing differs: nothing to send.
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// What will happen once it is sent, in a sentence.
    pub fn outcome_text(&self) -> String {
        if !self.armed {
            "The phone is not armed, so nothing is enforced yet and this applies as soon as the phone accepts it.".into()
        } else if self.tightening {
            "Every change tightens, so this applies at once.".into()
        } else if self.needs_partner {
            format!(
                "At least one change loosens, so your partner must approve it too; then it waits out the phone's delay ({}), and can be cancelled on the phone until then.",
                self.delay_text
            )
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
        Some("A change is already waiting for approval on the phone. Approve it or cancel it there first: until then, nothing else can be sent.")
    } else if status.pending.is_some() && status.armed() && !plan.tightening {
        Some("This loosens protection, so the phone would refuse it while another change counts down. Cancel that one on the phone first, or keep only changes that tighten.")
    } else {
        None
    }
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
    let (current_raw, current) = phone::pull_config_raw(link)?;
    let raw_status = link.session.request("status")?;
    let status = PhoneStatus::parse(&raw_status);
    let plan = plan_config(
        status.armed(),
        status.partnered(),
        current_raw,
        &current,
        proposed,
    );
    if plan.is_empty() {
        return Ok(ConfigSent {
            plan,
            effect: None,
            verified: true,
            sealed: None,
        });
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
            assert!(p.outcome_text().contains("partner must approve"));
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
        });
        assert!(refusal(&status, &tighten).is_some());
    }
}
