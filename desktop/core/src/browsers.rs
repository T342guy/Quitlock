//! Known browsers and whether QuitLock can manage them
//! (docs/src/guide/browsers.md). The phone's rule is in
//! android/core/src/main/kotlin/org/quitlock/core/Browsers.kt; this copy is
//! only for warnings, and scripts/check-invariants.sh keeps the two lists
//! of packages the same.

/// How far QuitLock can manage a browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    /// Tested on a phone: honours the policy bundle. Managed in every build.
    Verified,
    /// Expected to honour the bundle, not yet tested. Managed in dev builds only.
    Candidate,
    /// Ignores Android managed configuration, or has a way around the DNS
    /// filter that no policy turns off.
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Browser {
    pub package: &'static str,
    pub name: &'static str,
    pub support: Support,
    /// Why an unsupported browser cannot be managed.
    pub why: Option<&'static str>,
}

const NO_POLICY: &str = "ignores Android managed settings, so site lists, SafeSearch and incognito settings do not apply";
const TOR: &str = "sends all traffic through Tor, around the DNS filter";
const TOR_OR_OWN: &str = "sends traffic through Tor or servers of its own, around the DNS filter";
const SAYS_TOR: &str =
    "says it sends traffic through Tor or a proxy of its own, around the DNS filter";

const fn b(package: &'static str, name: &'static str, support: Support) -> Browser {
    Browser {
        package,
        name,
        support,
        why: None,
    }
}

const fn unsupported(package: &'static str, name: &'static str, why: &'static str) -> Browser {
    Browser {
        package,
        name,
        support: Support::Unsupported,
        why: Some(why),
    }
}

pub const KNOWN: &[Browser] = &[
    b("com.android.chrome", "Chrome", Support::Verified),
    b("com.chrome.beta", "Chrome Beta", Support::Candidate),
    b("com.chrome.dev", "Chrome Dev", Support::Candidate),
    b("com.chrome.canary", "Chrome Canary", Support::Candidate),
    b("com.microsoft.emmx", "Microsoft Edge", Support::Candidate),
    b(
        "com.microsoft.emmx.beta",
        "Microsoft Edge Beta",
        Support::Candidate,
    ),
    b(
        "com.microsoft.emmx.dev",
        "Microsoft Edge Dev",
        Support::Candidate,
    ),
    b(
        "com.microsoft.emmx.canary",
        "Microsoft Edge Canary",
        Support::Candidate,
    ),
    b("com.brave.browser", "Brave", Support::Candidate),
    b("com.brave.browser_beta", "Brave Beta", Support::Candidate),
    b(
        "com.brave.browser_nightly",
        "Brave Nightly",
        Support::Candidate,
    ),
    b("com.vivaldi.browser", "Vivaldi", Support::Verified),
    b(
        "com.vivaldi.browser.snapshot",
        "Vivaldi Snapshot",
        Support::Candidate,
    ),
    // Its free VPN is a proxy inside the browser; why it is a candidate
    // all the same is in Browsers.kt.
    b("com.opera.browser", "Opera", Support::Candidate),
    b("com.opera.browser.beta", "Opera Beta", Support::Candidate),
    b("com.opera.gx", "Opera GX", Support::Candidate),
    unsupported(
        "com.sec.android.app.sbrowser",
        "Samsung Internet",
        NO_POLICY,
    ),
    unsupported(
        "com.sec.android.app.sbrowser.beta",
        "Samsung Internet Beta",
        NO_POLICY,
    ),
    unsupported("org.mozilla.firefox", "Firefox", NO_POLICY),
    unsupported("org.mozilla.firefox_beta", "Firefox Beta", NO_POLICY),
    unsupported("org.mozilla.fenix", "Firefox Nightly", NO_POLICY),
    unsupported("org.mozilla.focus", "Firefox Focus", NO_POLICY),
    unsupported("org.mozilla.klar", "Firefox Klar", NO_POLICY),
    unsupported("org.torproject.torbrowser", "Tor Browser", TOR),
    unsupported("org.torproject.torbrowser_alpha", "Tor Browser Alpha", TOR),
    // Not the Tor Project's. On the Play Store as "Dark Web Browser : OrNET".
    unsupported("com.ornet.torbrowser", "OrNET", TOR_OR_OWN),
    // More from the Play Store, by what their pages there say; none was tried.
    unsupported("com.deveem.private.browser", "Proxy Browser", SAYS_TOR),
    unsupported(
        "com.darkwebstudio.browser",
        "Dark Web Browser: Secure",
        SAYS_TOR,
    ),
    unsupported("birapp.dark.web", "Dark Web", SAYS_TOR),
    unsupported("birapp.dark.web.private", "Dark Web Private", SAYS_TOR),
    unsupported("com.pentaloop.torbrowser", "VPN + TOR Browser", SAYS_TOR),
    unsupported("com.torry", "Torry", SAYS_TOR),
    unsupported("com.wnion.browser", "Wnion Browser", SAYS_TOR),
    unsupported(
        "cam.browser.privacy.web",
        "Darkweb for TOR Onion Browser",
        SAYS_TOR,
    ),
    unsupported("dev.montzr.shadowbrowser", "Shadow Browser", SAYS_TOR),
    unsupported(
        "tor.private.web.browser.app",
        "Tor Private Web Browser",
        SAYS_TOR,
    ),
    unsupported("com.staroweb.app", "Staro", SAYS_TOR),
    unsupported("com.opera.mini.native", "Opera Mini", NO_POLICY),
    unsupported("com.duckduckgo.mobile.android", "DuckDuckGo", NO_POLICY),
];

