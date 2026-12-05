package org.quitlock.core

/**
 * Known browsers and whether QuitLock can manage them (docs/src/guide/browsers.md).
 *
 * Verified and candidate browsers are given the policy bundle (site lists,
 * SafeSearch, incognito, secure DNS off) in every build: it costs nothing, and
 * a candidate allowed through `browser_allowlist` then gets what filtering it
 * honours. Only a managed browser ([managed]) is exempt from the browser rule.
 * Every other browser is suspended unless listed in `browser_allowlist`. Browsers
 * are found by what they open (any web link), not by this table: a browser
 * missing from it is simply unsupported. The table adds the managed ones and
 * names the reason for well-known unsupported ones.
 *
 * Kept in step with desktop/core/src/browsers.rs (scripts/check-invariants.sh).
 */
object Browsers {

    enum class Support {
        /** Tested on a phone: honours the policy bundle. Managed in every build. */
        VERIFIED,

        /** Expected to honour the bundle, not yet tested. Managed in dev and tester builds only. */
        CANDIDATE,

        /** Ignores Android managed configuration, or has a way around the DNS filter that no policy turns off. */
        UNSUPPORTED,
    }

    data class Browser(val pkg: String, val name: String, val support: Support, val why: String? = null)

    private const val NO_POLICY = "ignores Android managed settings, so site lists, SafeSearch and incognito settings do not apply"
    private const val PROXY = "has a built-in VPN (a proxy inside the browser) that no Android setting can turn off"

    val KNOWN: List<Browser> = listOf(
        Browser("com.android.chrome", "Chrome", Support.VERIFIED),
        Browser("com.chrome.beta", "Chrome Beta", Support.CANDIDATE),
        Browser("com.chrome.dev", "Chrome Dev", Support.CANDIDATE),
        Browser("com.chrome.canary", "Chrome Canary", Support.CANDIDATE),
        Browser("com.microsoft.emmx", "Microsoft Edge", Support.CANDIDATE),
        Browser("com.brave.browser", "Brave", Support.CANDIDATE),
        Browser("com.vivaldi.browser", "Vivaldi", Support.CANDIDATE),
        Browser("com.sec.android.app.sbrowser", "Samsung Internet", Support.UNSUPPORTED, NO_POLICY),
        Browser("com.sec.android.app.sbrowser.beta", "Samsung Internet Beta", Support.UNSUPPORTED, NO_POLICY),
        Browser("org.mozilla.firefox", "Firefox", Support.UNSUPPORTED, NO_POLICY),
        Browser("org.mozilla.firefox_beta", "Firefox Beta", Support.UNSUPPORTED, NO_POLICY),
        Browser("org.mozilla.fenix", "Firefox Nightly", Support.UNSUPPORTED, NO_POLICY),
        Browser("org.mozilla.focus", "Firefox Focus", Support.UNSUPPORTED, NO_POLICY),
        Browser("org.torproject.torbrowser", "Tor Browser", Support.UNSUPPORTED, "sends all traffic through Tor, around the DNS filter"),
        Browser("com.opera.browser", "Opera", Support.UNSUPPORTED, PROXY),
        Browser("com.opera.gx", "Opera GX", Support.UNSUPPORTED, PROXY),
        Browser("com.opera.mini.native", "Opera Mini", Support.UNSUPPORTED, NO_POLICY),
        Browser("com.duckduckgo.mobile.android", "DuckDuckGo", Support.UNSUPPORTED, NO_POLICY),
    )

    private val byPackage: Map<String, Browser> = KNOWN.associateBy { it.pkg }

    fun of(pkg: String): Browser? = byPackage[pkg]

    /**
     * Browsers exempt from the browser rule: they run unless blocklisted.
     * [trustCandidates] is true in dev and tester builds, so candidates can
     * be tried on a phone before they are marked verified.
     */
    fun managed(trustCandidates: Boolean): Set<String> = KNOWN.filter {
        it.support == Support.VERIFIED || (trustCandidates && it.support == Support.CANDIDATE)
    }.map { it.pkg }.toSet()

    /** Every package given the bundle, whatever the build. */
    val configured: Set<String> = managed(trustCandidates = true)

    const val CHROME = "com.android.chrome"
}
