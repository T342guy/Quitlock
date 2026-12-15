package org.quitlock

import android.app.ActivityManager
import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.os.UserManager
import android.provider.Settings
import dev.t342.tracemark.Level
import dev.t342.tracemark.attempt
import dev.t342.tracemark.logger
import org.quitlock.core.Browsers
import org.quitlock.core.Config
import org.quitlock.core.Json
import org.quitlock.core.Hostnames
import org.quitlock.core.Lifecycle

/** The developer log (docs/src/dev/debugging.md): steps, results and the reasons for failures. */
private val trace = logger("Enforcer")

/**
 * Applies, checks and removes device policy (docs/src/design/enforcement.md).
 *
 * These calls go to system services, write to disk and may wait on the
 * network for several seconds, so use a worker thread.
 *
 * [adbManaged]: whether adb is kept off while armed. Left null, that
 * follows the build: a release build, or a dev build in tester mode, keeps
 * it off; a dev build otherwise leaves it on (docs/src/dev/building.md,
 * "Dev and release builds"). Tests pass true to exercise the release
 * behaviour. [browsersSuspended] is the same for suspending browsers
 * QuitLock cannot configure ([AppGuard]).
 */
class Enforcer(context: Context, private val adbManaged: Boolean? = null, browsersSuspended: Boolean? = null) {
    private val appContext = context.applicationContext
    private val manageAdb: Boolean get() = adbManaged ?: TesterMode.releaseLike(appContext)
    private val dpm = appContext.getSystemService(DevicePolicyManager::class.java)
    private val admin = ComponentName(appContext, QuitLockAdminReceiver::class.java)
    val store = StateStore(appContext)
    private val log = Events.get(appContext)

    /** App rules (docs/src/design/enforcement.md, "App rules"), applied while armed. */
    val apps = AppGuard(appContext, browsersSuspended) { config }

    sealed interface Result {
        data object Ok : Result
        data class Failed(val reason: Reason, val detail: String? = null) : Result
    }

    enum class Reason {
        NOT_OWNER, ALREADY_ARMED, NOT_ENROLLED, NO_BROWSER,
        DNS_NOT_SERVING, DNS_SETTING_FAILED, DNS_INVALID_HOST, ARMED,

        /** Something threw; the detail says what. */
        UNEXPECTED,
    }

    val isDeviceOwner: Boolean
        get() = dpm.isDeviceOwnerApp(appContext.packageName)

    val lifecycle: Lifecycle
        get() = Lifecycle.resolve(isDeviceOwner, store.armed)

    /**
     * The config to enforce: the enrolled one, or the defaults in a dev build
     * armed without enrolment. Never show this as the phone's settings: use
     * [storedConfig], which is null until a config has been enrolled.
     */
    val config: Config
        get() = storedConfig ?: Config.DEFAULT

    /** The enrolled config, or null when none has arrived yet. */
    val storedConfig: Config?
        get() = store.load().config?.let(Config::parse)

    /**
     * What the last self-check found, without checking again (which repairs,
     * and can take seconds). Empty when not armed.
     */
    val lastProblems: List<String>
        get() = if (lifecycle != Lifecycle.ARMED) emptyList()
        else store.loggedProblems.split('\n').filter { it.isNotEmpty() }

    /** The browsers QuitLock configures in this build ([Browsers.managed]). */
    private val managedBrowsers: Set<String> = Browsers.managed(BuildConfig.TRUST_CANDIDATE_BROWSERS)

    /** Whether any browser QuitLock configures is installed. */
    val managedBrowserInstalled: Boolean
        get() = managedBrowsers.any { name ->
            try {
                appContext.packageManager.getPackageInfo(name, 0)
                true
            } catch (e: PackageManager.NameNotFoundException) {
                false
            }
        }

    /**
     * Whether the Arm button may be used. A release build needs an owner key
     * and a config first, since those are what later authorise changes. A dev
     * build may arm without them, unless it is in tester mode: it can always
     * be removed instantly.
     */
    val canArm: Boolean
        get() = lifecycle == Lifecycle.UNARMED && (store.load().complete || !TesterMode.releaseLike(appContext))

    /**
     * Every other browser is suspended, so a release build refuses to arm
     * without a managed one, which would leave no browser at all. Test images
     * have none; a dev build (outside tester mode) arms anyway and still
     * stores the browsers' configuration, ready for when one is installed.
     */
    private val browserRequired: Boolean get() = TesterMode.releaseLike(appContext)

    /** UNARMED to ARMED. Nothing is recorded as armed unless every policy was applied. */
    fun arm(): Result = synchronized(POLICY_LOCK) { armLocked() }

