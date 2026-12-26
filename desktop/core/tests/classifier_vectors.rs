//! Shared cases for config validation and the tightening classifier, written
//! to `protocol/vectors/classifier.json` and read by the Kotlin tests.
//!
//! Each case states its expected answer here, by hand. This test checks the
//! CLI's own preview against them; the Kotlin test checks the phone's
//! classifier, which is the one that matters. Regenerate with:
//!
//!     QUITLOCK_REGEN_VECTORS=1 cargo test --test classifier_vectors

use quitlock_core::cjson::Value;
use quitlock_core::config::{Config, is_tightening};
use serde_json::{Value as Json, json};

fn base() -> Json {
    json!({
        "schema": 1,
        "dns": { "provider_host": "family-filter-dns.cleanbrowsing.org" },
        "delay": { "tier": "medium" },
        "apps": {
            "install_policy": "trusted_installers",
            "trusted_installers": ["com.android.vending", "org.fdroid.fdroid"],
            "blocklist": ["com.example.bad"],
            "allowlist": ["com.example.ok", "com.example.fine"],
            "browser_allowlist": ["org.example.browser"],
        },
        "chrome": {
            "force_safesearch": true,
            "disable_incognito": true,
            "url_blocklist": ["bad.example"],
            "url_allowlist": ["good.example", "fine.example"],
        },
    })
}

/// `base()` with the value at `path` replaced (or removed, for `Json::Null`).
fn with(path: &[&str], value: Json) -> Json {
    with_in(base(), path, value)
}

fn with_in(mut root: Json, path: &[&str], value: Json) -> Json {
    let (last, parents) = path.split_last().unwrap();
    let mut at = &mut root;
    for key in parents {
        at = &mut at[*key];
    }
    if value.is_null() {
        at.as_object_mut().unwrap().remove(*last);
    } else {
        at[*last] = value;
    }
    root
}

/// serde_json to canonical JSON. Returns None for values the wire form cannot hold.
fn to_cjson(value: &Json) -> Option<Value> {
    Some(match value {
        Json::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| Some((k.clone(), to_cjson(v)?)))
                .collect::<Option<_>>()?,
        ),
        Json::Array(items) => Value::Array(items.iter().map(to_cjson).collect::<Option<_>>()?),
        Json::String(s) => Value::String(s.clone()),
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Int(n.as_u64()?),
        Json::Null => return None,
    })
}

