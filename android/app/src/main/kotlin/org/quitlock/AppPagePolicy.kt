package org.quitlock

import android.Manifest
import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import dev.t342.tracemark.logger
import org.quitlock.core.Browsers
import org.quitlock.core.Config
import org.quitlock.core.StandardSites

/** The developer log (docs/src/dev/debugging.md). Under `Enforcer`, so a rule for that covers it. */
private val trace = logger("Enforcer.AppPages")

/**
 * QuitLock's own blocked sites ([StandardSites]) inside other apps
 * (docs/src/design/enforcement.md, "Pages inside other apps"). Android's part
 * for showing web pages in an app reads a blocklist from that app's managed
 * configuration (docs/src/dev/platform-facts.md, item 49). Part of
 * [Enforcer], which calls it under its policy lock.
 *
 * Only QuitLock's own list, never the user's blocked or allowed sites: an
 * app can read its configuration, and what someone blocks is nobody else's
 * business (owner, 2026-12-31).
 */
internal class AppPagePolicy(
    context: Context,
    private val dpm: DevicePolicyManager,
    private val admin: ComponentName,
    private val store: StateStore,
    private val config: () -> Config,
) {
    private val pm = context.packageManager
    private val self = context.packageName

    /**
     * Give every app that lacks it the list for the current config, and take
     * it from apps that are gone. Returns a problem for the self-check if
     * an app could not be given it. An app new since the last time is not a
     * problem: it is only given the list.
     */
    fun apply(): List<String> {
        val want = StandardSites.blocked(config()).sorted().toTypedArray()
        val apps = apps()
        val before = store.pageListApps
        // Remembered before it is set, so that a teardown finds each one.
        store.pageListApps = before + apps
        val set = mutableListOf<String>()
        val failed = mutableListOf<String>()
        for (name in apps) {
            try {
                if (listOn(name).contentEquals(want)) continue
                dpm.setApplicationRestrictions(admin, name, Bundle().apply { putStringArray(BLOCKLIST, want) })
                set += name
            } catch (e: RuntimeException) {
                trace.warn("an app could not be given the site list", "app" to name, "then" to "the others still are", cause = e)
                failed += name
            }
        }
        // Android keeps the setting of an app that was uninstalled. One that
        // became a browser QuitLock configures has its configuration from BrowserPolicy.
        val gone = before - apps
        val left = clear(gone - Browsers.configured)
        store.pageListApps = apps + left
        if (set.isNotEmpty() || gone.isNotEmpty()) {
            trace.info("site list for pages in apps", "sites" to want.size, "apps" to apps.size, "set" to set.size, "gone" to gone.size)
        }
        return if (failed.isEmpty()) emptyList()
        else listOf("Search engines and web proxies are not blocked inside " + failed.sorted().joinToString())
    }

    /** Teardown: take the list from every app that has or may have it. Throws if one keeps it, after trying them all. */
    fun clearAll() {
        val left = clear(store.pageListApps + apps())
        store.pageListApps = left
        check(left.isEmpty()) { left.sorted().joinToString() }
    }

    /** Take the list from [names]. Returns those it could not be taken from. */
    private fun clear(names: Set<String>): Set<String> = names.filter { name ->
        try {
            dpm.setApplicationRestrictions(admin, name, Bundle.EMPTY)
            false
        } catch (e: RuntimeException) {
            trace.warn("the site list could not be taken from an app", "app" to name, "then" to "tried again later", cause = e)
            true
        }
    }.toSet()

    private fun listOn(name: String): Array<String>? = dpm.getApplicationRestrictions(admin, name).getStringArray(BLOCKLIST)

    /** Every app that can load a web page, but the browsers with a configuration of their own ([BrowserPolicy]) and QuitLock. */
    private fun apps(): Set<String> {
        val installed = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.getInstalledPackages(PackageManager.PackageInfoFlags.of(0))
        } else {
            @Suppress("DEPRECATION")
            pm.getInstalledPackages(0)
        }
        return installed.map { it.packageName }
            .filter { it != self && it !in Browsers.configured && pm.checkPermission(Manifest.permission.INTERNET, it) == PackageManager.PERMISSION_GRANTED }
            .toSet()
    }

    companion object {
        /** Chromium's `URLBlocklist`, under the name it is read by for the pages an app shows. */
        const val BLOCKLIST = "com.android.browser:URLBlocklist"
    }
}