    private fun armLocked(): Result {
        val started = System.currentTimeMillis()
        trace.info(
            "arm requested", "lifecycle" to lifecycle, "enrolment_complete" to store.load().complete,
            "tester_or_release" to TesterMode.releaseLike(appContext), "manage_adb" to manageAdb,
            "browser_installed" to managedBrowserInstalled, "dns_host" to config.dnsHost, "tier" to config.delayTier.wire,
        )
        when (lifecycle) {
            Lifecycle.NOT_OWNER -> return armRefused(Result.Failed(Reason.NOT_OWNER))
            Lifecycle.ARMED -> return armRefused(Result.Failed(Reason.ALREADY_ARMED))
            Lifecycle.UNARMED -> Unit
        }
        if (!canArm) return armRefused(Result.Failed(Reason.NOT_ENROLLED))
        if (browserRequired && !managedBrowserInstalled) return armRefused(Result.Failed(Reason.NO_BROWSER))

        // DNS first: it is the one step that can fail for outside reasons
        // (no network, bad host), and at this point nothing else is applied.
        val dns = applyDns(uncheckedFallback = false)
        if (dns != Result.Ok) {
            releaseDns()
            return armRefused(dns)
        }
        try {
            applyRestrictions()
            applyBrowsers()
            // Everything installed now is accepted; only the blocklist applies to it.
            apps.takeBaseline()
            apps.enforce()
            if (manageAdb) lockAdb()
            UpkeepJob.schedule(appContext)
            store.armed = true
        } catch (e: Exception) {
            // All or nothing: never left with policy applied and the phone
            // shown as not armed, nor armed with half the policy.
            val undo = rollBackArm()
            val why = e.message ?: e.javaClass.simpleName
            trace.error("arm failed part-way and was rolled back", "not_undone" to undo, cause = e)
            return Result.Failed(Reason.UNEXPECTED, if (undo.isEmpty()) why else "$why; also could not undo: " + undo.joinToString())
        }
        // Arming again after a removal that did not finish: the owner chose to stay.
        store.removing = false
        log.record("arm", mapOf("dns_host" to Json.Str(config.dnsHost), "delay_tier" to Json.Str(config.delayTier.wire)))
        trace.info("armed", "took_ms" to System.currentTimeMillis() - started, "adb_locked" to manageAdb)
        return Result.Ok
    }

    private fun armRefused(result: Result): Result {
        val failed = result as? Result.Failed
        trace.warn("arm refused", "reason" to failed?.reason, "detail" to failed?.detail)
        return result
    }

    /**
     * Put a newly stored config into force: the DNS host, the browsers'
     * configuration and app rules. The DNS host only changes through a
     * delayed action; if the new host cannot be tested right now it is set
     * anyway, which fails closed. Returns false if something did not take.
     * An app the system refuses to suspend does not count: that is reported
     * by the self-check and shown on the phone.
     */
    fun applyConfigChange(): Boolean = synchronized(POLICY_LOCK) { applyConfigChangeLocked() }

    private fun applyConfigChangeLocked(): Boolean {
        if (lifecycle != Lifecycle.ARMED) {
            trace.debug("config change: not armed, nothing to enforce")
            return true // Nothing is enforced yet.
        }
        val dnsWasInPlace = dnsInPlace(config.dnsHost)
        val dns = dnsWasInPlace || applyDns(uncheckedFallback = true) == Result.Ok
        applyBrowsers()
        val appProblems = apps.enforce()
        val browsers = browsersInPlace()
        trace.info(
            "config change applied", "dns_host" to config.dnsHost, "dns_was_in_place" to dnsWasInPlace, "dns_ok" to dns,
            "browsers_ok" to browsers, "app_problems" to appProblems.size,
        )
        return dns && browsers
    }

    /**
     * The end of a delayed exit: disarm, then the ordinary teardown. This is
     * only ever reached after the delay has been waited out.
     */
    fun exitAfterDelay(): Result = synchronized(POLICY_LOCK) { exitAfterDelayLocked() }

    private fun exitAfterDelayLocked(): Result {
        // Before disarming: from here, upkeep finishes the removal if this one is interrupted.
        trace.info("exit came due: disarming, then teardown")
        store.removing = true
        store.armed = false
        log.record("disarm", mapOf("how" to Json.Str("exit")))
        return teardownLocked()
    }

    /**
     * An enrolment was accepted. A removal left unfinished (store.removing)
     * would otherwise be finished by the next upkeep, wiping the enrolment
     * that just arrived and giving up device owner.
     */
    fun enrolled() = synchronized(POLICY_LOCK) {
        if (store.removing && !store.armed) {
            trace.info("enrolment arrived during an unfinished removal: removal abandoned")
            store.removing = false
            log.record("removal_abandoned", mapOf("why" to Json.Str("enrolled")))
        }
    }