fn changes() -> Vec<(&'static str, Json, Json, bool)> {
    const T: bool = true; // tightening: applies at once
    const L: bool = false; // loosening: delayed
    let b = base;
    vec![
        // --- tightening ---
        ("identical", b(), b(), T),
        (
            "app_blocklist_add",
            b(),
            with(
                &["apps", "blocklist"],
                json!(["com.example.bad", "com.example.worse"]),
            ),
            T,
        ),
        (
            "url_blocklist_add",
            b(),
            with(
                &["chrome", "url_blocklist"],
                json!(["bad.example", "worse.example"]),
            ),
            T,
        ),
        (
            "app_allowlist_remove",
            b(),
            with(&["apps", "allowlist"], json!(["com.example.ok"])),
            T,
        ),
        (
            "app_allowlist_clear",
            b(),
            with(&["apps", "allowlist"], json!([])),
            T,
        ),
        (
            "browser_allowlist_remove",
            b(),
            with(&["apps", "browser_allowlist"], json!([])),
            T,
        ),
        (
            "trusted_installers_remove",
            b(),
            with(
                &["apps", "trusted_installers"],
                json!(["com.android.vending"]),
            ),
            T,
        ),
        (
            "url_allowlist_remove",
            b(),
            with(&["chrome", "url_allowlist"], json!(["good.example"])),
            T,
        ),
        (
            "tier_raised_one_step",
            b(),
            with(&["delay", "tier"], json!("long")),
            T,
        ),
        (
            "tier_raised_to_max",
            b(),
            with(&["delay", "tier"], json!("very_long")),
            T,
        ),
        (
            "policy_stricter",
            b(),
            with(&["apps", "install_policy"], json!("approval_required")),
            T,
        ),
        (
            "policy_open_to_trusted",
            with(&["apps", "install_policy"], json!("open")),
            b(),
            T,
        ),
        (
            "safesearch_turned_on",
            with(&["chrome", "force_safesearch"], json!(false)),
            b(),
            T,
        ),
        (
            "incognito_block_turned_on",
            with(&["chrome", "disable_incognito"], json!(false)),
            b(),
            T,
        ),
        // chrome.safe_sites is optional: absent is the same as false.
        (
            "safe_sites_turned_on",
            b(),
            with(&["chrome", "safe_sites"], json!(true)),
            T,
        ),
        (
            "safe_sites_false_turned_on",
            with(&["chrome", "safe_sites"], json!(false)),
            with(&["chrome", "safe_sites"], json!(true)),
            T,
        ),
        (
            "safe_sites_false_left_out",
            with(&["chrome", "safe_sites"], json!(false)),
            b(),
            T,
        ),
        // connect.wifi is optional, in an optional section: absent is the same as false.
        (
            "wifi_turned_off",
            with(&["connect"], json!({ "wifi": true })),
            with(&["connect"], json!({ "wifi": false })),
            T,
        ),
        (
            "wifi_left_out_when_on",
            with(&["connect"], json!({ "wifi": true })),
            b(),
            T,
        ),
        (
            "wifi_false_left_out",
            with(&["connect"], json!({ "wifi": false })),
            b(),
            T,
        ),
        (
            "connect_section_empty",
            b(),
            with(&["connect"], json!({})),
            T,
        ),
        (
            "list_reordered_only",
            b(),
            with(
                &["apps", "allowlist"],
                json!(["com.example.fine", "com.example.ok"]),
            ),
            T,
        ),
        (
            "list_duplicates_only",
            b(),
            with(
                &["apps", "blocklist"],
                json!(["com.example.bad", "com.example.bad"]),
            ),
            T,
        ),
        (
            "several_tightening_changes",
            b(),
            with_in(
                with_in(
                    with(&["delay", "tier"], json!("very_long")),
                    &["apps", "blocklist"],
                    json!(["com.example.bad", "com.example.x"]),
                ),
                &["chrome", "url_allowlist"],
                json!([]),
            ),
            T,
        ),
        (
            "fallback_unchanged_tier_raised",
            with(&["dns", "fallback_host"], json!("filter.example.net")),
            with_in(
                with(&["dns", "fallback_host"], json!("filter.example.net")),
                &["delay", "tier"],
                json!("long"),
            ),
            T,
        ),
        // --- loosening ---
        (
            "dns_host_changed",
            b(),
            with(&["dns", "provider_host"], json!("dns.example.org")),
            L,
        ),
        (
            "dns_host_case_changed",
            b(),
            with(
                &["dns", "provider_host"],
                json!("Family-Filter-DNS.cleanbrowsing.org"),
            ),
            L,
        ),
        (
            "fallback_added",
            b(),
            with(&["dns", "fallback_host"], json!("filter.example.net")),
            L,
        ),
        (
            "fallback_removed",
            with(&["dns", "fallback_host"], json!("filter.example.net")),
            b(),
            L,
        ),
        (
            "fallback_changed",
            with(&["dns", "fallback_host"], json!("filter.example.net")),
            with(&["dns", "fallback_host"], json!("filter.example.com")),
            L,
        ),
        (
            "fallback_case_changed",
            with(&["dns", "fallback_host"], json!("filter.example.net")),
            with(&["dns", "fallback_host"], json!("Filter.Example.net")),
            L,
        ),
        (
            "fallback_and_primary_swapped",
            with(&["dns", "fallback_host"], json!("filter.example.net")),
            with_in(
                with(
                    &["dns", "fallback_host"],
                    json!("family-filter-dns.cleanbrowsing.org"),
                ),
                &["dns", "provider_host"],
                json!("filter.example.net"),
            ),
            L,
        ),
        (
            "tier_lowered",
            b(),
            with(&["delay", "tier"], json!("short")),
            L,
        ),
        (
            "tier_lowered_from_max",
            with(&["delay", "tier"], json!("very_long")),
            with(&["delay", "tier"], json!("long")),
            L,
        ),
        (
            "policy_looser",
            b(),
            with(&["apps", "install_policy"], json!("open")),
            L,
        ),
        (
            "policy_approval_to_trusted",
            with(&["apps", "install_policy"], json!("approval_required")),
            b(),
            L,
        ),
        (
            "app_blocklist_remove",
            b(),
            with(&["apps", "blocklist"], json!([])),
            L,
        ),
        (
            "url_blocklist_remove",
            b(),
            with(&["chrome", "url_blocklist"], json!([])),
            L,
        ),
        (
            "app_allowlist_add",
            b(),
            with(
                &["apps", "allowlist"],
                json!(["com.example.ok", "com.example.fine", "com.example.new"]),
            ),
            L,
        ),
        (
            "browser_allowlist_add",
            b(),
            with(
                &["apps", "browser_allowlist"],
                json!(["org.example.browser", "org.example.other"]),
            ),
            L,
        ),
        (
            "trusted_installers_add",
            b(),
            with(
                &["apps", "trusted_installers"],
                json!([
                    "com.android.vending",
                    "org.fdroid.fdroid",
                    "com.example.store"
                ]),
            ),
            L,
        ),
        (
            "url_allowlist_add",
            b(),
            with(
                &["chrome", "url_allowlist"],
                json!(["good.example", "fine.example", "new.example"]),
            ),
            L,
        ),
        (
            "safesearch_turned_off",
            b(),
            with(&["chrome", "force_safesearch"], json!(false)),
            L,
        ),
        (
            "incognito_block_turned_off",
            b(),
            with(&["chrome", "disable_incognito"], json!(false)),
            L,
        ),
        (
            "safe_sites_turned_off",
            with(&["chrome", "safe_sites"], json!(true)),
            with(&["chrome", "safe_sites"], json!(false)),
            L,
        ),
        (
            "safe_sites_left_out_when_on",
            with(&["chrome", "safe_sites"], json!(true)),
            b(),
            L,
        ),
        // Letting computers in over Wi-Fi widens who can reach the phone.
        (
            "wifi_turned_on",
            b(),
            with(&["connect"], json!({ "wifi": true })),
            L,
        ),
        (
            "wifi_false_turned_on",
            with(&["connect"], json!({ "wifi": false })),
            with(&["connect"], json!({ "wifi": true })),
            L,
        ),
        (
            "wifi_turned_on_with_tightening",
            with(&["chrome", "force_safesearch"], json!(false)),
            with(&["connect"], json!({ "wifi": true })),
            L,
        ),
        (
            "connect_unknown_key",
            b(),
            with(&["connect"], json!({ "wifi": false, "other": true })),
            L,
        ),
        (
            "blocklist_entry_replaced",
            b(),
            with(&["apps", "blocklist"], json!(["com.example.other"])),
            L,
        ),
        (
            "blocklist_entry_case_changed",
            b(),
            with(&["apps", "blocklist"], json!(["com.example.Bad"])),
            L,
        ),
        (
            "allowlist_entry_replaced",
            b(),
            with(
                &["apps", "allowlist"],
                json!(["com.example.ok", "com.example.swapped"]),
            ),
            L,
        ),
        (
            "url_blocklist_entry_narrowed",
            b(),
            with(&["chrome", "url_blocklist"], json!(["bad.example/page"])),
            L,
        ),
        (
            "tightening_mixed_with_one_loosening",
            b(),
            with_in(
                with(&["delay", "tier"], json!("very_long")),
                &["chrome", "url_allowlist"],
                json!(["good.example", "fine.example", "x.example"]),
            ),
            L,
        ),
        (
            "tier_raised_but_flag_off",
            b(),
            with_in(
                with(&["delay", "tier"], json!("very_long")),
                &["chrome", "force_safesearch"],
                json!(false),
            ),
            L,
        ),
        // --- unknown keys: always loosening, whichever side has them ---
        (
            "unknown_root_key_added",
            b(),
            with(&["telemetry"], json!(true)),
            L,
        ),
        (
            "unknown_section_key_added",
            b(),
            with(&["chrome", "allow_everything"], json!(true)),
            L,
        ),
        (
            "unknown_section_added",
            b(),
            with(&["vpn"], json!({ "allowed": true })),
            L,
        ),
        (
            "unknown_key_removed",
            with(&["apps", "mystery"], json!(1)),
            b(),
            L,
        ),
        (
            "unknown_key_unchanged",
            with(&["apps", "mystery"], json!(1)),
            with(&["apps", "mystery"], json!(1)),
            L,
        ),
        (
            "unknown_key_with_tightening",
            b(),
            with_in(
                with(&["apps", "mystery"], json!([])),
                &["delay", "tier"],
                json!("very_long"),
            ),
            L,
        ),
    ]
}

