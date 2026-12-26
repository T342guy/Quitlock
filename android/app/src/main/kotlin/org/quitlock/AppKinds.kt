package org.quitlock

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.content.pm.ResolveInfo
import android.net.Uri
import android.os.Build
import dev.t342.tracemark.Level
import dev.t342.tracemark.atMostEvery
import dev.t342.tracemark.logger
import org.quitlock.core.AppSigns
import org.quitlock.core.AppSigns.Contents
import java.io.File
import kotlin.time.Duration.Companion.minutes

/** The developer log (docs/src/dev/debugging.md): looking for browsers and apps with a VPN. Counts only, no names. */
private val trace = logger("AppGuard.Kinds")

/** What an app's files contained and whether it had a VPN, and when it had last been installed or updated then. */
private data class Seen(val updatedAtMs: Long, val contents: Contents, val vpn: Boolean)

/** Guards [seenSoFar] and its stored copy: more than one [AppGuard] can exist, and they share what was found. */
private val CONTENTS_LOCK = Any()

/** What was found in each app since the process started. */
private var seenSoFar: Map<String, Seen> = emptyMap()

/**
 * Finds the browsers and the apps with a VPN on the phone, for [AppGuard].
 * What counts as one is in [AppSigns]; this asks Android what the apps
 * declare, and looks up which libraries their files contain. An app is looked
 * into again only after it was updated, and nothing in its files but the names
 * is looked at. What was found is stored on an armed phone only, so that the
 * check every few minutes stays light, and [forget] clears it.
 */
internal class AppKinds(private val context: Context) {
    private val pm = context.packageManager
    private val prefs = context.createDeviceProtectedStorageContext()
        .getSharedPreferences("quitlock_app_contents", Context.MODE_PRIVATE)

    /** What [packages], every installed app, are now. [armed] allows storing it. [title] gives an app's own name for itself. */
    fun of(packages: Map<String, PackageInfo>, armed: Boolean, title: (ApplicationInfo) -> String?): AppSigns.Kinds {
        val preinstalled = packages.filterValues { (it.applicationInfo?.flags ?: 0) and ApplicationInfo.FLAG_SYSTEM != 0 }.keys
        val seen = lookedInto(packages - preinstalled, store = armed)
        val kinds = AppSigns.kinds(
            links = quietly("web links") { linkBrowsers() },
            customTabs = quietly("custom tabs") { offeringCustomTabs() },
            vpnServices = seen.filterValues { it.vpn }.keys,
            contents = seen.mapValues { it.value.contents },
            preinstalled = preinstalled,
            title = { packages[it]?.applicationInfo?.let(title) },
        )
        trace.debug(
            "looked for browsers and VPNs", "apps" to packages.size, "with_vpn" to kinds.withVpn.size,
            *kinds.browsers.values.groupingBy { it }.eachCount().map { (sign, count) -> "by_${sign.wire}" to count }.toTypedArray(),
        )
        return kinds
    }

    /** A query that fails must not stop the rules: it finds nothing this time, and what was found before is remembered. */
    private fun quietly(what: String, query: () -> Set<String>): Set<String> = try {
        query()
    } catch (e: RuntimeException) {
        trace.atMostEvery(1.minutes, "query $what")
            ?.warn("asking the system for apps failed", "what" to what, "then" to "none is found this time", cause = e)
        emptySet()
    }