    /**
     * Finish a removal that was started and did not complete (a step failed,
     * or the process died part-way). Called by upkeep. Returns null when
     * there was none to finish.
     */
    fun finishRemoval(): Result? = synchronized(POLICY_LOCK) {
        if (!store.removing || store.armed) return@synchronized null
        trace.info("finishing a removal that did not complete earlier")
        teardownLocked()
    }

    /**
     * Verify every policy and re-apply any that drifted (docs/src/design/enforcement.md, "Self-check").
     * Returns a description of each problem found, empty if all was in
     * place. Does nothing unless armed.
     */
    fun selfCheck(): List<String> = synchronized(POLICY_LOCK) { selfCheckLocked() }

    private fun selfCheckLocked(): List<String> {
        if (lifecycle != Lifecycle.ARMED) return emptyList()
        val started = System.currentTimeMillis()
        val problems = mutableListOf<String>()
        fun repaired(what: String, ok: Boolean) {
            if (ok) trace.warn("self-check: drift found and re-applied", "what" to what)
            else trace.error("self-check: drift found and could not be re-applied", "what" to what)
            problems += if (ok) "$what (re-applied)" else "$what (could not re-apply)"
        }
        // Each check on its own: one that throws must not skip the rest,
        // above all turning adb off and rescheduling the periodic job.
        fun step(what: String, block: () -> Unit) = trace.attempt("self-check step", "step" to what, level = Level.Debug) { span ->
            try {
                block()
            } catch (e: RuntimeException) {
                span.recovered(e, "then" to "reported as a problem; the other checks still run")
                problems += "Could not check $what: " + (e.message ?: e.javaClass.simpleName)
            }
        }

        step("Private DNS") {
            val host = config.dnsHost
            val dnsSet = dnsInPlace(host)
            if (!dnsSet || !restricted(UserManager.DISALLOW_CONFIG_PRIVATE_DNS)) {
                val what = if (!dnsSet) "Private DNS was not set to $host" else "Private DNS settings were not locked"
                repaired(what, applyDns(uncheckedFallback = true) == Result.Ok)
            }
        }

        step("restrictions") {
            val missing = RESTRICTIONS.filterNot(::restricted)
            if (missing.isNotEmpty() || !dpm.isUninstallBlocked(admin, appContext.packageName) || !autoTimeOn()) {
                applyRestrictions()
                val what = when {
                    missing.isNotEmpty() -> "Restrictions were missing: " + missing.joinToString { it.removePrefix("no_") }
                    !autoTimeOn() -> "Automatic time was off"
                    else -> "QuitLock could be uninstalled"
                }
                repaired(what, RESTRICTIONS.all(::restricted) && dpm.isUninstallBlocked(admin, appContext.packageName) && autoTimeOn())
            }
        }

        step("browsers") {
            if (!browsersInPlace()) {
                applyBrowsers()
                repaired("A browser's configuration had changed", browsersInPlace())
            }
            if (browserRequired && !managedBrowserInstalled) problems += "No supported browser is installed"
        }

        // New apps are judged here too, so this covers installs the app was not running for.
        step("apps") { problems += apps.enforce() }

        step("the proxy") {
            // A global proxy would route browsing around the DNS filter.
            if (proxySet()) {
                dpm.setRecommendedGlobalProxy(admin, null)
                repaired("A global HTTP proxy was set", !proxySet())
            }
            // The older setting an adb shell can write. Android turns it back
            // into a global proxy at every boot, and a device owner cannot clear
            // it; the line above clears the proxy each time (platform facts, item 16).
            if (!Settings.Global.getString(appContext.contentResolver, LEGACY_PROXY).isNullOrEmpty()) {
                problems += "A proxy is stored in the old http_proxy setting and comes back at every restart " +
                    "(QuitLock clears it each time). To remove it, allow USB debugging on the phone and run: " +
                    "adb shell settings delete global http_proxy"
            }
        }

        // Covers the app having been killed while USB debugging was allowed.
        step("USB debugging") {
            if (manageAdb && !DebugWindow.isOpen && !adbLocked()) {
                val wireless = wirelessAdbOn()
                lockAdb()
                val what = if (wireless) "Wireless debugging" else "USB debugging"
                problems += if (adbLocked()) "$what was on without being allowed on the phone (turned off)"
                else "$what is on without being allowed on the phone and could not be turned off"
            }
        }

        // An adb shell can cancel the periodic job; without it nothing checks
        // while the app is closed.
        step("the periodic check") {
            if (!UpkeepJob.scheduled(appContext)) {
                UpkeepJob.schedule(appContext)
                repaired("QuitLock's periodic check had been cancelled", UpkeepJob.scheduled(appContext))
            }
        }
        step("background limits") {
            // Only an adb shell can set this for a device owner, and a device
            // owner cannot undo it (platform facts, item 16).
            if (backgroundRestricted()) {
                problems += "Android restricts QuitLock in the background, which can stop its periodic check. " +
                    "Settings cannot lift it; allow USB debugging on the phone and run: " +
                    "adb shell cmd appops set ${appContext.packageName} RUN_ANY_IN_BACKGROUND allow"
            }
            // The user agrees to this in a system dialog when arming; only an adb
            // shell can take it back. The status screen asks again on a tap.
            if (!Battery.exempt(appContext)) {
                problems += "Battery optimization applies to QuitLock, so Android can hold back its checks. " +
                    "Tap here to turn it off for QuitLock."
            }
        }
        logProblems(problems)
        if (problems.isEmpty()) trace.debug("self-check: all clear", "took_ms" to System.currentTimeMillis() - started)
        else trace.info("self-check done", "problems" to problems.size, "took_ms" to System.currentTimeMillis() - started, "list" to problems)
        return problems
    }

