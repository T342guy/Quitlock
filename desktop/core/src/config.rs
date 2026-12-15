//! The config: reading the TOML file, the wire form that travels in bundles,
//! validation, and a preview of how the phone will classify a change.
//!
//! The phone's classifier (android/core, `Config.isTightening`) is the one
//! that counts. The copy here exists so the CLI can say "immediate" or
//! "delayed" before sending. Both are tested against the same cases in
//! `protocol/vectors/classifier.json`.

use std::collections::{BTreeMap, BTreeSet};

use crate::cjson::Value;

pub const DEFAULT_DNS_HOST: &str = "family-filter-dns.cleanbrowsing.org";
const MAX_LIST: usize = 1000;
const MAX_ENTRY: usize = 2048;

/// The delay tiers, shortest first, with their lengths.
pub const TIERS: [(&str, &str); 4] = [
    ("short", "3 hours"),
    ("medium", "12 hours"),
    ("long", "24 hours"),
    ("very_long", "72 hours"),
];
/// The install policies, loosest first.
pub const POLICIES: [&str; 3] = ["open", "trusted_installers", "approval_required"];

const SECTIONS: [(&str, &[&str]); 4] = [
    ("dns", &["provider_host"]),
    ("delay", &["tier"]),
    (
        "apps",
        &[
            "install_policy",
            "trusted_installers",
            "blocklist",
            "allowlist",
            "browser_allowlist",
        ],
    ),
    (
        "chrome",
        &[
            "force_safesearch",
            "disable_incognito",
            "safe_sites",
            "url_blocklist",
            "url_allowlist",
        ],
    ),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub dns_host: String,
    /// Index into the tier list, shortest first: higher is stricter.
    pub delay_tier: usize,
    /// Index into the policy list, loosest first: higher is stricter.
    pub install_policy: usize,
    pub trusted_installers: BTreeSet<String>,
    pub app_blocklist: BTreeSet<String>,
    pub app_allowlist: BTreeSet<String>,
    pub browser_allowlist: BTreeSet<String>,
    pub force_safesearch: bool,
    pub disable_incognito: bool,
    /// Chrome's own adult-site filter (`SafeSitesFilterBehavior`). Optional on
    /// the wire: absent means off, and it is written only when on, so older
    /// apps see it only when it is used.
    pub safe_sites: bool,
    pub url_blocklist: BTreeSet<String>,
    pub url_allowlist: BTreeSet<String>,
    /// Keys this version does not know, as `section.key`. A config that has
    /// any is still valid on the wire, but every change involving it is loosening.
    pub unknown_keys: Vec<String>,
}

/// A fully qualified DNS host name, not an IP address. Same rule as the phone.
pub fn host_is_valid(host: &str) -> bool {
    if host.is_empty() || host.len() > 253 {
        return false;
    }
    let labels: Vec<&str> = host.split('.').collect();
    let label_ok = |label: &&str| {
        let bytes = label.as_bytes();
        (1..=63).contains(&bytes.len())
            && bytes
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || *b == b'-')
            && bytes[0] != b'-'
            && bytes[bytes.len() - 1] != b'-'
    };
    labels.len() >= 2
        && labels.iter().all(label_ok)
        && !labels[labels.len() - 1].bytes().all(|b| b.is_ascii_digit())
}

