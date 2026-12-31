package org.quitlock

import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.os.Bundle
import dev.t342.tracemark.logger
import org.quitlock.core.Browsers
import org.quitlock.core.Config
import org.quitlock.core.StandardSites

/** The developer log (docs/src/dev/debugging.md). Under `Enforcer`, so a rule for that covers it. */
private val trace = logger("Enforcer.Browsers")

/**
 * The managed configuration of the Chromium browsers QuitLock configures
 * (docs/src/design/enforcement.md, "Browsers"). Part of [Enforcer], which
 * calls it under its policy lock.
 */
internal class BrowserPolicy(
    private val dpm: DevicePolicyManager,
    private val admin: ComponentName,
    private val config: () -> Config,
) {
    /**
     * The managed configuration every managed browser gets for the current
     * config. Keys are Chromium policy names, which Chrome and the other
     * Chromium-based browsers in [Browsers] read.
     */
    fun policy(): Bundle {
        val config = config()
        return Bundle().apply {
            // 1 = incognito disabled, 0 = available.
            putInt("IncognitoModeAvailability", if (config.disableIncognito) 1 else 0)
            putBoolean("ForceGoogleSafeSearch", config.forceSafeSearch)
            // Chrome's adult-site filter, from Google's own classification:
            // 0 = off, 1 = filter adult sites. Listed in chrome://policy on
            // Android (S20 FE, 2026-12-14); docs/src/dev/platform-facts.md.
            putInt("SafeSitesFilterBehavior", if (config.safeSites) 1 else 0)
            // The browser's own DNS-over-HTTPS would bypass the system resolver.
            putString("DnsOverHttpsMode", "off")
            // A system proxy, which an adb shell can set and Android restores
            // at each boot, would carry the browser around the DNS filter
            // (docs/src/dev/platform-facts.md, item 2 and item 16).
            putString("ProxyMode", "direct")
            // QuitLock's own sites, then the user's.
            putStringArray("URLBlocklist", StandardSites.forBrowsers(config).toTypedArray())
            putStringArray("URLAllowlist", config.urlAllowlist.sorted().toTypedArray())
        }
    }

    /**
     * Set for every browser in [Browsers.configured], installed or not: a
     * browser installed later then has its configuration before it first
     * opens (docs/src/dev/platform-facts.md, item 2).
     */
    fun apply() {
        val policy = policy()
        for (name in Browsers.configured.sorted()) dpm.setApplicationRestrictions(admin, name, policy)
        // The policy's names only: the lists are the user's.
        trace.debug("configuration applied", "browsers" to Browsers.configured.size, "policies" to policy.keySet().sorted())
    }

    /** Whether every configured browser has exactly the configuration [policy] gives. */
    fun inPlace(): Boolean {
        val want = policy()
        return Browsers.configured.all { name ->
            val have = dpm.getApplicationRestrictions(admin, name)
            have.keySet() == want.keySet() && want.keySet().all { key ->
                @Suppress("DEPRECATION") // Bundle.get: the values are plain types.
                val (a, b) = want.get(key) to have.get(key)
                if (a is Array<*> && b is Array<*>) a.contentEquals(b) else a == b
            }
        }
    }

    /** Remove QuitLock's configuration from the browser [name], at teardown. */
    fun clear(name: String) = dpm.setApplicationRestrictions(admin, name, Bundle.EMPTY)
}