    /**
     * What has been changed against policy, without repairing anything. The
     * tamper watch asks this while USB debugging is allowed (docs/src/design/connecting.md). Each item is
     * a code for the event log.
     *
     * Only things QuitLock never does to itself are looked at, so its own
     * changes during a session (a config that came due, say) are never
     * mistaken for tampering. The Private DNS host is therefore not compared,
     * only its mode and lock; Chrome's configuration is left out because only
     * the device owner can change it.
     */
    fun drift(): List<String> = synchronized(POLICY_LOCK) { driftLocked() }

    private fun driftLocked(): List<String> {
        if (lifecycle != Lifecycle.ARMED) return emptyList()
        val found = mutableListOf<String>()
        if (proxySet()) found += "proxy"
        val resolver = appContext.contentResolver
        if (Settings.Global.getString(resolver, PRIVATE_DNS_MODE) != MODE_HOSTNAME ||
            !restricted(UserManager.DISALLOW_CONFIG_PRIVATE_DNS)
        ) {
            found += "private_dns"
        }
        if (!RESTRICTIONS.all(::restricted)) found += "restrictions"
        if (!autoTimeOn()) found += "auto_time"
        if (!dpm.isUninstallBlocked(admin, appContext.packageName)) found += "uninstall_block"
        if (wirelessAdbOn()) found += "wireless_debugging"
        if (backgroundRestricted()) found += "background_restricted"
        if (!Battery.exempt(appContext)) found += "battery_optimized"
        if (!UpkeepJob.scheduled(appContext)) found += "job_cancelled"
        if (apps.unsuspended().isNotEmpty()) found += "app_unsuspended"
        return found
    }

    private fun proxySet() = !Settings.Global.getString(appContext.contentResolver, GLOBAL_PROXY).isNullOrEmpty()

    private fun backgroundRestricted() =
        appContext.getSystemService(ActivityManager::class.java).isBackgroundRestricted

    /**
     * Write self-check problems to the event log when they differ from the
     * last ones written, and once when they clear, so a problem that is
     * found on every check does not fill the log.
     */
    private fun logProblems(problems: List<String>) {
        val key = problems.sorted().joinToString("\n")
        if (key == store.loggedProblems) return
        store.loggedProblems = key
        log.record("self_check", mapOf("problems" to Json.Arr(problems.map { Json.Str(it.take(300)) })))
    }

    /**
     * Undo everything in the order of docs/src/design/enforcement.md, "Teardown", then give up device
     * owner. Allowed only when UNARMED; the armed paths out (delayed exit,
     * dev removal) disarm first. Every step is safe to repeat, so an
     * interrupted teardown can simply be run again.
     */
    fun teardown(): Result = synchronized(POLICY_LOCK) { teardownLocked() }

    /** Run [block] holding the lock every policy change takes, so it cannot interleave with one. */
    internal fun <T> withPolicyLock(block: () -> T): T = synchronized(POLICY_LOCK, block)

    /** Undo a failed arm. Returns what could not be undone. */
    private fun rollBackArm(): List<String> {
        val failed = mutableListOf<String>()
        try {
            store.armed = false
        } catch (e: Exception) {
            failed += "armed flag: " + (e.message ?: e.javaClass.simpleName)
        }
        val (released, _) = releasePolicies()
        if (failed.isNotEmpty() || released.isNotEmpty()) trace.error("arm rollback left things in place", "failed" to failed + released)
        return failed + released
    }