/// Whether `name` is a well-formed Android package name (`com.example.app`).
pub fn package_ok(name: &str) -> bool {
    let part_ok = |part: &str| {
        let mut chars = part.chars();
        chars.next().is_some_and(|c| c.is_ascii_alphabetic())
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    name.len() <= 255 && name.split('.').count() >= 2 && name.split('.').all(part_ok)
}

/// Whether `pattern` can be a browser URL blocklist or allowlist entry (Chromium URL pattern).
pub fn url_ok(pattern: &str) -> bool {
    !pattern.chars().any(kotlin_whitespace)
}

/// Whitespace as the phone's `Char.isWhitespace` counts it, which is not
/// Rust's `char::is_whitespace` (U+0085 and U+001C to U+001F differ), so
/// both sides accept exactly the same entries.
fn kotlin_whitespace(c: char) -> bool {
    matches!(c,
        '\u{9}'..='\u{D}' | '\u{1C}'..='\u{20}' | '\u{A0}' | '\u{1680}'
        | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}')
}

/// An entry's length as the phone counts it: UTF-16 units.
fn phone_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// How long a delay tier named as on the wire (`long`) lasts, in words (`24 hours`).
pub fn tier_duration_of(name: &str) -> Option<&'static str> {
    TIERS.iter().find(|(n, _)| *n == name).map(|(_, d)| *d)
}