fn validity() -> Vec<(&'static str, Json, bool)> {
    let long_list: Vec<String> = (0..1001).map(|i| format!("com.example.a{i}")).collect();
    vec![
        ("base", base(), true),
        (
            "empty_lists",
            with_in(
                with(&["apps", "blocklist"], json!([])),
                &["chrome", "url_allowlist"],
                json!([]),
            ),
            true,
        ),
        ("unknown_root_key", with(&["telemetry"], json!(true)), true),
        (
            "unknown_section_key",
            with(&["dns", "fallback"], json!("x")),
            true,
        ),
        (
            "fallback_set",
            with(
                &["dns", "fallback_host"],
                json!("family.cloudflare-dns.com"),
            ),
            true,
        ),
        (
            "fallback_same_host",
            with(
                &["dns", "fallback_host"],
                json!("family-filter-dns.cleanbrowsing.org"),
            ),
            false,
        ),
        (
            "fallback_same_provider",
            with(
                &["dns", "fallback_host"],
                json!("adult-filter-dns.cleanbrowsing.org"),
            ),
            false,
        ),
        (
            "fallback_same_provider_other_case",
            with(
                &["dns", "fallback_host"],
                json!("Adult-Filter-DNS.CleanBrowsing.ORG"),
            ),
            false,
        ),
        (
            "fallback_same_provider_known_alias",
            with_in(
                with(&["dns", "provider_host"], json!("one.one.one.one")),
                &["dns", "fallback_host"],
                json!("family.cloudflare-dns.com"),
            ),
            false,
        ),
        (
            "fallback_country_domain_other_provider",
            with_in(
                with(&["dns", "provider_host"], json!("dns.first.co.uk")),
                &["dns", "fallback_host"],
                json!("dns.second.co.uk"),
            ),
            true,
        ),
        (
            "fallback_country_domain_same_provider",
            with_in(
                with(&["dns", "provider_host"], json!("dns.first.co.uk")),
                &["dns", "fallback_host"],
                json!("dot.first.co.uk"),
            ),
            false,
        ),
        (
            "fallback_ip",
            with(&["dns", "fallback_host"], json!("1.1.1.3")),
            false,
        ),
        (
            "fallback_empty",
            with(&["dns", "fallback_host"], json!("")),
            false,
        ),
        (
            "fallback_number",
            with(&["dns", "fallback_host"], json!(5)),
            false,
        ),
        (
            "url_patterns",
            with(
                &["chrome", "url_blocklist"],
                json!(["*", "https://a.example/path?q=1", ".example.org", "[::1]"]),
            ),
            true,
        ),
        (
            "list_of_1000",
            with(&["apps", "blocklist"], json!(long_list[..1000])),
            true,
        ),
        ("schema_missing", with(&["schema"], Json::Null), false),
        ("schema_two", with(&["schema"], json!(2)), false),
        ("schema_zero", with(&["schema"], json!(0)), false),
        ("schema_string", with(&["schema"], json!("1")), false),
        ("dns_section_missing", with(&["dns"], Json::Null), false),
        ("delay_section_missing", with(&["delay"], Json::Null), false),
        ("apps_section_missing", with(&["apps"], Json::Null), false),
        (
            "chrome_section_missing",
            with(&["chrome"], Json::Null),
            false,
        ),
        ("section_not_object", with(&["delay"], json!("long")), false),
        (
            "dns_host_missing",
            with(&["dns", "provider_host"], Json::Null),
            false,
        ),
        (
            "dns_host_empty",
            with(&["dns", "provider_host"], json!("")),
            false,
        ),
        (
            "dns_host_ip",
            with(&["dns", "provider_host"], json!("1.1.1.1")),
            false,
        ),
        (
            "dns_host_single_label",
            with(&["dns", "provider_host"], json!("localhost")),
            false,
        ),
        (
            "dns_host_with_port",
            with(&["dns", "provider_host"], json!("dns.example.org:853")),
            false,
        ),
        (
            "dns_host_url",
            with(&["dns", "provider_host"], json!("https://dns.example.org")),
            false,
        ),
        (
            "dns_host_number",
            with(&["dns", "provider_host"], json!(5)),
            false,
        ),
        (
            "tier_unknown",
            with(&["delay", "tier"], json!("none")),
            false,
        ),
        (
            "tier_uppercase",
            with(&["delay", "tier"], json!("LONG")),
            false,
        ),
        ("tier_number", with(&["delay", "tier"], json!(24)), false),
        (
            "policy_unknown",
            with(&["apps", "install_policy"], json!("anything")),
            false,
        ),
        (
            "policy_missing",
            with(&["apps", "install_policy"], Json::Null),
            false,
        ),
        (
            "flag_as_string",
            with(&["chrome", "force_safesearch"], json!("true")),
            false,
        ),
        (
            "flag_as_number",
            with(&["chrome", "disable_incognito"], json!(1)),
            false,
        ),
        (
            "flag_missing",
            with(&["chrome", "disable_incognito"], Json::Null),
            false,
        ),
        (
            "safe_sites_on",
            with(&["chrome", "safe_sites"], json!(true)),
            true,
        ),
        (
            "safe_sites_as_string",
            with(&["chrome", "safe_sites"], json!("true")),
            false,
        ),
        (
            "safe_sites_as_number",
            with(&["chrome", "safe_sites"], json!(1)),
            false,
        ),
        ("wifi_on", with(&["connect"], json!({ "wifi": true })), true),
        (
            "connect_empty_is_valid",
            with(&["connect"], json!({})),
            true,
        ),
        (
            "connect_unknown_key_is_valid",
            with(&["connect"], json!({ "other": true })),
            true,
        ),
        (
            "connect_not_a_section",
            with(&["connect"], json!(true)),
            false,
        ),
        (
            "wifi_as_string",
            with(&["connect"], json!({ "wifi": "true" })),
            false,
        ),
        (
            "wifi_as_number",
            with(&["connect"], json!({ "wifi": 1 })),
            false,
        ),
        (
            "list_missing",
            with(&["apps", "blocklist"], Json::Null),
            false,
        ),
        (
            "list_as_string",
            with(&["apps", "allowlist"], json!("com.example.ok")),
            false,
        ),
        (
            "list_entry_number",
            with(&["apps", "blocklist"], json!([5])),
            false,
        ),
        (
            "list_entry_empty",
            with(&["chrome", "url_blocklist"], json!([""])),
            false,
        ),
        (
            "list_entry_nested",
            with(&["apps", "blocklist"], json!([["com.example.bad"]])),
            false,
        ),
        (
            "package_with_space",
            with(&["apps", "blocklist"], json!(["not a package"])),
            false,
        ),
        (
            "package_single_part",
            with(&["apps", "allowlist"], json!(["chrome"])),
            false,
        ),
        (
            "package_leading_digit",
            with(&["apps", "trusted_installers"], json!(["com.1example.app"])),
            false,
        ),
        (
            "package_with_dash",
            with(
                &["apps", "browser_allowlist"],
                json!(["org.example-browser.app"]),
            ),
            false,
        ),
        (
            "url_with_space",
            with(&["chrome", "url_allowlist"], json!(["good example"])),
            false,
        ),
        (
            "list_of_1001",
            with(&["apps", "blocklist"], json!(long_list)),
            false,
        ),
    ]
}

