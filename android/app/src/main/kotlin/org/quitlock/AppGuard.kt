package org.quitlock

import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.provider.Telephony
import android.telecom.TelecomManager
import android.view.inputmethod.InputMethodManager
import dev.t342.tracemark.atMostEvery
import dev.t342.tracemark.logger
import org.quitlock.core.AppChoices
import org.quitlock.core.AppRules
import org.quitlock.core.AppRules.PackageFacts
import org.quitlock.core.Browsers
import org.quitlock.core.Config
import org.quitlock.core.Essentials
import org.quitlock.core.InstalledApp
import org.quitlock.core.Json
import org.quitlock.core.Meters
import org.quitlock.core.Stores
import kotlin.time.Duration.Companion.minutes

/** The developer log (docs/src/dev/debugging.md): what the app rules did to which app, and why. */
private val trace = logger("AppGuard")

/**
 * App rules on the device (docs/src/design/enforcement.md, "App rules"): records what each newly
 * installed app is, suspends what the rules say, and undoes all of it at
 * teardown. The decisions themselves are in [AppRules].
 *
 * Only package names, their installer and whether they are browsers are
 * stored; nothing about when or how apps are used
 * (docs/src/design/invariants.md, "No monitoring").
 */
/**
 * One lock for app rules in the whole process. Each [AppGuard] reads and
 * writes the same stored state, and more than one can exist (the long-lived
 * one in [Core], and any made for a single job), so locking each instance on
 * its own would let two of them interleave a read and a write.
 */
private val APP_RULES_LOCK = Any()

class AppGuard(context: Context, private val browsersSuspended: Boolean? = null, private val config: () -> Config) {
    /** The browsers QuitLock configures in this build ([Browsers.managed]). */
    private val managed = Browsers.managed(BuildConfig.TRUST_CANDIDATE_BROWSERS)

    private val appContext = context.applicationContext

    /**
     * Whether browsers QuitLock cannot configure are suspended: in a release
     * build and in tester mode, not in a plain dev build. Read each time,
     * since tester mode can be switched while armed. Tests set
     * [browsersSuspended] to fix it either way.
     */
    private val suspendBrowsers: Boolean get() = browsersSuspended ?: TesterMode.releaseLike(appContext)
    private val dpm = appContext.getSystemService(DevicePolicyManager::class.java)
    private val admin = ComponentName(appContext, QuitLockAdminReceiver::class.java)
    private val pm = appContext.packageManager
    private val store = AppStateStore(appContext)
    private val log = Events.get(appContext)

    /**
     * At arm: every app installed now is accepted as it is. Apps that are
     * disabled now are noted as dormant: if one is enabled later it is judged
     * as a new install, so a disabled browser cannot be switched back on.
     */
    fun takeBaseline() = synchronized(APP_RULES_LOCK) {
        val all = installed()
        trace.info("app baseline taken", "apps" to all.size, "disabled" to all.count { it.applicationInfo?.enabled != true })
        store.save(
            store.load().copy(
                ready = true,
                baseline = all.map { it.packageName }.toSet(),
                dormant = all.filter { it.applicationInfo?.enabled != true }.map { it.packageName }.toSet(),
                facts = emptyMap(),
                baselineBrowsers = emptySet(),
            )
        )
    }