impl Config {
    pub fn tier_name(&self) -> &'static str {
        TIERS[self.delay_tier].0
    }

    pub fn tier_duration(&self) -> &'static str {
        TIERS[self.delay_tier].1
    }

    /// `long (24 hours)`.
    pub fn delay_text(&self) -> String {
        format!("{} ({})", self.tier_name(), self.tier_duration())
    }

    pub fn policy_name(&self) -> &'static str {
        POLICIES[self.install_policy]
    }

    /// The defaults from docs/src/design/config.md.
    pub fn default_config() -> Config {
        Config {
            dns_host: DEFAULT_DNS_HOST.to_string(),
            delay_tier: 2,
            install_policy: 1,
            trusted_installers: ["com.android.vending", "org.fdroid.fdroid"]
                .map(String::from)
                .into(),
            app_blocklist: BTreeSet::new(),
            app_allowlist: BTreeSet::new(),
            browser_allowlist: BTreeSet::new(),
            force_safesearch: true,
            disable_incognito: true,
            safe_sites: true,
            url_blocklist: BTreeSet::new(),
            url_allowlist: BTreeSet::new(),
            unknown_keys: Vec::new(),
        }
    }

    /// The wire form: lists sorted and without duplicates.
    pub fn to_value(&self) -> Value {
        let list = |set: &BTreeSet<String>| Value::strings(set.iter().cloned());
        let mut chrome = vec![
            ("force_safesearch", Value::Bool(self.force_safesearch)),
            ("disable_incognito", Value::Bool(self.disable_incognito)),
            ("url_blocklist", list(&self.url_blocklist)),
            ("url_allowlist", list(&self.url_allowlist)),
        ];
        if self.safe_sites {
            chrome.push(("safe_sites", Value::Bool(true)));
        }
        Value::object([
            ("schema", Value::Int(1)),
            (
                "dns",
                Value::object([("provider_host", Value::string(&self.dns_host))]),
            ),
            (
                "delay",
                Value::object([("tier", Value::string(self.tier_name()))]),
            ),
            (
                "apps",
                Value::object([
                    ("install_policy", Value::string(self.policy_name())),
                    ("trusted_installers", list(&self.trusted_installers)),
                    ("blocklist", list(&self.app_blocklist)),
                    ("allowlist", list(&self.app_allowlist)),
                    ("browser_allowlist", list(&self.browser_allowlist)),
                ]),
            ),
            ("chrome", Value::object(chrome)),
        ])
    }

    /// Read the wire form. `Err` says why the config is invalid.
    pub fn from_value(value: &Value) -> Result<Config, String> {
        let Value::Object(root) = value else {
            return Err("the config is not a table".into());
        };
        if root.get("schema") != Some(&Value::Int(1)) {
            return Err("schema must be 1".into());
        }
        let mut unknown_keys: Vec<String> = root
            .keys()
            .filter(|k| *k != "schema" && !SECTIONS.iter().any(|(name, _)| name == k))
            .cloned()
            .collect();

        let mut section = |name: &str| -> Result<&BTreeMap<String, Value>, String> {
            let Some(Value::Object(map)) = root.get(name) else {
                return Err(format!("missing section [{name}]"));
            };
            let known = SECTIONS.iter().find(|(n, _)| *n == name).unwrap().1;
            unknown_keys.extend(
                map.keys()
                    .filter(|k| !known.contains(&k.as_str()))
                    .map(|k| format!("{name}.{k}")),
            );
            Ok(map)
        };
        let dns = section("dns")?;
        let delay = section("delay")?;
        let apps = section("apps")?;
        let chrome = section("chrome")?;

        let text = |map: &BTreeMap<String, Value>, at: &str| match map
            .get(at.rsplit('.').next().unwrap())
        {
            Some(Value::String(s)) => Ok(s.clone()),
            _ => Err(format!("{at} must be a string")),
        };
        let flag = |map: &BTreeMap<String, Value>, at: &str| match map
            .get(at.rsplit('.').next().unwrap())
        {
            Some(Value::Bool(b)) => Ok(*b),
            _ => Err(format!("{at} must be true or false")),
        };
        let list = |map: &BTreeMap<String, Value>, at: &str, ok: fn(&str) -> bool, what: &str| {
            let Some(Value::Array(items)) = map.get(at.rsplit('.').next().unwrap()) else {
                return Err(format!("{at} must be a list"));
            };
            if items.len() > MAX_LIST {
                return Err(format!("{at} has more than {MAX_LIST} entries"));
            }
            let mut set = BTreeSet::new();
            for item in items {
                match item {
                    Value::String(s) if !s.is_empty() && phone_len(s) <= MAX_ENTRY && ok(s) => {
                        set.insert(s.clone());
                    }
                    Value::String(s) => return Err(format!("{at}: '{s}' is not {what}")),
                    _ => return Err(format!("{at} must contain only strings")),
                }
            }
            Ok(set)
        };
        const PACKAGE: &str = "an app package name such as com.example.app";
        const URL: &str = "a URL pattern (it must not be empty or contain spaces)";

        let dns_host = text(dns, "dns.provider_host")?;
        if !host_is_valid(&dns_host) {
            return Err(format!(
                "dns.provider_host: '{dns_host}' is not a host name (an IP address will not do)"
            ));
        }
        let tier = text(delay, "delay.tier")?;
        let delay_tier = TIERS
            .iter()
            .position(|(name, _)| *name == tier)
            .ok_or(format!(
                "delay.tier: '{tier}' is not one of short, medium, long, very_long"
            ))?;
        let policy = text(apps, "apps.install_policy")?;
        let install_policy = POLICIES.iter().position(|name| *name == policy).ok_or(format!(
            "apps.install_policy: '{policy}' is not one of open, trusted_installers, approval_required"
        ))?;

        Ok(Config {
            dns_host,
            delay_tier,
            install_policy,
            trusted_installers: list(apps, "apps.trusted_installers", package_ok, PACKAGE)?,
            app_blocklist: list(apps, "apps.blocklist", package_ok, PACKAGE)?,
            app_allowlist: list(apps, "apps.allowlist", package_ok, PACKAGE)?,
            browser_allowlist: list(apps, "apps.browser_allowlist", package_ok, PACKAGE)?,
            force_safesearch: flag(chrome, "chrome.force_safesearch")?,
            disable_incognito: flag(chrome, "chrome.disable_incognito")?,
            // Optional: absent is off, but present must be true or false.
            safe_sites: match chrome.get("safe_sites") {
                None => false,
                Some(_) => flag(chrome, "chrome.safe_sites")?,
            },
            url_blocklist: list(chrome, "chrome.url_blocklist", url_ok, URL)?,
            url_allowlist: list(chrome, "chrome.url_allowlist", url_ok, URL)?,
            unknown_keys,
        })
    }

    /// Read a config file. Stricter than the wire form: an unknown key in a
    /// file is almost certainly a typo, so it is an error here.
    pub fn from_toml(text: &str) -> Result<Config, String> {
        fn convert(value: &toml::Value, at: &str) -> Result<Value, String> {
            Ok(match value {
                toml::Value::String(s) => {
                    if s.chars().any(|c| (c as u32) < 0x20) {
                        return Err(format!("{at}: control characters are not allowed"));
                    }
                    Value::String(s.clone())
                }
                toml::Value::Integer(n) => Value::Int(
                    u64::try_from(*n)
                        .map_err(|_| format!("{at}: negative numbers are not allowed"))?,
                ),
                toml::Value::Boolean(b) => Value::Bool(*b),
                toml::Value::Array(items) => Value::Array(
                    items
                        .iter()
                        .map(|item| convert(item, at))
                        .collect::<Result<_, _>>()?,
                ),
                toml::Value::Table(table) => {
                    let mut map = BTreeMap::new();
                    for (key, item) in table {
                        let path = if at.is_empty() {
                            key.clone()
                        } else {
                            format!("{at}.{key}")
                        };
                        map.insert(key.clone(), convert(item, &path)?);
                    }
                    Value::Object(map)
                }
                toml::Value::Float(_) | toml::Value::Datetime(_) => {
                    return Err(format!("{at}: this kind of value is not used in a config"));
                }
            })
        }
        let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let config = Config::from_value(&convert(&toml::Value::Table(table), "")?)?;
        if !config.unknown_keys.is_empty() {
            return Err(format!(
                "unknown setting: {} (check the spelling)",
                config.unknown_keys.join(", ")
            ));
        }
        Ok(config)
    }

    /// The config as a commented TOML file.
    pub fn to_toml(&self) -> String {
        let list = |set: &BTreeSet<String>| {
            let items: Vec<String> = set
                .iter()
                .map(|s| toml::Value::String(s.clone()).to_string())
                .collect();
            format!("[{}]", items.join(", "))
        };
        format!(
            "# QuitLock config. Send it to the phone with: quitlock config push <this file>\n\
             #\n\
             # A change that only makes things stricter applies at once. Anything else\n\
             # waits out the delay below on the phone, and can be cancelled there.\n\
             schema = 1\n\n\
             [dns]\n\
             # DNS-over-TLS host that filters adult content. Changing it is always delayed.\n\
             provider_host = {host}\n\n\
             [delay]\n\
             # How long loosening changes wait: short (3 h), medium (12 h), long (24 h), very_long (72 h).\n\
             tier = \"{tier}\"\n\n\
             [apps]\n\
             # open: no check. trusted_installers: apps from other sources are suspended until approved.\n\
             # approval_required: every new app is suspended until approved.\n\
             install_policy = \"{policy}\"\n\
             trusted_installers = {trusted}\n\
             # Package names, for example \"com.example.app\".\n\
             blocklist = {blocklist}\n\
             allowlist = {allowlist}\n\
             # Other browsers that may be used. Unsupported ones (Samsung Internet, Firefox, Opera)\n\
             # ignore the [chrome] settings below; see the Browsers page of the guide.\n\
             browser_allowlist = {browsers}\n\n\
             [chrome]\n\
             force_safesearch = {safesearch}\n\
             disable_incognito = {incognito}\n\
             # Chrome's own filter of adult sites, by Google's classification. Other browsers may ignore it.\n\
             safe_sites = {safe_sites}\n\
             # These apply in Chrome and the other supported browsers. An allowlist entry cannot unblock a\n\
             # domain that the DNS provider blocks.\n\
             url_blocklist = {url_block}\n\
             url_allowlist = {url_allow}\n",
            host = toml::Value::String(self.dns_host.clone()),
            tier = self.tier_name(),
            policy = self.policy_name(),
            trusted = list(&self.trusted_installers),
            blocklist = list(&self.app_blocklist),
            allowlist = list(&self.app_allowlist),
            browsers = list(&self.browser_allowlist),
            safesearch = self.force_safesearch,
            incognito = self.disable_incognito,
            safe_sites = self.safe_sites,
            url_block = list(&self.url_blocklist),
            url_allow = list(&self.url_allowlist),
        )
    }
}

