//! Tests for `config.rs`, kept apart so the module stays readable.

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
    config.wifi = true;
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

/// Released phones do not know `connect.wifi`, so the whole section goes on
/// the wire only when it is on: a config that leaves Wi-Fi off reads the same
/// to them as before. A file always shows it, so it can be found.
#[test]
fn wifi_is_on_the_wire_only_when_on() {
    let section = |config: &Config| {
        let Value::Object(root) = config.to_value() else {
            unreachable!()
        };
        root.get("connect").cloned()
    };
    let mut config = Config::default_config();
    assert_eq!(section(&config), None);
    assert!(config.to_toml().contains("[connect]\n"));
    config.wifi = true;
    assert_eq!(
        section(&config),
        Some(Value::object([("wifi", Value::Bool(true))]))
    );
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
