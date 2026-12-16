//! Who has approved a change waiting on the phone: one mark for the owner
//! and one for each partner, and how many approvals it takes in all. The
//! desktop app draws it as the approval bar. It is counted from what the
//! phone reports and only shows that: the phone alone decides when a
//! change has the approvals it needs.

use crate::inspect::fingerprint;
use crate::status::Waiting;

/// Someone who may approve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    Owner,
    /// A partner, by key; None for one known only by a phone PIN or password.
    Partner(Option<[u8; 32]>),
}

/// One person, and whether they have approved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub who: Who,
    pub approved: bool,
}

impl Mark {
    /// A short name for under the mark: "Owner", "Partner", or the first
    /// half of the partner key's fingerprint, such as "266B 5A11".
    pub fn short_name(&self) -> String {
        match &self.who {
            Who::Owner => "Owner".into(),
            Who::Partner(None) => "Partner".into(),
            Who::Partner(Some(key)) => fingerprint(key).chars().take(9).collect(),
        }
    }

    /// The name in a sentence: "the owner", "partner 266B 5A11".
    fn name_in_sentence(&self) -> String {
        match &self.who {
            Who::Owner => "the owner".into(),
            Who::Partner(None) => "the partner".into(),
            Who::Partner(Some(_)) => format!("partner {}", self.short_name()),
        }
    }
}

/// The approvals of a waiting change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tally {
    /// The owner first, then the partners in the phone's order.
    pub marks: Vec<Mark>,
    /// Approvals so far.
    pub approved: usize,
    /// Approvals it takes: those so far and those still needed.
    pub required: usize,
    /// Whether the owner still has to approve.
    owner_needed: bool,
    /// How many more partners must approve.
    partners_needed: usize,
}

impl Tally {
    /// "1 of 3 approvals".
    pub fn count_text(&self) -> String {
        let noun = if self.required == 1 {
            "approval"
        } else {
            "approvals"
        };
        format!("{} of {} {noun}", self.approved, self.required)
    }

    /// The whole state in words, for screen readers: "1 of 3 approvals:
    /// approved by the owner; still needs 2 more partners."
    pub fn description(&self) -> String {
        let done: Vec<String> = self
            .marks
            .iter()
            .filter(|m| m.approved)
            .map(Mark::name_in_sentence)
            .collect();
        let mut still = Vec::new();
        if self.owner_needed {
            still.push("the owner".to_string());
        }
        if self.partners_needed > 0 {
            // One partner known only by a phone PIN is "the partner".
            let unnamed = self.marks.iter().any(|m| m.who == Who::Partner(None));
            let one_has = self
                .marks
                .iter()
                .any(|m| m.approved && matches!(m.who, Who::Partner(_)));
            still.push(match (self.partners_needed, unnamed, one_has) {
                (1, true, _) => "the partner".into(),
                (1, false, true) => "1 more partner".into(),
                (1, false, false) => "1 partner".into(),
                (n, _, true) => format!("{n} more partners"),
                (n, _, false) => format!("{n} partners"),
            });
        }
        let done = if done.is_empty() {
            "nobody has approved yet".to_string()
        } else {
            format!("approved by {}", list(&done))
        };
        if still.is_empty() {
            format!("{}: {done}.", self.count_text())
        } else {
            format!(
                "{}: {done}; still needs {}.",
                self.count_text(),
                list(&still)
            )
        }
    }
}