    private fun teardownLocked(): Result {
        if (!isDeviceOwner) {
            trace.info("teardown: not device owner, nothing left to undo")
            store.removing = false
            return Result.Ok // Nothing left to undo.
        }
        if (store.armed) {
            trace.warn("teardown refused: still armed")
            return Result.Failed(Reason.ARMED)
        }
        trace.info("teardown started")
        // Until device owner is given up, upkeep retries this.
        store.removing = true

        val (failed, dnsLeft) = releasePolicies()

        if (failed.isNotEmpty()) {
            // Device owner is kept: what failed can only be undone by the
            // device owner, so giving it up now could leave it in place for
            // good. Upkeep tries again, and the screen says so.
            logTeardownFailure(failed)
            trace.error("teardown: steps failed, keeping device owner; upkeep will retry", "failed" to failed)
            return Result.Failed(Reason.UNEXPECTED, failed.joinToString("; "))
        }

        trace.info("teardown: policies released, clearing enrolment and device owner", "private_dns_left" to dnsLeft)
        store.clearEnrolment()
        // Deprecated since API 26 as "for testing", but it is the only way to
        // give up device owner without a factory reset. See docs/src/dev/platform-facts.md.
        try {
            @Suppress("DEPRECATION")
            dpm.clearDeviceOwnerApp(appContext.packageName)
        } catch (e: RuntimeException) {
            val why = "device_owner: " + (e.message ?: e.javaClass.simpleName)
            trace.error("teardown: could not give up device owner", cause = e)
            logTeardownFailure(listOf(why))
            return Result.Failed(Reason.UNEXPECTED, why)
        }
        store.loggedProblems = ""
        store.loggedTeardownFailure = ""
        store.removedDnsHost = dnsLeft
        store.removed = true
        store.removing = false
        log.record("teardown", dnsLeft?.let { mapOf("private_dns_left" to Json.Str(it)) } ?: emptyMap())
        trace.info("teardown complete: device owner given up")
        return Result.Ok
    }

    /**
     * Undo every policy on a phone that is no longer armed, and keep it set
     * up: device owner, keys and config stay, so it can be armed again. Only a
     * dev build's instant disarm (DevRemoval) reaches this with policy still
     * in place: in a release build the armed flag drops only on the way to
     * teardown.
     */
    fun releaseKeepingSetup(): Result = synchronized(POLICY_LOCK) {
        if (store.armed) return@synchronized Result.Failed(Reason.ARMED)
        val (failed, _) = releasePolicies()
        trace.info("released policies, keeping setup", "failed" to failed)
        if (failed.isEmpty()) {
            Result.Ok
        } else {
            logTeardownFailure(failed)
            Result.Failed(Reason.UNEXPECTED, failed.joinToString("; "))
        }
    }

    /**
     * Undo every policy, as teardown does, but keep device owner and the
     * enrolment. Each step is tried whatever happened to the ones before it,
     * so as much as possible is undone. Returns the steps that failed, and
     * the Private DNS host left in place if it could not be set back to
     * automatic (not a failure: once unlocked, the user can change it).
     */
    private fun releasePolicies(): Pair<List<String>, String?> {
        val failed = mutableListOf<String>()
        fun step(what: String, block: () -> Unit) = trace.attempt("release step", "step" to what, level = Level.Debug) { span ->
            try {
                block()
            } catch (e: RuntimeException) {
                span.recovered(e, "then" to "the other steps still run, so as much as possible is undone")
                failed += what + ": " + (e.message ?: e.javaClass.simpleName)
            }
        }
        step("apps") { apps.releaseAll() }
        for (name in Browsers.configured.sorted()) {
            step("browser $name") { dpm.setApplicationRestrictions(admin, name, Bundle.EMPTY) }
        }
        // Private DNS is the one step that may not take (unaffiliated users
        // block both ways of setting it). It must not hold the removal up:
        // once its lock below is cleared, the user can change it in Settings.
        var dnsLeft: String? = null
        step("dns_lock") { dpm.clearUserRestriction(admin, UserManager.DISALLOW_CONFIG_PRIVATE_DNS) }
        try {
            if (releaseDns() != Result.Ok) dnsLeft = currentDnsHost()
        } catch (e: RuntimeException) {
            trace.warn("releasing Private DNS threw", cause = e)
            dnsLeft = currentDnsHost()
        }
        for (restriction in RESTRICTIONS + UserManager.DISALLOW_DEBUGGING_FEATURES) {
            step(restriction) { dpm.clearUserRestriction(admin, restriction) }
        }
        // Automatic time and adb are left as they are; only the locks on them go.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) {
            @Suppress("DEPRECATION")
            step("auto_time") { dpm.setAutoTimeRequired(admin, false) }
        }
        step("uninstall_block") { dpm.setUninstallBlocked(admin, appContext.packageName, false) }