/// One difference between two configs, in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub text: String,
    pub tightening: bool,
}

/// Well-known apps a phone needs to be unlocked and used: its system core,
/// and common keyboards, home screens and dialers. The phone never suspends
/// what it needs, whatever the blocklist says (docs/src/design/enforcement.md,
/// "App rules"); this list is only for warning about a blocklist that names
/// one, and is not the phone's rule.
const NEEDED_BY_PHONE: &[&str] = &[
    "android",
    "com.android.systemui",
    "com.android.settings",
    "com.android.phone",
    "com.android.server.telecom",
    "com.android.emergency",
    "com.google.android.emergency",
    "com.android.permissioncontroller",
    "com.google.android.permissioncontroller",
    "com.android.packageinstaller",
    "com.google.android.packageinstaller",
    "com.google.android.inputmethod.latin",
    "com.android.inputmethod.latin",
    "com.samsung.android.honeyboard",
    "com.touchtype.swiftkey",
    "com.android.launcher3",
    "com.google.android.apps.nexuslauncher",
    "com.sec.android.app.launcher",
    "com.android.dialer",
    "com.google.android.dialer",
    "com.samsung.android.dialer",
];

/// Blocklist entries that name an app the phone is likely to need, and so
/// will not suspend while it needs it.
pub fn blocklisted_but_needed(config: &Config) -> Vec<&str> {
    config
        .app_blocklist
        .iter()
        .map(String::as_str)
        .filter(|name| NEEDED_BY_PHONE.contains(name))
        .collect()
}