pub fn of(package: &str) -> Option<&'static Browser> {
    KNOWN.iter().find(|b| b.package == package)
}

/// Warnings about `browser_allowlist` entries: a known browser that ignores
/// QuitLock's settings (allowing it leaves only the DNS filter), and one
/// QuitLock already manages (listing it is not needed).
pub fn allowlist_warnings<'a>(allowlist: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    let mut warnings = Vec::new();
    for package in allowlist {
        let Some(browser) = of(package) else { continue };
        match browser.support {
            Support::Unsupported => warnings.push(format!(
                "browser_allowlist names {} ({package}), which {}. If you allow it, none of QuitLock's \
                 browser settings apply to it.",
                browser.name,
                browser.why.unwrap_or(NO_POLICY)
            )),
            Support::Verified => warnings.push(format!(
                "browser_allowlist names {} ({package}), which QuitLock already manages; \
                 listing it is not needed.",
                browser.name
            )),
            // Given the settings, but not yet known to honour them.
            Support::Candidate => warnings.push(format!(
                "browser_allowlist names {} ({package}), which is given QuitLock's browser settings \
                 but is not yet tested with them. Until it is, check that blocked sites stay \
                 blocked there, also with any VPN of its own turned on: one built into the browser \
                 goes around the DNS filter.",
                browser.name
            )),
        }
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_package_once_and_unsupported_ones_say_why() {
        for (i, a) in KNOWN.iter().enumerate() {
            assert!(
                KNOWN[i + 1..].iter().all(|b| b.package != a.package),
                "{} listed twice",
                a.package
            );
            assert_eq!(
                a.support == Support::Unsupported,
                a.why.is_some(),
                "{}",
                a.package
            );
        }
    }

    #[test]
    fn allowlist_warnings_name_the_browser() {
        let list = [
            "com.sec.android.app.sbrowser".to_string(),
            "com.android.chrome".to_string(),
            "com.example.unknown".to_string(),
            "com.opera.gx".to_string(),
        ];
        let warnings = allowlist_warnings(&list);
        assert_eq!(warnings.len(), 3);
        assert!(warnings[0].contains("Samsung Internet"));
        assert!(warnings[1].contains("already manages"));
        // A candidate: its own VPN may go around the filter.
        assert!(warnings[2].contains("Opera GX") && warnings[2].contains("VPN of its own"));
    }
}