    /**
     * Look at new apps, then make the set of suspended apps match the rules,
     * including re-suspending any that was unsuspended behind QuitLock's back.
     * Returns a description of each problem, empty if none.
     */
    fun enforce(): List<String> = synchronized(APP_RULES_LOCK) {
        // Armed without a baseline: armed by a version without app rules.
        // Everything installed now is the baseline, as if just armed.
        if (!store.load().ready) takeBaseline()
        val state = store.load()
        val now = System.currentTimeMillis()
        val packages = installed().associateBy { it.packageName }
        val present = packages.keys

        // A dormant app that has been enabled leaves the baseline and is judged as new.
        val woken = state.dormant.filter { packages[it]?.applicationInfo?.enabled == true }.toSet()
        // Forget what is gone; a reinstall is a new install.
        val baseline = (state.baseline - woken) intersect present
        val dormant = (state.dormant - woken) intersect present
        val facts = state.facts.filterKeys { it in present }.toMutableMap()
        if (woken.isNotEmpty()) trace.info("disabled apps enabled again: judged as new", "packages" to woken)
        for ((name, info) in packages) {
            if (name in baseline || name in facts) continue
            facts[name] = factsOf(name, info, state.sessions, now)
            Meters.appsJudged.inc()
            trace.info("new app judged", "package" to name, "facts" to facts[name])
        }
        // Browsers in the baseline are remembered once found: a suspended app
        // may not answer the browser query, and must not be released for it.
        val baselineBrowsers = (state.baselineBrowsers + (browsers() intersect baseline)) intersect baseline

        val config = config()
        val stores = verifiedStores()
        val essentials = essentials(facts)
        fun reasonFor(name: String) = AppRules.reason(
            name, facts[name], config, appContext.packageName, managed, name in baselineBrowsers, stores, suspendBrowsers, essentials,
        )
        val ruled = present.filter { reasonFor(it) != null }.toSet()
        // Never what the phone needs to be unlocked and used (AppRules.kept).
        val kept = AppRules.kept(ruled, needs(packages, baseline))
        val wanted = ruled - kept.keys

        val toSuspend = wanted.filter { it !in state.suspended || !isSuspended(it) }
        val toRelease = AppRules.toRelease(state.suspended, state.releasing, wanted, present)
        val refused = suspend(toSuspend, true)
        val stuck = suspend(toRelease, false).toSet()
        trace.debug(
            "app rules applied", "installed" to present.size, "baseline" to baseline.size, "ruled" to ruled.size,
            "suspending" to toSuspend.size, "releasing" to toRelease.size, "refused" to refused.size, "kept" to kept.size,
        )
        if (refused.isNotEmpty()) trace.warn("the system refused to suspend apps", "packages" to refused)
        if (stuck.isNotEmpty()) trace.warn("the system refused to release apps; tried again at the next check", "packages" to stuck)
        if (kept.isNotEmpty()) trace.info("apps the rules matched but the phone needs, left running", "kept" to kept)

        val suspended = (wanted - refused.toSet())
        store.save(
            state.copy(
                baseline = baseline, dormant = dormant, facts = facts, baselineBrowsers = baselineBrowsers,
                suspended = suspended, failed = refused.toSet(), releasing = stuck,
            )
        )

        // The event log gets what QuitLock did to which app and why; nothing about use.
        for (name in toSuspend.filter { it !in refused }.sorted()) {
            val why = reasonFor(name) ?: continue
            val step = if (name in state.suspended) "resuspended" else "suspended"
            Meters.appsSuspended.inc()
            trace.info("app $step", "package" to name, "reason" to why.wire, "facts" to facts[name])
            log.record("app", mapOf("package" to Json.Str(name), "step" to Json.Str(step), "reason" to Json.Str(why.wire)))
        }
        for (name in (toRelease - stuck).sorted()) {
            trace.info("app released", "package" to name)
            log.record("app", mapOf("package" to Json.Str(name), "step" to Json.Str("released")))
        }

        val problems = mutableListOf<String>()
        val drifted = toSuspend.filter { it in state.suspended && it !in refused }
        if (drifted.isNotEmpty()) problems += "Suspended apps had been unsuspended (re-applied): " + drifted.sorted().joinToString()
        if (refused.isNotEmpty()) problems += "Could not suspend: " + refused.sorted().joinToString()
        if (stuck.isNotEmpty()) problems += "Could not release: " + stuck.sorted().joinToString()
        if (kept.isNotEmpty()) {
            problems += "Not suspended, because the phone needs them to be usable: " + kept.keys.sorted().joinToString()
        }
        return problems
    }

    /** Teardown, first step: unsuspend everything QuitLock suspended, then forget it all. */
    fun releaseAll() = synchronized(APP_RULES_LOCK) {
        val state = store.load()
        val present = installed().map { it.packageName }.toSet()
        val refused = suspend(AppRules.toRelease(state.suspended, state.releasing, emptySet(), present), false)
        trace.info("released every app QuitLock suspended", "count" to state.suspended.size, "refused" to refused)
        store.save(AppState.EMPTY)
    }

    /** Known app stores installed and signed with their real certificate ([Stores]). */
    private fun verifiedStores(): Set<String> = Stores.KNOWN.filter { (name, cert) -> signedWith(name, cert) }.keys