/// Warnings about `browser_allowlist` entries naming a known browser
/// ([`crate::browsers::allowlist_warnings`]).
pub fn browser_warnings(config: &Config) -> Vec<String> {
    crate::browsers::allowlist_warnings(&config.browser_allowlist)
}

/// A warning about [`blocklisted_but_needed`] entries, if there are any.
pub fn needed_warning(config: &Config) -> Option<String> {
    let needed = blocklisted_but_needed(config);
    if needed.is_empty() {
        return None;
    }
    Some(format!(
        "the blocklist names {}, which the phone may need to be unlocked and used. \
         QuitLock does not suspend an app the phone needs (its keyboard, home screen, dialer \
         or a core system app), whatever the blocklist says.",
        needed.join(", ")
    ))
}

/// Every difference from `current` to `proposed`. The change as a whole is
/// tightening only if every entry is (an empty list counts as tightening).
pub fn diff(current: &Config, proposed: &Config) -> Vec<Change> {
    let mut changes = Vec::new();
    let mut push = |text: String, tightening: bool| changes.push(Change { text, tightening });

    for key in current.unknown_keys.iter().chain(&proposed.unknown_keys) {
        push(
            format!("setting '{key}' is not known to this version"),
            false,
        );
    }
    if current.dns_host != proposed.dns_host {
        push(
            format!(
                "DNS filter host: {} -> {}",
                current.dns_host, proposed.dns_host
            ),
            false,
        );
    }
    if current.delay_tier != proposed.delay_tier {
        push(
            format!(
                "delay: {} ({}) -> {} ({})",
                current.tier_name(),
                current.tier_duration(),
                proposed.tier_name(),
                proposed.tier_duration()
            ),
            proposed.delay_tier > current.delay_tier,
        );
    }
    if current.install_policy != proposed.install_policy {
        push(
            format!(
                "app install policy: {} -> {}",
                current.policy_name(),
                proposed.policy_name()
            ),
            proposed.install_policy > current.install_policy,
        );
    }
    // (name, old, new, whether adding an entry is tightening)
    let lists = [
        (
            "app blocklist",
            &current.app_blocklist,
            &proposed.app_blocklist,
            true,
        ),
        (
            "browser URL blocklist",
            &current.url_blocklist,
            &proposed.url_blocklist,
            true,
        ),
        (
            "app allowlist",
            &current.app_allowlist,
            &proposed.app_allowlist,
            false,
        ),
        (
            "browser allowlist",
            &current.browser_allowlist,
            &proposed.browser_allowlist,
            false,
        ),
        (
            "trusted installers",
            &current.trusted_installers,
            &proposed.trusted_installers,
            false,
        ),
        (
            "browser URL allowlist",
            &current.url_allowlist,
            &proposed.url_allowlist,
            false,
        ),
    ];
    for (name, old, new, adding_tightens) in lists {
        for added in new.difference(old) {
            push(format!("{name}: add {added}"), adding_tightens);
        }
        for removed in old.difference(new) {
            push(format!("{name}: remove {removed}"), !adding_tightens);
        }
    }
    let flags = [
        (
            "browser SafeSearch",
            current.force_safesearch,
            proposed.force_safesearch,
        ),
        (
            "browser incognito blocking",
            current.disable_incognito,
            proposed.disable_incognito,
        ),
        (
            "Chrome adult-site filter",
            current.safe_sites,
            proposed.safe_sites,
        ),
    ];
    for (name, old, new) in flags {
        if old != new {
            push(
                format!("{name}: turned {}", if new { "on" } else { "off" }),
                new,
            );
        }
    }
    changes
}

