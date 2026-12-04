//! How many partners a phone's changes need (`docs/src/protocol/verification.md`,
//! "Who may do what"). The phone holds and enforces the rule; this mirrors it,
//! to build `rule` bundles and to say what a change will need.

use crate::cjson::Value;

/// At most this many partner keys on a phone.
pub const MAX_PARTNERS: u64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    /// Partners who, with the owner, let a loosening change apply after the delay. At least 1.
    pub delayed: u64,
    /// Partners who, with the owner, let it apply at once. 0: never.
    pub at_once: u64,
    /// Partners who may tighten the config without the owner. 0: they may not.
    pub tighten: u64,
}

/// 0 means never: larger than any number.
fn never(n: u64) -> u64 {
    if n == 0 {
        u64::MAX
    } else {
        n
    }
}

impl Default for Rule {
    /// Partner mode as it always was: you and one partner, then the delay.
    fn default() -> Rule {
        Rule {
            delayed: 1,
            at_once: 0,
            tighten: 0,
        }
    }
}

impl Rule {
    /// Whether `partners` partners can meet it.
    pub fn fits(&self, partners: u64) -> bool {
        (1..=partners).contains(&self.delayed)
            && (self.at_once == 0 || (self.delayed..=partners).contains(&self.at_once))
            && self.tighten <= partners
    }

    /// Every number brought within `partners`, as the phone does when partners leave.
    pub fn clamped_to(&self, partners: u64) -> Rule {
        // As the phone: tightening by no more partners than there are, even none.
        let tighten = self.tighten.min(partners);
        let partners = partners.max(1);
        let delayed = self.delayed.clamp(1, partners);
        Rule {
            delayed,
            at_once: if self.at_once == 0 {
                0
            } else {
                self.at_once.clamp(delayed, partners)
            },
            tighten,
        }
    }

    /// Whether `proposed` protects at least as much: such a change applies at
    /// once with the owner alone. Anything else waits out the delay, always.
    pub fn is_tightening_to(&self, proposed: &Rule) -> bool {
        proposed.delayed >= self.delayed
            && never(proposed.at_once) >= never(self.at_once)
            && never(proposed.tighten) <= never(self.tighten)
    }

    pub fn to_value(&self) -> Value {
        Value::object([
            ("at_once", Value::Int(self.at_once)),
            ("delayed", Value::Int(self.delayed)),
            ("tighten", Value::Int(self.tighten)),
        ])
    }

    /// A rule object as on the wire, with values that make sense on their own.
    pub fn parse(value: &Value) -> Option<Rule> {
        let Value::Object(map) = value else {
            return None;
        };
        if map.len() != 3 {
            return None;
        }
        let n = |k: &str| match map.get(k) {
            Some(Value::Int(n)) if *n <= MAX_PARTNERS => Some(*n),
            _ => None,
        };
        let rule = Rule {
            delayed: n("delayed")?,
            at_once: n("at_once")?,
            tighten: n("tighten")?,
        };
        rule.fits(MAX_PARTNERS).then_some(rule)
    }

    /// The rule in plain words, for `partners` partners (when known) and a
    /// delay said as `delay` ("24 hours", "out the delay").
    pub fn describe(&self, partners: Option<u64>, delay: &str) -> Vec<String> {
        let some = |n: u64| -> String {
            match (n, partners) {
                (1, Some(1)) => "your partner".into(),
                (n, Some(p)) if n == p && p == 2 => "both partners".into(),
                (n, Some(p)) if n == p => format!("all {p} partners"),
                (1, Some(_)) => "any 1 partner".into(),
                (n, Some(p)) => format!("any {n} of the {p} partners"),
                (1, None) => "1 partner".into(),
                (n, None) => format!("{n} partners"),
            }
        };
        let mut lines = vec![format!(
            "A change that loosens protection needs you and {}, then waits {delay}.",
            some(self.delayed)
        )];
        if self.at_once > 0 {
            lines.push(format!(
                "With you and {}, it applies at once.",
                some(self.at_once)
            ));
        }
        if self.tighten > 0 {
            lines.push(format!(
                "{} can add protection without you.",
                capitalise(&some(self.tighten))
            ));
        }
        lines
    }
}

fn capitalise(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(delayed: u64, at_once: u64, tighten: u64) -> Rule {
        Rule {
            delayed,
            at_once,
            tighten,
        }
    }

    #[test]
    fn what_fits() {
        assert!(Rule::default().fits(1));
        assert!(!Rule::default().fits(0));
        assert!(rule(1, 2, 2).fits(2));
        assert!(
            !rule(2, 1, 0).fits(2),
            "at once needs at least as many as delayed"
        );
        assert!(!rule(1, 3, 0).fits(2));
        assert!(!rule(0, 0, 0).fits(2));
        assert!(!rule(1, 0, 3).fits(2));
    }

    #[test]
    fn clamping_keeps_a_rule_possible() {
        assert_eq!(rule(3, 3, 3).clamped_to(2), rule(2, 2, 2));
        assert_eq!(rule(1, 0, 0).clamped_to(1), rule(1, 0, 0));
        assert_eq!(rule(2, 0, 1).clamped_to(1), rule(1, 0, 1));
    }

    #[test]
    fn stricter_and_weaker() {
        let now = rule(1, 2, 2);
        assert!(now.is_tightening_to(&rule(2, 2, 2)));
        assert!(
            now.is_tightening_to(&rule(1, 0, 2)),
            "never at once is strictest"
        );
        assert!(
            now.is_tightening_to(&rule(1, 2, 1)),
            "partners tightening more easily"
        );
        assert!(
            !now.is_tightening_to(&rule(1, 2, 0)),
            "partners no longer tightening"
        );
        assert!(
            !rule(1, 0, 0).is_tightening_to(&rule(1, 2, 0)),
            "at once is weaker"
        );
        assert!(!now.is_tightening_to(&rule(1, 1, 2)));
        assert!(now.is_tightening_to(&now));
    }

    #[test]
    fn wire_form() {
        let r = rule(1, 2, 0);
        assert_eq!(Rule::parse(&r.to_value()), Some(r));
        assert_eq!(
            String::from_utf8(r.to_value().encode().unwrap()).unwrap(),
            r#"{"at_once":2,"delayed":1,"tighten":0}"#
        );
        assert_eq!(Rule::parse(&rule(0, 0, 0).to_value()), None);
        assert_eq!(Rule::parse(&rule(1, 11, 0).to_value()), None);
    }

    #[test]
    fn in_words() {
        assert_eq!(
            Rule::default().describe(Some(1), "24 hours"),
            vec![
                "A change that loosens protection needs you and your partner, then waits 24 hours."
            ]
        );
        assert_eq!(
            rule(1, 2, 2).describe(Some(2), "24 hours"),
            vec![
                "A change that loosens protection needs you and any 1 partner, then waits 24 hours.",
                "With you and both partners, it applies at once.",
                "Both partners can add protection without you.",
            ]
        );
        assert_eq!(
            rule(2, 0, 0).describe(Some(3), "3 days")[0],
            "A change that loosens protection needs you and any 2 of the 3 partners, then waits 3 days."
        );
        assert_eq!(
            rule(1, 2, 0).describe(None, "out the delay")[1],
            "With you and 2 partners, it applies at once."
        );
    }
}