    /** The apps installed after arming that [Essentials] vouches for. */
    private fun essentials(facts: Map<String, PackageFacts>): Set<String> =
        facts.filter { (name, found) -> Essentials.vouched(name, found, ::signedWith) }.keys

    /**
     * Whether [name] is installed and signed with the certificate whose
     * SHA-256 is [cert] (hex). A failed check counts as a no: the app gets
     * no exemption.
     */
    private fun signedWith(name: String, cert: String): Boolean = try {
        val sha256 = cert.chunked(2).map { it.toInt(16).toByte() }.toByteArray()
        pm.hasSigningCertificate(name, sha256, PackageManager.CERT_INPUT_SHA256)
    } catch (e: RuntimeException) {
        trace.atMostEvery(1.minutes, "signing-cert")
            ?.warn("checking an app's signing certificate failed", "package" to name, "then" to "it gets no exemption", cause = e)
        false
    }

    /** Apps QuitLock has suspended, with the reason, for the status screen. */
    fun suspendedApps(): Map<String, AppRules.Reason> {
        val state = store.load()
        val config = config()
        val stores = verifiedStores()
        val essentials = essentials(state.facts)
        return state.suspended.associateWith { name ->
            AppRules.reason(
                name, state.facts[name], config, appContext.packageName, managed, name in state.baselineBrowsers, stores, suspendBrowsers, essentials,
            ) ?: AppRules.Reason.BLOCKLIST
        }
    }

    /**
     * The apps to choose from under [config], for "Choose apps"
     * (docs/src/guide/phone-app.md): those that can be opened, and those the
     * config names or QuitLock has suspended. Looked up when someone asks
     * and kept nowhere; the log gets only how many.
     */
    fun choosable(config: Config): List<InstalledApp> {
        val names = launchable() + config.appBlocklist + config.appAllowlist + config.browserAllowlist + store.load().suspended
        return describe(names, config).also { trace.debug("apps to choose from looked up", "apps" to it.size) }
    }

    /** Those of [names] that are installed, without QuitLock itself, as they stand under [config]. */
    fun describe(names: Set<String>, config: Config): List<InstalledApp> {
        val state = store.load()
        val packages = installed().associateBy { it.packageName }
        val wanted = (names intersect packages.keys) - appContext.packageName
        val stores = verifiedStores()
        val essentials = essentials(state.facts)
        val browsers = state.baselineBrowsers + browsers()
        // Before arming nothing is judged yet: every app there will be in the baseline.
        val baseline = if (state.ready) state.baseline else packages.keys
        val needed = AppRules.kept(wanted, needs(packages, baseline)).keys
        return wanted.map { name ->
            val facts = state.facts[name]
            fun reason(under: Config) = AppRules.reason(
                name, facts, under, appContext.packageName, managed, name in browsers, stores, suspendBrowsers, essentials,
            )
            InstalledApp(
                packageName = name,
                title = packages.getValue(name).applicationInfo?.let(::titleOf),
                source = sourceOf(name, packages.getValue(name)),
                browser = facts?.browser ?: (name in browsers || Browsers.isKnown(name)),
                why = reason(config),
                needs = AppChoices.needs(name, config, ::reason),
                blockable = name !in needed,
            )
        }
    }

    /** The names of those of [names] that are installed and have one. */
    fun titles(names: Set<String>): Map<String, String> =
        names.mapNotNull { name -> packageInfo(name)?.applicationInfo?.let(::titleOf)?.let { name to it } }.toMap()

    /** The app's name for itself; null if it has none, which Android answers with the package's. */
    private fun titleOf(app: ApplicationInfo): String? =
        app.loadLabel(pm).toString().takeIf { it != app.packageName }?.let(AppChoices::cleanTitle)

    /** Where an app came from, in words: the store's own name, if a store installed it. */
    private fun sourceOf(name: String, info: PackageInfo): String {
        val app = info.applicationInfo
        if (app != null && app.flags and ApplicationInfo.FLAG_SYSTEM != 0) return appContext.getString(R.string.source_phone)
        return when (val installer = installerOf(name)) {
            null -> appContext.getString(R.string.source_unknown)
            PLAY_STORE -> appContext.getString(R.string.source_play)
            AppRules.SHELL -> appContext.getString(R.string.source_computer)
            else -> if (installer in FILE_INSTALLERS) appContext.getString(R.string.source_file)
            else packageInfo(installer)?.applicationInfo?.let(::titleOf) ?: installer
        }
    }