/// Preview of the phone's classifier.
pub fn is_tightening(current: &Config, proposed: &Config) -> bool {
    diff(current, proposed).iter().all(|c| c.tightening)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same entries as the phone (Config.kt): its idea of whitespace,
    /// and lengths in UTF-16 units.
    #[test]
    fn entries_are_judged_as_the_phone_judges_them() {
        assert!(url_ok("bad.example/\u{85}"));
        assert!(!url_ok("bad.example/\u{1F}"));
        assert!(!url_ok("bad.example/\u{A0}"));
        assert!(!url_ok("a b"));
        assert_eq!(phone_len(&"é".repeat(MAX_ENTRY)), MAX_ENTRY);
        assert_eq!(phone_len("😀"), 2);
    }

    /// The default config must be byte-identical to the one in the shared
    /// vectors, which is the one the phone-side tests use.
    #[test]
    fn default_matches_the_shared_vectors() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../protocol/vectors/bundles.json"
        );
        let vectors: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let in_vectors = &vectors["vectors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["name"] == "config_valid")
            .unwrap()["device"]["config"];
        let ours: serde_json::Value =
            serde_json::from_slice(&Config::default_config().to_value().encode().unwrap()).unwrap();
        assert_eq!(&ours, in_vectors);
    }

    #[test]
    fn toml_round_trip() {
        let mut config = Config::default_config();
        config.app_blocklist.insert("com.example.app".into());
        config.url_blocklist.insert("example.com/\"quoted\"".into());
        config.delay_tier = 3;
        config.force_safesearch = false;
        config.safe_sites = false;
        let text = config.to_toml();
        assert_eq!(Config::from_toml(&text).unwrap(), config);
        assert_eq!(Config::from_value(&config.to_value()).unwrap(), config);
    }

    /// Older apps do not know `chrome.safe_sites`, so it goes on the wire only
    /// when on: a config without it reads the same to them as before.
    #[test]
    fn safe_sites_is_on_the_wire_only_when_on() {
        let has_key = |config: &Config| {
            let Value::Object(root) = config.to_value() else {
                unreachable!()
            };
            let Some(Value::Object(chrome)) = root.get("chrome") else {
                unreachable!()
            };
            chrome.get("safe_sites").cloned()
        };
        let mut config = Config::default_config();
        assert_eq!(has_key(&config), Some(Value::Bool(true)));
        config.safe_sites = false;
        assert_eq!(has_key(&config), None);
    }

    #[test]
    fn the_spec_example_file_is_the_default() {
        let text = r#"
schema = 1

[dns]
provider_host = "family-filter-dns.cleanbrowsing.org"

[delay]
tier = "long"                 # short | medium | long | very_long

[apps]
install_policy = "trusted_installers"
trusted_installers = ["com.android.vending", "org.fdroid.fdroid"]
blocklist = []
allowlist = []
browser_allowlist = []

[chrome]
force_safesearch = true
disable_incognito = true
safe_sites = true
url_blocklist = []
url_allowlist = []
"#;
        assert_eq!(Config::from_toml(text).unwrap(), Config::default_config());
    }

    #[test]
    fn file_errors_name_the_problem() {
        let base = Config::default_config().to_toml();
        let cases = [
            ("tier = \"long\"", "tier = \"forever\"", "delay.tier"),
            ("tier = \"long\"", "tire = \"long\"", "delay.tier"),
            (
                "force_safesearch = true",
                "force_safesearch = \"yes\"",
                "chrome.force_safesearch",
            ),
            (
                "blocklist = []",
                "blocklist = [\"not a package\"]",
                "apps.blocklist",
            ),
            (
                "blocklist = []",
                "blocklist = []\nblokclist = []",
                "apps.blokclist",
            ),
            ("schema = 1", "schema = 2", "schema"),
            ("schema = 1", "schema = 1\nextra = 5", "extra"),
            (
                "provider_host = \"family-filter-dns.cleanbrowsing.org\"",
                "provider_host = \"1.1.1.1\"",
                "dns.provider_host",
            ),
            (
                "url_allowlist = []",
                "url_allowlist = [\"a b\"]",
                "chrome.url_allowlist",
            ),
            ("schema = 1", "schema = 1.5", "schema"),
        ];
        for (from, to, expect) in cases {
            assert!(base.contains(from), "{from}");
            let error = Config::from_toml(&base.replacen(from, to, 1)).unwrap_err();
            assert!(error.contains(expect), "{to}: {error}");
        }
        assert!(Config::from_toml("this is not toml").is_err());
    }

    #[test]
    fn host_names() {
        for good in [DEFAULT_DNS_HOST, "dns.example", "a-b.c1.example.org", "x.y"] {
            assert!(host_is_valid(good), "{good}");
        }
        let long_label = format!("{}.example", "a".repeat(64));
        for bad in [
            "",
            "localhost",
            "1.1.1.1",
            "example..org",
            ".example.org",
            "example.org.",
            "-a.example",
            "a-.example",
            "exa mple.org",
            "example.org/path",
            "a_b.example",
            "example.org:853",
            long_label.as_str(),
            "é.example",
        ] {
            assert!(!host_is_valid(bad), "{bad}");
        }
    }

    #[test]
    fn diff_describes_each_change() {
        let current = Config::default_config();
        let mut proposed = current.clone();
        assert!(diff(&current, &proposed).is_empty());
        assert!(is_tightening(&current, &proposed));

        proposed.app_blocklist.insert("com.example.one".into());
        proposed.delay_tier = 3;
        let changes = diff(&current, &proposed);
        assert_eq!(changes.len(), 2);
        assert!(changes.iter().all(|c| c.tightening));

        proposed
            .trusted_installers
            .insert("com.example.store".into());
        let changes = diff(&current, &proposed);
        assert!(
            changes
                .iter()
                .any(|c| !c.tightening && c.text.contains("com.example.store"))
        );
        assert!(!is_tightening(&current, &proposed));
    }

    #[test]
    fn a_blocklisted_keyboard_is_named() {
        let mut config = Config::default_config();
        config.app_blocklist.insert("com.example.app".into());
        assert!(blocklisted_but_needed(&config).is_empty());
        config
            .app_blocklist
            .insert("com.google.android.inputmethod.latin".into());
        assert_eq!(
            blocklisted_but_needed(&config),
            vec!["com.google.android.inputmethod.latin"]
        );
    }
}