    /**
     * The apps that open links to any web site. Apps that open links only for
     * their own sites do not match a made-up host. MATCH_ALL, because without
     * it the system answers only with the default browser.
     */
    private fun linkBrowsers(): Set<String> = listOf("http", "https").flatMap { scheme ->
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse("$scheme://$PROBE_HOST/"))
            .addCategory(Intent.CATEGORY_BROWSABLE)
        val matches = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.queryIntentActivities(intent, PackageManager.ResolveInfoFlags.of(PackageManager.MATCH_ALL.toLong()))
        } else {
            @Suppress("DEPRECATION")
            pm.queryIntentActivities(intent, PackageManager.MATCH_ALL)
        }
        matches.mapNotNull { it.activityInfo?.packageName }
    }.toSet()

    private fun offeringCustomTabs(): Set<String> {
        val found: List<ResolveInfo> = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.queryIntentServices(Intent(CUSTOM_TABS), PackageManager.ResolveInfoFlags.of(ANY_SERVICE.toLong()))
        } else {
            @Suppress("DEPRECATION")
            pm.queryIntentServices(Intent(CUSTOM_TABS), ANY_SERVICE)
        }
        return found.mapNotNull { it.serviceInfo?.packageName }.toSet()
    }

    /**
     * Whether an app can have a VPN: it declares a service that only the
     * system may bind to as one. Android starts no VPN without that. It does
     * not ask for the intent filter its documentation wants beside it, so an
     * app is not searched for by that (docs/src/dev/platform-facts.md, item 45).
     */
    private fun hasVpn(name: String): Boolean {
        val flags = PackageManager.GET_SERVICES or ANY_SERVICE
        val info = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.getPackageInfo(name, PackageManager.PackageInfoFlags.of(flags.toLong()))
        } else {
            @Suppress("DEPRECATION")
            pm.getPackageInfo(name, flags)
        }
        return info.services.orEmpty().any { it.permission == Manifest.permission.BIND_VPN_SERVICE }
    }

    /**
     * What is in each of [packages]. An app that cannot be looked into,
     * because it is being updated, say, is left out and tried again next time.
     */
    private fun lookedInto(packages: Map<String, PackageInfo>, store: Boolean): Map<String, Seen> = synchronized(CONTENTS_LOCK) {
        val stored = stored()
        val known = (stored + seenSoFar).filter { (name, seen) -> packages[name]?.lastUpdateTime == seen.updatedAtMs }
        val fresh = packages - known.keys
        val now = if (fresh.isEmpty()) known else known + trace.span("app files", level = Level.Debug) { lookInto(fresh) }
        seenSoFar = now
        if (store && now != stored) store(now)
        now
    }

    private fun lookInto(packages: Map<String, PackageInfo>): Map<String, Seen> {
        val found = packages.mapNotNull { (name, info) ->
            val app = info.applicationInfo ?: return@mapNotNull null
            val files = (listOf(app.sourceDir) + app.splitSourceDirs.orEmpty()).filterNotNull().map(::File)
            try {
                name to Seen(info.lastUpdateTime, contentsOf(files), hasVpn(name))
            } catch (e: RuntimeException) {
                unreadable(e, "the app is looked into again at the next check")
                null
            } catch (e: PackageManager.NameNotFoundException) {
                null // Uninstalled a moment ago.
            }
        }.toMap()
        trace.debug("apps looked into", "apps" to packages.size, "unreadable" to packages.size - found.size)
        return found
    }

    /**
     * What an app's [files] contain; nothing if they cannot be read. One odd
     * file must stop neither the rules for the other apps nor the check of the
     * same app for a VPN.
     */
    private fun contentsOf(files: List<File>): Contents = try {
        AppSigns.contentsOf(files)
    } catch (e: Exception) {
        unreadable(e, "it is judged without them until it is updated")
        Contents.NONE
    }

    /** Only the kind of error: its message can hold a file's path, and so the name of an app left alone. */
    private fun unreadable(e: Exception, then: String) {
        trace.atMostEvery(1.minutes, "unreadable")?.info("an app could not be read", "error" to e.javaClass.simpleName, "then" to then)
    }

    /** Forget what the apps contained, at teardown. */
    fun forget() = synchronized(CONTENTS_LOCK) {
        seenSoFar = emptyMap()
        prefs.edit().clear().apply()
    }

    /** Each app as "updated-at gecko tor vpn". Not waited for: if it is lost, the apps are only looked into once more. */
    private fun store(seen: Map<String, Seen>) {
        val edit = prefs.edit().clear().putString(LOOKED_FOR, AppSigns.looksFor)
        for ((name, app) in seen) edit.putString(name, "${app.updatedAtMs} ${app.contents.gecko} ${app.contents.tor} ${app.vpn}")
        edit.apply()
    }

    /** What [store] kept, unless this version looks for something else. */
    private fun stored(): Map<String, Seen> {
        if (prefs.getString(LOOKED_FOR, null) != AppSigns.looksFor) return emptyMap()
        return prefs.all.mapNotNull { (name, value) ->
            val parts = (value as? String)?.split(' ')?.takeIf { name != LOOKED_FOR && it.size == 4 } ?: return@mapNotNull null
            name to Seen(parts[0].toLongOrNull() ?: return@mapNotNull null, Contents(parts[1].toBoolean(), parts[2].toBoolean()), parts[3].toBoolean())
        }.toMap()
    }

    private companion object {
        /** Never resolves: `.invalid` is reserved (RFC 2606). */
        const val PROBE_HOST = "quitlock-browser-check.invalid"

        /**
         * For services in any state. One that is switched off counts, since
         * the app can switch it on itself, and so does one that cannot run
         * before the phone is first unlocked: QuitLock checks then too.
         */
        const val ANY_SERVICE = PackageManager.MATCH_DISABLED_COMPONENTS or
            PackageManager.MATCH_DIRECT_BOOT_AWARE or PackageManager.MATCH_DIRECT_BOOT_UNAWARE

        /** What a browser's service for Custom Tabs answers to (androidx.browser, `CustomTabsService`). */
        const val CUSTOM_TABS = "android.support.customtabs.action.CustomTabsService"

        /** Not a package name, so it cannot be taken for one. */
        const val LOOKED_FOR = "looked for"
    }
}