    /** Every app with an icon to open it by. */
    private fun launchable(): Set<String> {
        val intent = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
        val found = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.queryIntentActivities(intent, PackageManager.ResolveInfoFlags.of(0))
        } else {
            @Suppress("DEPRECATION")
            pm.queryIntentActivities(intent, 0)
        }
        return found.mapNotNull { it.activityInfo?.packageName }.toSet()
    }

    /** How many apps QuitLock has suspended, for the log dump: only read, none looked up again. */
    val suspendedCount: Int get() = store.load().suspended.size

    /** Apps QuitLock suspended that are no longer suspended: released behind its back. */
    fun unsuspended(): List<String> = synchronized(APP_RULES_LOCK) {
        val state = store.load()
        state.suspended.filter { name -> installedNow(name) && !isSuspended(name) }
    }

    /**
     * Whether [name], just installed, may have come through adb, by the same
     * rule the app rules use. For the tamper watch during a session.
     */
    fun cameThroughAdb(name: String): Boolean = synchronized(APP_RULES_LOCK) {
        val info = packageInfo(name) ?: return false
        AppRules.viaAdb(
            installerOf(name),
            installerSpoofable = Build.VERSION.SDK_INT < Build.VERSION_CODES.R,
            installedAtMs = info.lastUpdateTime,
            sessions = store.load().sessions,
            nowMs = System.currentTimeMillis(),
        )
    }

    private fun packageInfo(name: String): PackageInfo? = try {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.getPackageInfo(name, PackageManager.PackageInfoFlags.of(0))
        } else {
            @Suppress("DEPRECATION")
            pm.getPackageInfo(name, 0)
        }
    } catch (e: PackageManager.NameNotFoundException) {
        null
    }

    private fun installedNow(name: String) = packageInfo(name) != null

    /** Apps the rules want suspended that the system refused (some system apps). */
    fun failedApps(): Set<String> = store.load().failed

    /** USB debugging was allowed ([DebugWindow]): installs from now on may come through adb. */
    fun sessionOpened(nowMs: Long) = store.updateSessions { it + (nowMs to null) }

    /** Close every open adb window. Also run at startup, for a window the process did not live to close. */
    fun sessionsClosed(nowMs: Long) = store.updateSessions { sessions ->
        sessions.map { (start, end) -> start to (end ?: nowMs) }.filter { (_, end) -> end > nowMs - KEEP_SESSIONS_MS }
    }

    // --- The device -----------------------------------------------------

    private fun installed(): List<PackageInfo> = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        pm.getInstalledPackages(PackageManager.PackageInfoFlags.of(0))
    } else {
        @Suppress("DEPRECATION")
        pm.getInstalledPackages(0)
    }

    /** What the phone needs apps for right now ([AppRules.Needs]). */
    private fun needs(packages: Map<String, PackageInfo>, baseline: Set<String>): AppRules.Needs {
        val system = packages.filterValues { info ->
            (info.applicationInfo?.flags ?: 0) and ApplicationInfo.FLAG_SYSTEM != 0
        }.keys
        val roles = listOf(keyboards(), homeScreens(), dialers(), smsApps())
            .map { role -> role.filter { it in packages }.distinct() }
        return AppRules.Needs(system, baseline, roles)
    }

    /** Each of these asks a system service; any of them failing must not stop the rules, so each answers empty instead. */
    private fun quietly(block: () -> List<String?>): List<String> = try {
        block().filterNotNull()
    } catch (e: RuntimeException) {
        trace.atMostEvery(1.minutes, "role-query")
            ?.warn("asking the system for the apps in a role failed", "then" to "that role counts as empty this time", cause = e)
        emptyList()
    }

    /** The keyboard in use, then every enabled one. */
    private fun keyboards(): List<String> = quietly {
        val current = Settings.Secure.getString(appContext.contentResolver, Settings.Secure.DEFAULT_INPUT_METHOD)
            ?.let(ComponentName::unflattenFromString)?.packageName
        val enabled = appContext.getSystemService(InputMethodManager::class.java)
            ?.enabledInputMethodList.orEmpty().map { it.packageName }
        listOf(current) + enabled
    }

    /** The home screen in use (if one is chosen), then every app that can be one. */
    private fun homeScreens(): List<String> = quietly {
        val intent = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME)
        val (current, all) = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.resolveActivity(intent, PackageManager.ResolveInfoFlags.of(PackageManager.MATCH_DEFAULT_ONLY.toLong())) to
                pm.queryIntentActivities(intent, PackageManager.ResolveInfoFlags.of(0))
        } else {
            @Suppress("DEPRECATION")
            pm.resolveActivity(intent, PackageManager.MATCH_DEFAULT_ONLY) to pm.queryIntentActivities(intent, 0)
        }
        // With no home screen chosen, the system's chooser answers; that is not one.
        listOf(current?.activityInfo?.packageName?.takeIf { it != "android" }) + all.map { it.activityInfo?.packageName }
    }

    private fun dialers(): List<String> = quietly {
        val telecom = appContext.getSystemService(TelecomManager::class.java)
        listOf(telecom?.defaultDialerPackage, telecom?.systemDialerPackage)
    }

    private fun smsApps(): List<String> = quietly { listOf(Telephony.Sms.getDefaultSmsPackage(appContext)) }

    private fun factsOf(name: String, info: PackageInfo, sessions: List<Pair<Long, Long?>>, now: Long): PackageFacts {
        val installer = installerOf(name)
        return PackageFacts(
            installer = installer,
            duringSession = AppRules.viaAdb(
                installer,
                installerSpoofable = Build.VERSION.SDK_INT < Build.VERSION_CODES.R,
                installedAtMs = info.firstInstallTime,
                sessions = sessions,
                nowMs = now,
            ),
            browser = isBrowser(name),
        )
    }

    /**
     * The package that asked for the install. From API 30 the system records
     * the initiating package, which the installer cannot claim to be someone
     * else; API 29 only has the installer name, which `adb install -i` can set.
     */
    private fun installerOf(name: String): String? = try {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val source = pm.getInstallSourceInfo(name)
            source.initiatingPackageName ?: source.installingPackageName
        } else {
            @Suppress("DEPRECATION")
            pm.getInstallerPackageName(name)
        }
    } catch (e: PackageManager.NameNotFoundException) {
        null
    } catch (e: IllegalArgumentException) {
        null
    }

    /**
     * A browser is an app that opens links to any web site. Apps that open
     * links only for their own sites do not match a made-up host. MATCH_ALL,
     * because without it the system answers only with the default browser.
     */
    private fun isBrowser(name: String): Boolean = browserQuery(name).isNotEmpty()

    /** Every app that is a browser now, in one query per scheme. A failing query answers empty. */
    private fun browsers(): Set<String> = try {
        browserQuery(null)
    } catch (e: RuntimeException) {
        trace.atMostEvery(1.minutes, "browser-query")
            ?.warn("asking the system for browsers failed", "then" to "no browser is found this time", cause = e)
        emptySet()
    }

    private fun browserQuery(onlyPackage: String?): Set<String> = listOf("http", "https").flatMap { scheme ->
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse("$scheme://$PROBE_HOST/"))
            .addCategory(Intent.CATEGORY_BROWSABLE)
        if (onlyPackage != null) intent.setPackage(onlyPackage)
        val matches = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.queryIntentActivities(intent, PackageManager.ResolveInfoFlags.of(PackageManager.MATCH_ALL.toLong()))
        } else {
            @Suppress("DEPRECATION")
            pm.queryIntentActivities(intent, PackageManager.MATCH_ALL)
        }
        matches.mapNotNull { it.activityInfo?.packageName }
    }.toSet()

    private fun isSuspended(name: String): Boolean = try {
        dpm.isPackageSuspended(admin, name)
    } catch (e: PackageManager.NameNotFoundException) {
        false
    }

    /** Returns the packages the system refused. */
    private fun suspend(names: Collection<String>, suspended: Boolean): List<String> {
        if (names.isEmpty()) return emptyList()
        return dpm.setPackagesSuspended(admin, names.toTypedArray(), suspended).toList()
    }

    private companion object {
        /** Never resolves: `.invalid` is reserved (RFC 2606). */
        const val PROBE_HOST = "quitlock-browser-check.invalid"
        const val PLAY_STORE = "com.android.vending"

        /** Android's own installer, which asks before installing a file. */
        val FILE_INSTALLERS = setOf("com.android.packageinstaller", "com.google.android.packageinstaller")
        const val KEEP_SESSIONS_MS = 30L * 24 * 60 * 60 * 1000
    }
}

