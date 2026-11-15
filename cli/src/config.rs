//! The config as it travels in bundles. Reading and validating the TOML
//! config file arrives with `quitlock config` (milestone 4).

use crate::cjson::Value;

pub const DEFAULT_DNS_HOST: &str = "family-filter-dns.cleanbrowsing.org";

/// The defaults from QUITLOCK_SPEC.md section 12.
pub fn default_config() -> Value {
    let empty = || Value::strings::<String>([]);
    Value::object([
        ("schema", Value::Int(1)),
        (
            "dns",
            Value::object([("provider_host", Value::string(DEFAULT_DNS_HOST))]),
        ),
        ("delay", Value::object([("tier", Value::string("long"))])),
        (
            "apps",
            Value::object([
                ("install_policy", Value::string("trusted_installers")),
                (
                    "trusted_installers",
                    Value::strings(["com.android.vending", "org.fdroid.fdroid"]),
                ),
                ("blocklist", empty()),
                ("allowlist", empty()),
                ("browser_allowlist", empty()),
            ]),
        ),
        (
            "chrome",
            Value::object([
                ("force_safesearch", Value::Bool(true)),
                ("disable_incognito", Value::Bool(true)),
                ("url_blocklist", empty()),
                ("url_allowlist", empty()),
            ]),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The default config must be byte-identical to the one in the shared
    /// vectors, which is the one the phone-side tests use.
    #[test]
    fn default_matches_the_shared_vectors() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../protocol/vectors/bundles.json"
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
            serde_json::from_slice(&default_config().encode().unwrap()).unwrap();
        assert_eq!(&ours, in_vectors);
    }
}
