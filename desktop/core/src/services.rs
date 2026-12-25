//! Services that show adult content among their other posts, for the
//! settings' "Block a service" (docs/src/guide/content-in-apps.md). The DNS
//! filter cannot tell such posts from the rest, so blocking one means its
//! app and its web sites together. Nothing here is blocked by itself:
//! choosing a service only adds to the config's own lists.
//!
//! Kept in step with
//! android/core/src/main/kotlin/org/quitlock/core/Services.kt
//! (scripts/check-invariants.sh).

use crate::config::Config;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Service {
    pub name: &'static str,
    pub packages: &'static [&'static str],
    /// Hosts, which Chrome's URL lists match with their subdomains
    /// (docs/src/dev/platform-facts.md, item 40).
    pub sites: &'static [&'static str],
}

const fn s(
    name: &'static str,
    packages: &'static [&'static str],
    sites: &'static [&'static str],
) -> Service {
    Service {
        name,
        packages,
        sites,
    }
}

pub const KNOWN: &[Service] = &[
    s(
        "X (Twitter)",
        &["com.twitter.android"],
        &["x.com", "twitter.com"],
    ),
    s("Bluesky", &["xyz.blueskyweb.app"], &["bsky.app"]),
    s(
        "Reddit",
        &["com.reddit.frontpage"],
        &["reddit.com", "redd.it"],
    ),
    s("Tumblr", &["com.tumblr"], &["tumblr.com"]),
    s("Pixiv", &["jp.pxv.android"], &["pixiv.net"]),
];

impl Service {
    /// Whether `config` already blocks all of this service.
    pub fn is_blocked(&self, config: &Config) -> bool {
        self.packages
            .iter()
            .all(|p| config.app_blocklist.contains(*p))
            && self
                .sites
                .iter()
                .all(|s| config.url_blocklist.contains(*s) && !config.url_allowlist.contains(*s))
    }

    /// Block this service in `config`. Its sites leave the allowed sites
    /// too, since Chrome lets an allowed site win over the same one blocked.
    /// An allowed part of a site (`old.reddit.com`) stays: the user chose
    /// it. This only ever tightens.
    pub fn block(&self, config: &mut Config) {
        for package in self.packages {
            config.app_blocklist.insert(package.to_string());
        }
        for site in self.sites {
            config.url_blocklist.insert(site.to_string());
            config.url_allowlist.remove(*site);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{diff, package_ok, url_ok};

    #[test]
    fn every_entry_is_valid_and_listed_once() {
        let packages: Vec<_> = KNOWN.iter().flat_map(|s| s.packages).collect();
        for (i, package) in packages.iter().enumerate() {
            assert!(package_ok(package), "{package}");
            assert!(!packages[i + 1..].contains(package), "{package} twice");
            assert!(crate::browsers::of(package).is_none(), "{package}");
        }
        for site in KNOWN.iter().flat_map(|s| s.sites) {
            assert!(url_ok(site), "{site}");
        }
    }

    /// It applies at once on an armed phone, so it must never count as loosening.
    #[test]
    fn blocking_only_ever_tightens_and_twice_changes_nothing() {
        let allowing = Config {
            app_allowlist: KNOWN
                .iter()
                .flat_map(|s| s.packages)
                .map(|p| p.to_string())
                .collect(),
            url_allowlist: KNOWN
                .iter()
                .flat_map(|s| s.sites)
                .map(|s| s.to_string())
                .collect(),
            ..Config::default_config()
        };
        for start in [Config::default_config(), allowing] {
            for service in KNOWN {
                assert!(!service.is_blocked(&start), "{}", service.name);
                let mut blocked = start.clone();
                service.block(&mut blocked);
                assert!(service.is_blocked(&blocked), "{}", service.name);
                let changes = diff(&start, &blocked);
                assert!(!changes.is_empty(), "{}", service.name);
                assert!(changes.iter().all(|c| c.tightening), "{}", service.name);
                let once = blocked.clone();
                service.block(&mut blocked);
                assert_eq!(once, blocked, "{}", service.name);
            }
        }
    }

    #[test]
    fn an_allowed_part_of_a_site_stays() {
        let reddit = KNOWN.iter().find(|s| s.name == "Reddit").unwrap();
        let mut config = Config::default_config();
        for site in ["reddit.com", "old.reddit.com"] {
            config.url_allowlist.insert(site.into());
        }
        reddit.block(&mut config);
        assert_eq!(
            config.url_allowlist.into_iter().collect::<Vec<_>>(),
            ["old.reddit.com"]
        );
    }
}