/// "a", "a and b", "a, b and c".
fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Count the approvals of `waiting` on a phone with these partner keys.
pub fn tally(waiting: &Waiting, partner_keys: &[[u8; 32]]) -> Tally {
    let has = |list: &[String], role: &str| list.iter().any(|r| r == role);
    let mut marks = Vec::new();

    // Where the phone reports a role as both approved and needed, needed
    // wins: the bar never shows an approval the phone does not count.
    let owner_needed = has(&waiting.needs, "owner");
    let owner_approved = has(&waiting.approved, "owner") && !owner_needed;
    if owner_approved || owner_needed {
        marks.push(Mark {
            who: Who::Owner,
            approved: owner_approved,
        });
    }

    let mut partners: Vec<Mark> = partner_keys
        .iter()
        .map(|key| Mark {
            who: Who::Partner(Some(*key)),
            approved: waiting.approved_partners.contains(key),
        })
        .collect();
    // A key that signed but is not yet one of the phone's partners, such
    // as a partner key being added, which signs itself.
    for key in &waiting.approved_partners {
        if !partner_keys.contains(key) {
            partners.push(Mark {
                who: Who::Partner(Some(*key)),
                approved: true,
            });
        }
    }
    let partner_needed = has(&waiting.needs, "partner");
    let mut signed = partners.iter().filter(|m| m.approved).count();
    if signed == 0 && has(&waiting.approved, "partner") && !partner_needed {
        // Approved on the phone with a partner PIN or password, not a key.
        match partners.as_mut_slice() {
            [only] => only.approved = true,
            _ => partners.push(Mark {
                who: Who::Partner(None),
                approved: true,
            }),
        }
        signed = 1;
    }
    let partners_needed = if partner_needed {
        usize::try_from(waiting.partners_needed)
            .unwrap_or(usize::MAX)
            .max(1)
    } else {
        0
    };
    // Partners take part only when one has approved or one is needed.
    if signed > 0 || partners_needed > 0 {
        if partners.is_empty() {
            partners.push(Mark {
                who: Who::Partner(None),
                approved: false,
            });
        }
        marks.extend(partners);
    } else {
        signed = 0;
    }

    let approved = usize::from(owner_approved) + signed;
    Tally {
        marks,
        approved,
        required: approved + usize::from(owner_needed) + partners_needed,
        owner_needed,
        partners_needed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: [u8; 32] = [7; 32];
    const B: [u8; 32] = [8; 32];
    const C: [u8; 32] = [9; 32];

    fn waiting(approved: &[&str], needs: &[&str], signed: &[[u8; 32]], more: u64) -> Waiting {
        Waiting {
            kind: "config".into(),
            approved: approved.iter().map(|s| s.to_string()).collect(),
            needs: needs.iter().map(|s| s.to_string()).collect(),
            expires: None,
            approved_partners: signed.to_vec(),
            partners_needed: more,
        }
    }

    fn marks(t: &Tally) -> Vec<(String, bool)> {
        t.marks
            .iter()
            .map(|m| (m.short_name(), m.approved))
            .collect()
    }

    fn short(key: &[u8; 32]) -> String {
        fingerprint(key).chars().take(9).collect()
    }

    #[test]
    fn waiting_for_the_owner_alone() {
        let t = tally(&waiting(&[], &["owner"], &[], 0), &[]);
        assert_eq!(marks(&t), vec![("Owner".into(), false)]);
        assert_eq!(t.count_text(), "0 of 1 approval");
        assert_eq!(
            t.description(),
            "0 of 1 approval: nobody has approved yet; still needs the owner."
        );
    }

    #[test]
    fn one_partner_still_to_approve() {
        let t = tally(&waiting(&["owner"], &["partner"], &[], 1), &[A]);
        assert_eq!(marks(&t), vec![("Owner".into(), true), (short(&A), false)]);
        assert_eq!(t.count_text(), "1 of 2 approvals");
        assert_eq!(
            t.description(),
            "1 of 2 approvals: approved by the owner; still needs 1 partner."
        );
    }

    /// The approval bar of the design: you and any 2 of 3 partners, one has.
    #[test]
    fn any_two_of_three_partners() {
        let t = tally(
            &waiting(&["owner", "partner"], &["partner"], &[A], 1),
            &[A, B, C],
        );
        assert_eq!(
            marks(&t),
            vec![
                ("Owner".into(), true),
                (short(&A), true),
                (short(&B), false),
                (short(&C), false),
            ]
        );
        assert_eq!((t.approved, t.required), (2, 3));
        assert_eq!(
            t.description(),
            format!(
                "2 of 3 approvals: approved by the owner and partner {}; still needs 1 more partner.",
                short(&A)
            )
        );
    }

    #[test]
    fn several_partners_still_to_approve() {
        let t = tally(&waiting(&["owner"], &["partner"], &[], 3), &[A, B, C]);
        assert_eq!((t.approved, t.required), (1, 4));
        assert!(t.description().ends_with("still needs 3 partners."));
        let t = tally(
            &waiting(&["owner", "partner"], &["partner"], &[A], 2),
            &[A, B, C],
        );
        assert!(t.description().ends_with("still needs 2 more partners."));
    }

    /// A partner known only by a phone PIN approved on the phone.
    #[test]
    fn approved_on_the_phone_without_a_key() {
        let t = tally(&waiting(&["owner", "partner"], &[], &[], 0), &[]);
        assert_eq!(
            marks(&t),
            vec![("Owner".into(), true), ("Partner".into(), true)]
        );
        assert_eq!((t.approved, t.required), (2, 2));
        // The one partner key is that partner.
        let t = tally(&waiting(&["owner", "partner"], &[], &[], 0), &[A]);
        assert_eq!(marks(&t), vec![("Owner".into(), true), (short(&A), true)]);
    }

    #[test]
    fn a_partner_known_only_by_a_phone_pin_is_still_needed() {
        let t = tally(&waiting(&["owner"], &["partner"], &[], 1), &[]);
        assert_eq!(
            marks(&t),
            vec![("Owner".into(), true), ("Partner".into(), false)]
        );
        assert!(t.description().ends_with("still needs the partner."));
    }

    /// With no partner involved, the bar shows no partners.
    #[test]
    fn partners_who_take_no_part_are_left_out() {
        let t = tally(&waiting(&[], &["owner"], &[], 0), &[A, B]);
        assert_eq!(marks(&t), vec![("Owner".into(), false)]);
    }

    /// An older phone that does not say how many: at least one.
    #[test]
    fn a_needed_partner_counts_once_without_a_number() {
        let t = tally(&waiting(&["owner"], &["partner"], &[], 0), &[A, B]);
        assert_eq!((t.approved, t.required), (1, 2));
    }

    /// Never an approval the phone does not count.
    #[test]
    fn needed_wins_over_approved() {
        let t = tally(&waiting(&["owner"], &["owner"], &[], 0), &[]);
        assert_eq!(marks(&t), vec![("Owner".into(), false)]);
        assert_eq!((t.approved, t.required), (0, 1));
        let t = tally(&waiting(&["partner"], &["partner"], &[], 1), &[]);
        assert_eq!((t.approved, t.required), (0, 1));
    }

    /// A partner key being added signs itself before it is a partner.
    #[test]
    fn a_new_partner_key_that_signed() {
        let t = tally(&waiting(&["partner"], &["owner"], &[B], 0), &[A]);
        assert_eq!(
            marks(&t),
            vec![
                ("Owner".into(), false),
                (short(&A), false),
                (short(&B), true)
            ]
        );
        assert_eq!((t.approved, t.required), (1, 2));
    }

    #[test]
    fn lists_read_as_sentences() {
        let words = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(list(&words(&["a"])), "a");
        assert_eq!(list(&words(&["a", "b"])), "a and b");
        assert_eq!(list(&words(&["a", "b", "c"])), "a, b and c");
    }
}