        return failed to dnsLeft
    }

    /** Log a failed teardown when it differs from the last, so a retry every 15 minutes does not fill the log. */
    private fun logTeardownFailure(failed: List<String>) {
        val key = failed.sorted().joinToString("\n")
        if (key == store.loggedTeardownFailure) return
        store.loggedTeardownFailure = key
        log.record("teardown_failed", mapOf("failed" to Json.Arr(failed.map { Json.Str(it.take(300)) })))
    }

    /** The Private DNS host now set, if the mode is a specific host. */
    private fun currentDnsHost(): String? {
        val resolver = appContext.contentResolver
        if (Settings.Global.getString(resolver, PRIVATE_DNS_MODE) != MODE_HOSTNAME) return null
        return Settings.Global.getString(resolver, PRIVATE_DNS_SPECIFIER) ?: ""
    }

    // --- Restrictions (docs/src/design/enforcement.md, "Restrictions applied at arm") ---

    private fun restricted(key: String) = dpm.getUserRestrictions(admin).getBoolean(key)

    private fun applyRestrictions() {
        for (restriction in RESTRICTIONS) dpm.addUserRestriction(admin, restriction)
        dpm.setUninstallBlocked(admin, appContext.packageName, true)
        // The countdown clock must not be adjustable.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            dpm.setAutoTimeEnabled(admin, true)
        } else {
            @Suppress("DEPRECATION")
            dpm.setAutoTimeRequired(admin, true)
        }
        trace.info(
            "restrictions applied",
            "set" to RESTRICTIONS.map { it.removePrefix("no_") },
            "uninstall_blocked" to dpm.isUninstallBlocked(admin, appContext.packageName),
            "auto_time" to autoTimeOn(),
        )
    }

    private fun autoTimeOn(): Boolean =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            dpm.getAutoTimeEnabled(admin)
        } else {
            @Suppress("DEPRECATION")
            dpm.autoTimeRequired
        }

    // --- Browsers (docs/src/design/enforcement.md, "Browsers") ---

    /**
     * The managed configuration every managed browser gets for the current
     * config. Keys are Chromium policy names, which Chrome and the other
     * Chromium-based browsers in [Browsers] read.
     */
    private fun browserPolicy(): Bundle {
        val config = config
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
            putStringArray("URLBlocklist", config.urlBlocklist.sorted().toTypedArray())
            putStringArray("URLAllowlist", config.urlAllowlist.sorted().toTypedArray())
        }
    }

    /**
     * Set for every browser in [Browsers.configured], installed or not: a
     * browser installed later then has its configuration before it first
     * opens (docs/src/dev/platform-facts.md, item 2).
     */
    private fun applyBrowsers() {
        val policy = browserPolicy()
        for (name in Browsers.configured.sorted()) dpm.setApplicationRestrictions(admin, name, policy)
    }

    private fun browsersInPlace(): Boolean {
        val want = browserPolicy()
        return Browsers.configured.all { name ->
            val have = dpm.getApplicationRestrictions(admin, name)
            have.keySet() == want.keySet() && want.keySet().all { key ->
                @Suppress("DEPRECATION") // Bundle.get: the values are plain types.
                val (a, b) = want.get(key) to have.get(key)
                if (a is Array<*> && b is Array<*>) a.contentEquals(b) else a == b
            }
        }
    }

    // --- adb (docs/src/design/connecting.md) ---

    /**
     * Tester mode was switched ([TesterMode]): bring adb, and the browsers
     * QuitLock cannot configure, in line with the rules that apply now. Only
     * an armed phone has anything to change.
     * Turning it off while a debugging window is open is the caller's to
     * handle: close the window first, while adb is still managed.
     */
    fun testerModeChanged() = synchronized(POLICY_LOCK) {
        if (lifecycle != Lifecycle.ARMED) return@synchronized
        trace.info("tester mode changed", "manage_adb" to manageAdb, "window_open" to DebugWindow.isOpen)
        if (manageAdb) {
            if (!DebugWindow.isOpen) lockAdb()
        } else {
            dpm.clearUserRestriction(admin, UserManager.DISALLOW_DEBUGGING_FEATURES)
        }
        // Browsers QuitLock cannot configure run in a dev build outside tester mode only.
        apps.enforce()
    }

    /** Whether adb is off outside a debugging window: armed, in a release build. Otherwise QuitLock leaves it alone. */
    val keepsAdbOff: Boolean get() = manageAdb && lifecycle == Lifecycle.ARMED

    /** A debugging window opened: let adb in. Only meaningful while armed in a build that manages adb. */
    fun openAdbForSession() {
        if (!manageAdb || lifecycle != Lifecycle.ARMED) {
            trace.debug("debugging window: adb not managed here, left alone", "manage_adb" to manageAdb, "lifecycle" to lifecycle)
            return
        }
        dpm.clearUserRestriction(admin, UserManager.DISALLOW_DEBUGGING_FEATURES)
        dpm.setGlobalSetting(admin, Settings.Global.ADB_ENABLED, "1")
        trace.info("adb turned on for a debugging window")
    }

    /** The debugging window closed: adb off again and the restriction back. */
    fun closeAdbAfterSession() {
        if (manageAdb && lifecycle == Lifecycle.ARMED) lockAdb()
    }

    private fun lockAdb() {
        trace.info("turning adb off and locking it", "wireless_was_on" to wirelessAdbOn())
        dpm.setGlobalSetting(admin, Settings.Global.ADB_ENABLED, "0")
        if (wirelessAdbOn()) {
            try {
                dpm.setGlobalSetting(admin, ADB_WIFI_ENABLED, "0")
            } catch (e: SecurityException) {
                trace.debug("cannot set adb_wifi_enabled on this version; the restriction covers it")
                // Not settable by a device owner on this version; the
                // restriction below turns it off as well.
            }
        }
        dpm.addUserRestriction(admin, UserManager.DISALLOW_DEBUGGING_FEATURES)
    }

    private fun adbLocked(): Boolean =
        Settings.Global.getInt(appContext.contentResolver, Settings.Global.ADB_ENABLED, 0) == 0 &&
            !wirelessAdbOn() &&
            restricted(UserManager.DISALLOW_DEBUGGING_FEATURES)

    /** Wireless debugging (API 30 and later). Never needed for a session, which uses the cable. */
    private fun wirelessAdbOn(): Boolean =
        Settings.Global.getInt(appContext.contentResolver, ADB_WIFI_ENABLED, 0) != 0

    // --- DNS (docs/src/design/enforcement.md, "DNS") ---

    /**
     * Point Private DNS at the filtering host and lock the setting.
     *
     * The documented call tests the resolver first, from inside this process.
     * That test is the only reason the app holds the INTERNET permission; no
     * other code here opens a network connection.
     *
     * [uncheckedFallback]: when restoring a setting that drifted, a failed
     * test (no network, DNS over TLS blocked) must not leave the phone
     * unfiltered. The settings are then written directly, without the test,
     * which fails closed. Arming never uses the fallback: it should refuse a
     * host that does not work.
     */
    private fun applyDns(uncheckedFallback: Boolean): Result {
        val host = config.dnsHost
        if (!Hostnames.isValid(host)) {
            trace.error("Private DNS host is not a valid hostname", "host" to host)
            return Result.Failed(Reason.DNS_INVALID_HOST, host)
        }
        trace.info("setting Private DNS", "host" to host, "unchecked_fallback" to uncheckedFallback)

        val checked: Result = try {
            when (val code = dpm.setGlobalPrivateDnsModeSpecifiedHost(admin, host)) {
                DevicePolicyManager.PRIVATE_DNS_SET_NO_ERROR -> Result.Ok
                DevicePolicyManager.PRIVATE_DNS_SET_ERROR_HOST_NOT_SERVING -> Result.Failed(Reason.DNS_NOT_SERVING)
                else -> Result.Failed(Reason.DNS_SETTING_FAILED, "code $code")
            }
        } catch (e: IllegalArgumentException) {
            trace.error("Private DNS: the platform rejected the host", "host" to host, cause = e)
            return Result.Failed(Reason.DNS_INVALID_HOST, e.message)
        } catch (e: SecurityException) {
            // Seen when unaffiliated users or profiles exist.
            trace.warn("Private DNS: documented call refused (other users or profiles?)", cause = e)
            Result.Failed(Reason.DNS_SETTING_FAILED, e.message)
        }

        if (checked != Result.Ok) {
            trace.warn("Private DNS: resolver test failed", "result" to checked, "will_write_directly" to uncheckedFallback)
            if (!uncheckedFallback) return checked
            if (!writeDnsSettings(MODE_HOSTNAME, host)) {
                trace.error("Private DNS: direct write refused too")
                return checked
            }
        }
        if (!dnsInPlace(host)) {
            trace.error("Private DNS: setting did not take effect", "mode" to Settings.Global.getString(appContext.contentResolver, PRIVATE_DNS_MODE))
            return Result.Failed(Reason.DNS_SETTING_FAILED, "setting did not take effect")
        }
        dpm.addUserRestriction(admin, UserManager.DISALLOW_CONFIG_PRIVATE_DNS)
        trace.info("Private DNS set and locked", "host" to host, "via_resolver_test" to (checked == Result.Ok))
        return Result.Ok
    }

    /**
     * Write the Private DNS settings directly. No resolver test, and not
     * blocked by extra users. Undocumented for these two settings, so it is
     * only ever a fallback; see docs/src/dev/platform-facts.md, item 12.
     */
    private fun writeDnsSettings(mode: String, host: String): Boolean = try {
        dpm.setGlobalSetting(admin, PRIVATE_DNS_SPECIFIER, host)
        dpm.setGlobalSetting(admin, PRIVATE_DNS_MODE, mode)
        true
    } catch (e: SecurityException) {
        trace.warn("Private DNS: writing the settings directly was refused", "mode" to mode, cause = e)
        false
    }

    private fun dnsInPlace(host: String): Boolean {
        val resolver = appContext.contentResolver
        return Settings.Global.getString(resolver, PRIVATE_DNS_MODE) == MODE_HOSTNAME &&
            Settings.Global.getString(resolver, PRIVATE_DNS_SPECIFIER) == host
    }

    private fun releaseDns(): Result {
        dpm.clearUserRestriction(admin, UserManager.DISALLOW_CONFIG_PRIVATE_DNS)
        val documented = try {
            dpm.setGlobalPrivateDnsModeOpportunistic(admin) == DevicePolicyManager.PRIVATE_DNS_SET_NO_ERROR
        } catch (e: SecurityException) {
            // Thrown when unaffiliated users exist. Teardown must not be blockable.
            false
        }
        if (!documented) writeDnsSettings(MODE_AUTOMATIC, "")
        val mode = Settings.Global.getString(appContext.contentResolver, PRIVATE_DNS_MODE)
        trace.info("Private DNS released", "documented_call_ok" to documented, "mode_now" to mode)
        return if (mode == MODE_AUTOMATIC) Result.Ok
        else Result.Failed(Reason.DNS_SETTING_FAILED, "setting did not take effect")
    }

    companion object {
        const val CHROME = Browsers.CHROME

        /**
         * User restrictions applied at arm, besides the Private DNS lock
         * (applied with the DNS setting) and the debugging lock (managed
         * around debugging windows).
         *
         * Deliberately absent: DISALLOW_INSTALL_UNKNOWN_SOURCES (it would
         * block F-Droid; app rules replace it), DISALLOW_USB_FILE_TRANSFER
         * (the file fallback needs it), and DISALLOW_SAFE_BOOT and
         * DISALLOW_FACTORY_RESET: QuitLock does not block safe mode or a
         * factory reset (owner decision, 2026-12-15, docs/src/dev/decisions.md).
         * DISALLOW_ADD_PRIVATE_PROFILE is
         * already in force on any device with a device owner and cannot be
         * changed by it (API 35 and later).
         */
        val RESTRICTIONS = listOf(
            UserManager.DISALLOW_CONFIG_VPN,
            UserManager.DISALLOW_NETWORK_RESET,
            UserManager.DISALLOW_ADD_USER,
            UserManager.DISALLOW_ADD_MANAGED_PROFILE,
            UserManager.DISALLOW_CONFIG_DATE_TIME,
        )

        // Settings.Global keys; the constants are hidden in the SDK.
        private const val PRIVATE_DNS_MODE = "private_dns_mode"
        private const val PRIVATE_DNS_SPECIFIER = "private_dns_specifier"
        private const val MODE_HOSTNAME = "hostname"
        private const val MODE_AUTOMATIC = "opportunistic"
        /**
         * Where the proxy actually in force is kept. A proxy set from an adb
         * shell (`settings put global http_proxy`) is copied here by the
         * system, and clearing the recommended global proxy empties it.
         */
        private const val GLOBAL_PROXY = "global_http_proxy_host"
        /** Settings.Global.HTTP_PROXY: written by `settings put global http_proxy`. */
        private const val LEGACY_PROXY = "http_proxy"
        /** Settings.Global.ADB_WIFI_ENABLED, hidden in the SDK. */
        private const val ADB_WIFI_ENABLED = "adb_wifi_enabled"

        /**
         * One lock for applying and checking policy in the whole process, so
         * the tamper watch never sees policy half-way through a change
         * QuitLock is making itself. Taken before [AppGuard]'s lock, never after.
         */
        private val POLICY_LOCK = Any()
    }
}
