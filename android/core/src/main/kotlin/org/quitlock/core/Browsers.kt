package org.quitlock.core

/**
 * Known browsers and whether QuitLock can manage them (docs/src/guide/browsers.md).
 *
 * Verified and candidate browsers are given the policy bundle (site lists,
 * SafeSearch, incognito, secure DNS off) in every build: it costs nothing, and
 * a candidate allowed through `browser_allowlist` then gets what filtering it
 * honours. Only a managed browser ([managed]) is exempt from the browser rule.
 * Every other browser is suspended unless listed in `browser_allowlist`. A
 * browser is an app that opens any web link, one that shows another sign of
 * being one ([AppSigns]), or one named here ([isKnown]): some (Tor Browser)
 * do not offer to open links from other apps, so the first test alone misses
 * them. A browser missing from the table is simply unsupported. The table adds the managed ones and names the reason for
 * well-known unsupported ones.
 *
 * Kept in step with desktop/core/src/browsers.rs (scripts/check-invariants.sh).
 */
object Browsers {

    enum class Support {
        /** Tested on a phone: honours the policy bundle. Managed in every build. */
        VERIFIED,

        /** Expected to honour the bundle, not yet tested. Managed in dev builds only. */
        CANDIDATE,

        /** Ignores Android managed configuration, or has a way around the DNS filter that no policy turns off. */
        UNSUPPORTED,
    }

    data class Browser(val pkg: String, val name: String, val support: Support, val why: String? = null)

    private const val NO_POLICY = "ignores Android managed settings, so site lists, SafeSearch and incognito settings do not apply"
    private const val TOR = "sends all traffic through Tor, around the DNS filter"
    private const val TOR_OR_OWN = "sends traffic through Tor or servers of its own, around the DNS filter"
    private const val SAYS_TOR = "says it sends traffic through Tor or a proxy of its own, around the DNS filter"

    val KNOWN: List<Browser> = listOf(
        Browser("com.android.chrome", "Chrome", Support.VERIFIED),
        Browser("com.chrome.beta", "Chrome Beta", Support.CANDIDATE),
        Browser("com.chrome.dev", "Chrome Dev", Support.CANDIDATE),
        Browser("com.chrome.canary", "Chrome Canary", Support.CANDIDATE),
        Browser("com.microsoft.emmx", "Microsoft Edge", Support.CANDIDATE),
        Browser("com.microsoft.emmx.beta", "Microsoft Edge Beta", Support.CANDIDATE),
        Browser("com.microsoft.emmx.dev", "Microsoft Edge Dev", Support.CANDIDATE),
        Browser("com.microsoft.emmx.canary", "Microsoft Edge Canary", Support.CANDIDATE),
        Browser("com.brave.browser", "Brave", Support.CANDIDATE),
        Browser("com.brave.browser_beta", "Brave Beta", Support.CANDIDATE),
        Browser("com.brave.browser_nightly", "Brave Nightly", Support.CANDIDATE),
        Browser("com.vivaldi.browser", "Vivaldi", Support.VERIFIED),
        Browser("com.vivaldi.browser.snapshot", "Vivaldi Snapshot", Support.CANDIDATE),
        // Opera says its free VPN is a proxy inside the browser, which the lock
        // on VPNs does not reach, and documents no managed settings. A phone
        // test has to show that it obeys them and that its VPN stays off
        // before it can be verified (issue #47, docs/src/guide/browsers.md).
        Browser("com.opera.browser", "Opera", Support.CANDIDATE),
        Browser("com.opera.browser.beta", "Opera Beta", Support.CANDIDATE),
        Browser("com.opera.gx", "Opera GX", Support.CANDIDATE),
        Browser("com.sec.android.app.sbrowser", "Samsung Internet", Support.UNSUPPORTED, NO_POLICY),
        Browser("com.sec.android.app.sbrowser.beta", "Samsung Internet Beta", Support.UNSUPPORTED, NO_POLICY),
        Browser("org.mozilla.firefox", "Firefox", Support.UNSUPPORTED, NO_POLICY),
        Browser("org.mozilla.firefox_beta", "Firefox Beta", Support.UNSUPPORTED, NO_POLICY),
        Browser("org.mozilla.fenix", "Firefox Nightly", Support.UNSUPPORTED, NO_POLICY),
        Browser("org.mozilla.focus", "Firefox Focus", Support.UNSUPPORTED, NO_POLICY),
        Browser("org.mozilla.klar", "Firefox Klar", Support.UNSUPPORTED, NO_POLICY),
        Browser("org.torproject.torbrowser", "Tor Browser", Support.UNSUPPORTED, TOR),
        Browser("org.torproject.torbrowser_alpha", "Tor Browser Alpha", Support.UNSUPPORTED, TOR),
        // Not the Tor Project's. On the Play Store as "Dark Web Browser : OrNET".
        Browser("com.ornet.torbrowser", "OrNET", Support.UNSUPPORTED, TOR_OR_OWN),
        // More from the Play Store, with Tor or a proxy built in by what their
        // pages there say; none was tried. Most should be found by their signs
        // too ([AppSigns]). Added 2026-12-26 with the owner's approval.
        Browser("com.deveem.private.browser", "Proxy Browser", Support.UNSUPPORTED, SAYS_TOR),
        Browser("com.darkwebstudio.browser", "Dark Web Browser: Secure", Support.UNSUPPORTED, SAYS_TOR),
        Browser("birapp.dark.web", "Dark Web", Support.UNSUPPORTED, SAYS_TOR),
        Browser("birapp.dark.web.private", "Dark Web Private", Support.UNSUPPORTED, SAYS_TOR),
        Browser("com.pentaloop.torbrowser", "VPN + TOR Browser", Support.UNSUPPORTED, SAYS_TOR),
        Browser("com.torry", "Torry", Support.UNSUPPORTED, SAYS_TOR),
        Browser("com.wnion.browser", "Wnion Browser", Support.UNSUPPORTED, SAYS_TOR),
        Browser("cam.browser.privacy.web", "Darkweb for TOR Onion Browser", Support.UNSUPPORTED, SAYS_TOR),
        Browser("dev.montzr.shadowbrowser", "Shadow Browser", Support.UNSUPPORTED, SAYS_TOR),
        Browser("tor.private.web.browser.app", "Tor Private Web Browser", Support.UNSUPPORTED, SAYS_TOR),
        Browser("com.staroweb.app", "Staro", Support.UNSUPPORTED, SAYS_TOR),
        Browser("com.opera.mini.native", "Opera Mini", Support.UNSUPPORTED, NO_POLICY),
        Browser("com.duckduckgo.mobile.android", "DuckDuckGo", Support.UNSUPPORTED, NO_POLICY),
    )

    private val byPackage: Map<String, Browser> = KNOWN.associateBy { it.pkg }

    fun of(pkg: String): Browser? = byPackage[pkg]

    /** Whether [pkg] is a browser by name, whatever links it says it opens. */
    fun isKnown(pkg: String): Boolean = pkg in byPackage

    /**
     * Browsers exempt from the browser rule: they run unless blocklisted.
     * [trustCandidates] is true in dev builds (tester mode too), so candidates can
     * be tried on a phone before they are marked verified.
     */
    fun managed(trustCandidates: Boolean): Set<String> = KNOWN.filter {
        it.support == Support.VERIFIED || (trustCandidates && it.support == Support.CANDIDATE)
    }.map { it.pkg }.toSet()

    /** Every package given the bundle, whatever the build. */
    val configured: Set<String> = managed(trustCandidates = true)

    const val CHROME = "com.android.chrome"
}
