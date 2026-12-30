//! Nicknames, titles and roles
//! (docs/src/protocol/group-server.md, "Names and roles"). They are text for
//! people to read. What a leader may approve is decided by their key.

use unicode_general_category::{GeneralCategory, get_general_category};
use unicode_normalization::UnicodeNormalization;

/// The most characters in a nickname or alias.
pub const MAX_NICKNAME: usize = 32;
/// The most characters in a title or a group's name.
pub const MAX_TITLE: usize = 40;

/// What a person can do on the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A leader who also manages people and the server.
    Admin,
    /// Sees every phone, suggests changes and approves with their key.
    Leader,
    /// Sees their own phone.
    Member,
}

impl Role {
    pub fn parse(wire: &str) -> Option<Role> {
        [Role::Admin, Role::Leader, Role::Member]
            .into_iter()
            .find(|role| role.as_str() == wire)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Admin => "admin",
            Role::Leader => "leader",
            Role::Member => "member",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Role::Admin => "Admin",
            Role::Leader => "Leader",
            Role::Member => "Member",
        }
    }

    pub fn leads(self) -> bool {
        self != Role::Member
    }
}

/// `text` as a nickname or alias, tidied, or None if it cannot be one.
pub fn nickname(text: &str) -> Option<String> {
    tidy(text, MAX_NICKNAME)
}

/// `text` as a title, tidied, or None if it cannot be one.
pub fn title(text: &str) -> Option<String> {
    tidy(text, MAX_TITLE)
}

/// The same for two nicknames people would read as one, such as "Dana" and
/// "dana".
pub fn key(nickname: &str) -> String {
    nickname
        .nfkc()
        .collect::<String>()
        .to_lowercase()
        .replace(' ', "")
}

/// How a person is named everywhere: "Dana · Youth pastor (Leader)". The role
/// shows whenever the title says something else, so a title can never hide
/// what a person really is.
pub fn full(nickname: &str, title: &str, role: Role) -> String {
    format!("{nickname} · {}", title_and_role(title, role))
}

/// "Youth pastor (Leader)", or just "Leader" when the title says that already.
pub fn title_and_role(title: &str, role: Role) -> String {
    if key(title) == key(role.label()) {
        role.label().to_string()
    } else {
        format!("{title} ({})", role.label())
    }
}

fn tidy(text: &str, max: usize) -> Option<String> {
    let composed: String = text.nfc().collect();
    let tidy = one_line(composed.trim_matches(is_space));
    if tidy.is_empty() || tidy.chars().count() > max {
        return None;
    }
    // Letters and digits must be there, and nothing invisible: characters
    // that turn text around or hide in it could make one name look like another.
    (tidy.chars().any(is_letter_or_digit) && !tidy.chars().any(is_hidden)).then_some(tidy)
}

/// Runs of ordinary white space as one space.
fn one_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        let space = matches!(c, ' ' | '\t'..='\r');
        match (space, in_space) {
            (true, false) => out.push(' '),
            (true, true) => {}
            (false, _) => out.push(c),
        }
        in_space = space;
    }
    out
}

/// White space as the phone's Kotlin counts it at the ends of a text.
fn is_space(c: char) -> bool {
    use GeneralCategory::{LineSeparator, ParagraphSeparator, SpaceSeparator};
    matches!(c, '\t'..='\r' | '\u{1c}'..='\u{1f}')
        || matches!(
            get_general_category(c),
            SpaceSeparator | LineSeparator | ParagraphSeparator
        )
}

fn is_letter_or_digit(c: char) -> bool {
    use GeneralCategory::*;
    matches!(
        get_general_category(c),
        UppercaseLetter
            | LowercaseLetter
            | TitlecaseLetter
            | ModifierLetter
            | OtherLetter
            | DecimalNumber
    )
}

fn is_hidden(c: char) -> bool {
    use GeneralCategory::*;
    matches!(
        get_general_category(c),
        Control | Format | Surrogate | PrivateUse | Unassigned | LineSeparator | ParagraphSeparator
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_real_role_always_shows() {
        assert_eq!(
            full("Dana", "Youth pastor", Role::Leader),
            "Dana · Youth pastor (Leader)"
        );
        assert_eq!(full("Dana", "leader", Role::Leader), "Dana · Leader");
        assert_eq!(full("Dana", "Admin", Role::Leader), "Dana · Admin (Leader)");
    }

    #[test]
    fn a_role_reads_back() {
        for role in [Role::Admin, Role::Leader, Role::Member] {
            assert_eq!(Role::parse(role.as_str()), Some(role));
        }
        assert_eq!(Role::parse("Admin"), None);
    }
}