/**
 * What [AppGuard] keeps. [ready] is true once a baseline has been taken.
 * [sessions] are (start, end) wall-clock times; an end of null means open.
 * [releasing] are apps the rules allow again that the system refused to
 * unsuspend. They are apart from [suspended], so that one coming loose later
 * is not taken for tampering ([AppGuard.unsuspended]).
 */
data class AppState(
    val ready: Boolean,
    val baseline: Set<String>,
    val dormant: Set<String>,
    val facts: Map<String, PackageFacts>,
    val baselineBrowsers: Set<String>,
    val suspended: Set<String>,
    val failed: Set<String>,
    val sessions: List<Pair<Long, Long?>>,
    val releasing: Set<String> = emptySet(),
) {
    companion object {
        val EMPTY = AppState(false, emptySet(), emptySet(), emptyMap(), emptySet(), emptySet(), emptySet(), emptyList())
    }
}

/** Device-protected storage, like [StateStore], so boot-time checks can read it. */
private class AppStateStore(context: Context) {
    private val prefs = context.createDeviceProtectedStorageContext()
        .getSharedPreferences("quitlock_apps", Context.MODE_PRIVATE)

    fun load() = synchronized(APP_RULES_LOCK) {
        AppState(
            ready = prefs.getBoolean(READY, false),
            baseline = prefs.getStringSet(BASELINE, null).orEmpty().toSet(),
            dormant = prefs.getStringSet(DORMANT, null).orEmpty().toSet(),
            facts = prefs.getString(FACTS, null).orEmpty().lineSequence().filter { it.isNotEmpty() }.mapNotNull { line ->
                // name, installer (may be empty), duringSession, browser
                val parts = line.split('\t')
                if (parts.size != 4) return@mapNotNull null
                parts[0] to PackageFacts(parts[1].ifEmpty { null }, parts[2] == "1", parts[3] == "1")
            }.toMap(),
            baselineBrowsers = prefs.getStringSet(BASELINE_BROWSERS, null).orEmpty().toSet(),
            suspended = prefs.getStringSet(SUSPENDED, null).orEmpty().toSet(),
            failed = prefs.getStringSet(FAILED, null).orEmpty().toSet(),
            sessions = prefs.getString(SESSIONS, null).orEmpty().split(';').filter { it.isNotEmpty() }.mapNotNull { pair ->
                val (start, end) = pair.split('-', limit = 2).takeIf { it.size == 2 } ?: return@mapNotNull null
                (start.toLongOrNull() ?: return@mapNotNull null) to end.toLongOrNull()
            },
            releasing = prefs.getStringSet(RELEASING, null).orEmpty().toSet(),
        )
    }