fn build() -> Json {
    json!({
        "vector_format": 1,
        "about": "Shared cases for config validation and the tightening classifier. Generated by desktop/core/tests/classifier_vectors.rs; do not edit by hand.",
        "changes": changes().into_iter().map(|(name, current, proposed, tightening)| json!({
            "name": name,
            "current": current,
            "proposed": proposed,
            "expect": if tightening { "tightening" } else { "loosening" },
        })).collect::<Vec<_>>(),
        "configs": validity().into_iter().map(|(name, config, valid)| json!({
            "name": name,
            "config": config,
            "valid": valid,
        })).collect::<Vec<_>>(),
    })
}

fn parse(value: &Json) -> Result<Config, String> {
    Config::from_value(&to_cjson(value).ok_or("not representable")?)
}

#[test]
fn cli_preview_agrees_with_every_case() {
    let mut names = std::collections::BTreeSet::new();
    for (name, current, proposed, tightening) in changes() {
        assert!(names.insert(name), "duplicate case {name}");
        let from = parse(&current).unwrap_or_else(|e| panic!("{name}: current invalid: {e}"));
        let to = parse(&proposed).unwrap_or_else(|e| panic!("{name}: proposed invalid: {e}"));
        assert_eq!(is_tightening(&from, &to), tightening, "{name}");
    }
    for (name, config, valid) in validity() {
        assert!(names.insert(name), "duplicate case {name}");
        assert_eq!(
            parse(&config).is_ok(),
            valid,
            "{name}: {:?}",
            parse(&config).err()
        );
    }
}

#[test]
fn file_on_disk_matches_generator() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../protocol/vectors/classifier.json");
    let expected = build();
    if std::env::var_os("QUITLOCK_REGEN_VECTORS").is_some() {
        std::fs::write(
            &path,
            serde_json::to_string_pretty(&expected).unwrap() + "\n",
        )
        .unwrap();
        return;
    }
    let on_disk: Json = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        on_disk, expected,
        "classifier.json is out of date; see the top of this test"
    );
}
