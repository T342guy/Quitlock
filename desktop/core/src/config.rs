//! The config: reading the TOML file, the wire form that travels in bundles,
//! validation, and a preview of how the phone will classify a change.
//!
//! The phone's classifier (android/core, `Config.isTightening`) is the one
//! that counts. The copy here exists so the CLI can say "immediate" or
//! "delayed" before sending. Both are tested against the same cases in
//! `protocol/vectors/classifier.json`.

use std::collections::{BTreeMap, BTreeSet};

use crate::cjson::Value;
use crate::session::Hello;

/// The default DNS filter, Cloudflare's for families: adult sites and
/// malware blocked, and nothing else (docs/src/dev/platform-facts.md,
/// item 34). The same as the phone's (Defaults.kt).
pub const DEFAULT_DNS_HOST: &str = "family.cloudflare-dns.com";
/// The default fallback filter, on another provider than [`DEFAULT_DNS_HOST`]:
/// CleanBrowsing's adult filter, which blocks adult sites and leaves
/// sites such as Reddit and YouTube open.
pub const DEFAULT_DNS_FALLBACK: Option<&str> = Some("adult-filter-dns.cleanbrowsing.org");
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

const SECTIONS: [(&str, &[&str]); 5] = [
    ("dns", &["provider_host", "fallback_host"]),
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
    // Optional: an absent section is all off.
    ("connect", &["wifi"]),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub dns_host: String,
    /// The filter the phone switches to while `dns_host` does not answer, or
    /// none (docs/src/design/enforcement.md, "DNS"). Optional on the wire and
    /// written only when set, so older apps see it only when it is used.
    /// Never on the same provider as `dns_host` ([`same_provider`]).
    pub dns_fallback: Option<String>,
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
    /// Whether a linked computer may connect over Wi-Fi while QuitLock is
    /// open (docs/src/protocol/wifi.md). Optional on the wire, in its own
    /// section `connect`: absent means off, and it is written only when on,
    /// so a phone from before it existed sees it only when it is used, and
    /// then treats the change as loosening.
    pub wifi: bool,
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

/// Who runs `host`, as far as its name tells: its registered domain, in
/// lower case. That is the last two labels (`cleanbrowsing.org`), or the last
/// three under a country's generic second level (`example.co.uk`). A
/// provider known to use two domains is named by one of them. Same rule as
/// the phone's `Hostnames.provider`; `host` must be [`host_is_valid`].
pub fn provider(host: &str) -> String {
    /// Generic second levels under country domains, as in `co.uk` or `com.au`.
    const COUNTRY_SECOND_LEVELS: [&str; 15] = [
        "ac", "co", "com", "edu", "go", "gob", "gov", "ltd", "mil", "ne", "net", "nic", "or",
        "org", "plc",
    ];
    /// Providers with resolvers under more than one domain. Cloudflare's
    /// resolver is also one.one.one.one (1.1.1.1).
    const ALIASES: [(&str, &str); 1] = [("one.one", "cloudflare-dns.com")];
    let lower = host.to_ascii_lowercase();
    let labels: Vec<&str> = lower.split('.').collect();
    let n = labels.len();
    let country_generic =
        n >= 3 && labels[n - 1].len() == 2 && COUNTRY_SECOND_LEVELS.contains(&labels[n - 2]);
    let domain = labels[n - if country_generic { 3 } else { 2 }..].join(".");
    ALIASES
        .iter()
        .find(|(alias, _)| *alias == domain)
        .map_or(domain, |(_, name)| name.to_string())
}

/// Whether `a` and `b` look like the same provider ([`provider`]). A
/// fallback there would most likely fail along with the primary.
pub fn same_provider(a: &str, b: &str) -> bool {
    provider(a) == provider(b)
}

/// The releases whose phones do not know `dns.fallback_host`. Such a phone
/// would keep it as an unknown key and count every later change as
/// loosening, so the desktop programs leave it out for them.
const RELEASES_WITHOUT_FALLBACK: [&str; 2] = ["1.0.0-rc1", "1.0.0-rc2"];

/// Whether a phone whose app is `app_version` (from its hello) uses a fallback filter.
pub fn fallback_supported(app_version: &str) -> bool {
    !RELEASES_WITHOUT_FALLBACK.contains(&app_version)
}

/// What to tell the person about settings in `proposed` that the phone with
/// this `hello` does not know, so that they are left out ([`Config::for_phone`]).
pub fn left_out_notes(hello: &Hello, proposed: &Config) -> Vec<String> {
    let app_version = &hello.app_version;
    let mut notes = Vec::new();
    if proposed.dns_fallback.is_some() && !fallback_supported(app_version) {
        notes.push(format!(
            "This phone's app ({app_version}) does not know a fallback DNS filter, so it is left out. Update the app to use one."
        ));
    }
    if proposed.wifi && hello.wifi_key.is_none() {
        notes.push(format!(
            "This phone's app ({app_version}) cannot connect over Wi-Fi, so that is left out. Update the app to use it."
        ));
    }
    notes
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
            dns_fallback: DEFAULT_DNS_FALLBACK.map(String::from),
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
            wifi: false,
            unknown_keys: Vec::new(),
        }
    }

    /// What is wrong with the fallback filter, in a few words, or `None`
    /// when there is none or it is fine: the rule [`Config::from_value`]
    /// applies, for an editor that changes the fields directly.
    pub fn fallback_problem(&self) -> Option<&'static str> {
        let fallback = self.dns_fallback.as_deref()?;
        if !host_is_valid(fallback) {
            Some("not a host name")
        } else if same_provider(&self.dns_host, fallback) {
            Some("the same provider as the DNS filter: choose another")
        } else {
            None
        }
    }

    /// This config as the phone with this `hello` can take it: without a
    /// fallback for a release that does not know one ([`fallback_supported`]),
    /// or Wi-Fi for an app without the Wi-Fi link. Such a phone would keep
    /// them as unknown keys and count every later change as loosening.
    pub fn for_phone(&self, hello: &Hello) -> Config {
        let mut config = self.clone();
        if !fallback_supported(&hello.app_version) {
            config.dns_fallback = None;
        }
        if hello.wifi_key.is_none() {
            config.wifi = false;
        }
        config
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
        let mut dns = vec![("provider_host", Value::string(&self.dns_host))];
        if let Some(fallback) = &self.dns_fallback {
            dns.push(("fallback_host", Value::string(fallback)));
        }
        let mut sections = vec![
            ("schema", Value::Int(1)),
            ("dns", Value::object(dns)),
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
        ];
        if self.wifi {
            sections.push(("connect", Value::object([("wifi", Value::Bool(true))])));
        }
        Value::object(sections)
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
        let connect = match root.contains_key("connect") {
            true => Some(section("connect")?),
            false => None,
        };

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
        // Optional: absent is none, but present must be a host name on
        // another provider than the primary.
        let dns_fallback = match dns.get("fallback_host") {
            None => None,
            Some(_) => Some(text(dns, "dns.fallback_host")?),
        };
        if let Some(fallback) = &dns_fallback {
            if !host_is_valid(fallback) {
                return Err(format!(
                    "dns.fallback_host: '{fallback}' is not a host name (an IP address will not do)"
                ));
            }
            if same_provider(&dns_host, fallback) {
                return Err(format!(
                    "dns.fallback_host: '{fallback}' is run by the same provider as '{dns_host}' ({}), \
                     so it would likely fail along with it. Choose a fallback from another provider.",
                    provider(fallback)
                ));
            }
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
            dns_fallback,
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
            // Optional: absent is off, but present must be true or false.
            wifi: match connect {
                Some(connect) if connect.contains_key("wifi") => flag(connect, "connect.wifi")?,
                _ => false,
            },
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
             provider_host = {host}\n\
             # The filter the phone switches to while the one above does not answer, from another\n\
             # provider. Leave it out for none. Changing it is always delayed.\n\
             {fallback}\n\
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
             # Apps with a VPN are suspended unless listed here, whatever the install policy.\n\
             allowlist = {allowlist}\n\
             # Other browsers that may be used. Unsupported ones (Samsung Internet, Firefox, Opera)\n\
             # ignore the [chrome] settings below; see the Browsers page of the guide.\n\
             browser_allowlist = {browsers}\n\n\
             [chrome]\n\
             # Also blocks the search engines that nothing holds to SafeSearch.\n\
             force_safesearch = {safesearch}\n\
             disable_incognito = {incognito}\n\
             # Chrome's own filter of adult sites, by Google's classification. Other browsers may ignore it.\n\
             safe_sites = {safe_sites}\n\
             # These apply in Chrome and the other supported browsers, beside a list of QuitLock's own (the\n\
             # Browsers page of the guide names each site). An allowlist entry that names one of those\n\
             # opens it. It cannot unblock a domain that the DNS provider blocks.\n\
             url_blocklist = {url_block}\n\
             url_allowlist = {url_allow}\n\n\
             [connect]\n\
             # Let a computer you set up for it connect over Wi-Fi while QuitLock is open on the phone.\n\
             # The phone's own switch (Settings, Extras) decides after that: a change here moves it, and\n\
             # turning it on this way waits out the delay.\n\
             wifi = {wifi}\n",
            host = toml::Value::String(self.dns_host.clone()),
            fallback = match &self.dns_fallback {
                Some(f) => format!("fallback_host = {}\n", toml::Value::String(f.clone())),
                None => "# fallback_host = \"\"\n".to_string(),
            },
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
            wifi = self.wifi,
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

/// Whether the phone is likely to need this app, and so will not suspend it.
pub fn needed_by_phone(package: &str) -> bool {
    NEEDED_BY_PHONE.contains(&package)
}

/// Blocklist entries that name an app the phone is likely to need, and so
/// will not suspend while it needs it.
pub fn blocklisted_but_needed(config: &Config) -> Vec<&str> {
    config
        .app_blocklist
        .iter()
        .map(String::as_str)
        .filter(|name| needed_by_phone(name))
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
    if current.dns_fallback != proposed.dns_fallback {
        let named = |f: &Option<String>| f.clone().unwrap_or_else(|| "none".into());
        push(
            format!(
                "fallback DNS filter: {} -> {}",
                named(&current.dns_fallback),
                named(&proposed.dns_fallback)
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
    // The other way round: letting computers in over Wi-Fi loosens, as every
    // phone has classified it since 1.0.0-rc5. The switch on the phone is not
    // a config change.
    if current.wifi != proposed.wifi {
        push(
            format!(
                "connecting over Wi-Fi: turned {}",
                if proposed.wifi { "on" } else { "off" }
            ),
            !proposed.wifi,
        );
    }
    changes
}

/// Preview of the phone's classifier.
pub fn is_tightening(current: &Config, proposed: &Config) -> bool {
    diff(current, proposed).iter().all(|c| c.tightening)
}

#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;