    /** One commit for everything. */
    fun save(state: AppState) = synchronized(APP_RULES_LOCK) {
        val facts = state.facts.entries.sortedBy { it.key }.joinToString("\n") { (name, f) ->
            listOf(name, f.installer.orEmpty(), if (f.duringSession) "1" else "0", if (f.browser) "1" else "0").joinToString("\t")
        }
        val ok = prefs.edit()
            .putBoolean(READY, state.ready)
            .putStringSet(BASELINE, state.baseline)
            .putStringSet(DORMANT, state.dormant)
            .putString(FACTS, facts)
            .putStringSet(BASELINE_BROWSERS, state.baselineBrowsers)
            .putStringSet(SUSPENDED, state.suspended)
            .putStringSet(FAILED, state.failed)
            .putStringSet(RELEASING, state.releasing)
            .putString(SESSIONS, state.sessions.joinToString(";") { (start, end) -> "$start-${end ?: ""}" })
            .commit()
        check(ok) { "could not save app rules state" }
    }

    fun updateSessions(change: (List<Pair<Long, Long?>>) -> List<Pair<Long, Long?>>) = synchronized(APP_RULES_LOCK) {
        val state = load()
        save(state.copy(sessions = change(state.sessions)))
    }

    private companion object {
        const val READY = "ready"
        const val BASELINE = "baseline"
        const val DORMANT = "dormant"
        const val FACTS = "facts"
        const val BASELINE_BROWSERS = "baseline_browsers"
        const val SUSPENDED = "suspended"
        const val FAILED = "failed"
        const val RELEASING = "releasing"
        const val SESSIONS = "sessions"
    }
}
