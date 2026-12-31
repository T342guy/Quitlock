package org.quitlock

import android.app.ActivityManager
import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.UserManager
import android.provider.Settings
import dev.t342.tracemark.Level
import dev.t342.tracemark.attempt
import dev.t342.tracemark.logger
import dev.t342.tracemark.problem
import org.quitlock.core.Browsers
import org.quitlock.core.Config
import org.quitlock.core.DnsFailover
import org.quitlock.core.Json
import org.quitlock.core.Lifecycle
import org.quitlock.core.Meters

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

    /** The filter itself, the browsers' managed configuration, and the sites blocked in pages other apps show. */
    private val privateDns = PrivateDns(appContext, dpm, admin)
    private val browserPolicy = BrowserPolicy(dpm, admin, store) { config }
    private val appPages = AppPagePolicy(appContext, dpm, admin, store) { config }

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
    fun arm(): Result = synchronized(POLICY_LOCK) { trace.span("arm") { armLocked() } }

    private fun armLocked(): Result {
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
        val dns = privateDns.apply(config.dnsHost, uncheckedFallback = false)
        if (dns != Result.Ok) {
            privateDns.release()
            return armRefused(dns)
        }
        try {
            applyRestrictions()
            browserPolicy.apply()
            appPages.apply()
            // Everything installed now is accepted; only the blocklist applies to it.
            apps.takeBaseline()
            apps.enforce()
            if (manageAdb) lockAdb()
            UpkeepJob.schedule(appContext)
            store.armed = true
        } catch (e: Exception) {
            // All or nothing: never left with policy applied and the phone
            // shown as not armed, nor armed with half the policy.
            val undo = trace.problem("arm failed part-way") {
                trace.error("a step threw", "then" to "everything applied so far is undone", cause = e)
                rollBackArm()
            }
            val why = e.message ?: e.javaClass.simpleName
            return Result.Failed(Reason.UNEXPECTED, if (undo.isEmpty()) why else "$why; also could not undo: " + undo.joinToString())
        }
        // Arming again after a removal that did not finish: the owner chose to stay.
        store.removing = false
        log.record("arm", mapOf("dns_host" to Json.Str(config.dnsHost), "delay_tier" to Json.Str(config.delayTier.wire)))
        trace.info("armed", "adb_locked" to manageAdb)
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
        // On the fallback, it stays until the next upkeep finds the primary answering.
        val dnsWasInPlace = dnsInPlace()
        val dns = dnsWasInPlace || privateDns.apply(config.dnsHost, uncheckedFallback = true) == Result.Ok
        browserPolicy.apply()
        val appProblems = appPages.apply() + apps.enforce()
        val browsers = browserPolicy.inPlace()
        trace.info(
            "config change applied", "dns_host" to config.dnsHost, "dns_was_in_place" to dnsWasInPlace, "dns_ok" to dns,
            "browsers_ok" to browsers, "app_problems" to appProblems.size,
        )
        return dns && browsers
    }

    /** Whether Private DNS is set to the DNS filter, or to its fallback when the config has one. */
    private fun dnsInPlace(): Boolean =
        privateDns.inPlace(config.dnsHost) || config.dnsFallback?.let(privateDns::inPlace) == true

    /**
     * Move Private DNS between the DNS filter and its fallback when the
     * network says to ([DnsFailover], docs/src/design/enforcement.md,
     * "DNS"). Only ever between the two hosts of the config in force, so the
     * phone is filtered throughout. Returns the step taken.
     */
    fun dnsFailover(): DnsFailover.Step = synchronized(POLICY_LOCK) { dnsFailoverLocked() }

    /** How long until [dnsFailover] may move, if the network stays as it is, or null ([DnsFailover.recheckInMs]). */
    fun dnsRecheckInMs(): Long? = synchronized(POLICY_LOCK) { dnsFacts()?.let(DnsFailover::recheckInMs) }

    /** What [DnsFailover] decides from, or null when there is nothing to decide: not armed, or no fallback. */
    private fun dnsFacts(): DnsFailover.Facts? {
        if (lifecycle != Lifecycle.ARMED) return null
        val config = config
        val fallback = config.dnsFallback ?: return null
        val network = NetworkState.read(appContext)
        return DnsFailover.Facts(
            config.dnsHost, fallback, privateDns.currentHost(), network.state, System.currentTimeMillis(),
            store.dnsSwitchedAt, store.dnsFruitlessAt, network.notValidatedForMs,
        )
    }

    private fun dnsFailoverLocked(): DnsFailover.Step {
        val facts = dnsFacts() ?: return DnsFailover.Step.STAY
        val primary = facts.primary
        val fallback = facts.fallback ?: return DnsFailover.Step.STAY
        val now = facts.nowMs
        val step = DnsFailover.decide(facts)
        if (step == DnsFailover.Step.STAY) return step
        trace.info("Private DNS: switching", "step" to step, "network" to facts.network, "in_use" to facts.inUse)
        val (host, ok) = when (step) {
            // Written directly if the platform's test fails, as it will when
            // the primary does not answer: the fallback's own name cannot be
            // looked up then.
            DnsFailover.Step.TO_FALLBACK -> fallback to (privateDns.apply(fallback, uncheckedFallback = true) == Result.Ok)
            // The platform's test only, which now looks the primary up
            // through the fallback: set only if the primary answers. A
            // failure is the usual case and changes nothing. With other users
            // or profiles on the phone the test is refused and the fallback
            // stays, which still filters.
            DnsFailover.Step.TRY_PRIMARY -> primary to (privateDns.apply(primary, uncheckedFallback = false) == Result.Ok)
            // BACK_TO_PRIMARY: neither answers, so most likely nothing would;
            // the primary is set back, as when the fallback was never there.
            else -> primary to (privateDns.apply(primary, uncheckedFallback = true) == Result.Ok)
        }
        if (!ok) {
            trace.debug("Private DNS: not switched", "step" to step, "host" to host)
            return DnsFailover.Step.STAY
        }
        (if (host == fallback) Meters.dnsToFallback else Meters.dnsToPrimary).inc()
        store.dnsSwitchedAt = now
        if (step == DnsFailover.Step.BACK_TO_PRIMARY) store.dnsFruitlessAt = now
        val why = when (step) {
            DnsFailover.Step.TO_FALLBACK -> "no_answer"
            DnsFailover.Step.TRY_PRIMARY -> "answers"
            else -> "fallback_no_help"
        }
        log.record("dns_fallback", mapOf("step" to Json.Str(if (host == fallback) "on" else "off"), "host" to Json.Str(host), "why" to Json.Str(why)))
        return step
    }

    /** Whether Private DNS is on the fallback filter now, for the status screens. */
    val onDnsFallback: Boolean
        get() = lifecycle == Lifecycle.ARMED && config.dnsFallback?.let(privateDns::inPlace) == true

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
     * Give Android QuitLock's name and message for the places where it would
     * say "your organization" or show its stock text for a blocked action
     * (docs/src/design/enforcement.md, "What Android says"). They block
     * nothing, so they are set as soon as QuitLock is device owner, armed or
     * not. Not during a removal, which clears them. Set without a look at
     * what is there: Android refuses to tell a device owner its own
     * organisation name, and writes nothing when the text is the same
     * (docs/src/dev/platform-facts.md, item 35).
     */
    fun applyLabels() = synchronized(POLICY_LOCK) {
        if (!isDeviceOwner || store.removing) return@synchronized
        dpm.setOrganizationName(admin, appContext.getString(R.string.app_name))
        dpm.setShortSupportMessage(admin, appContext.getString(R.string.blocked_message))
    }

    /** Teardown: take back what [applyLabels] set. Only words, so a failure must not hold the removal up. */
    private fun clearLabels() {
        try {
            dpm.setOrganizationName(admin, null)
            dpm.setShortSupportMessage(admin, null)
        } catch (e: RuntimeException) {
            trace.warn("could not clear QuitLock's name and message", "then" to "teardown goes on", cause = e)
        }
    }

    /**
     * Finish a removal that was started and did not complete (a step failed,
     * or the process died part-way). Called by upkeep. Returns null when
     * there was none to finish.
     */
    fun finishRemoval(): Result? = synchronized(POLICY_LOCK) {
        if (!store.removing || store.armed) return@synchronized null
        trace.problem("removal not finished") {
            trace.info("trying again what is left of it")
            teardownLocked()
        }
    }

    /**
     * Verify every policy and re-apply any that drifted (docs/src/design/enforcement.md, "Self-check").
     * Returns a description of each problem found, empty if all was in
     * place. Does nothing unless armed.
     */
    fun selfCheck(): List<String> = synchronized(POLICY_LOCK) { selfCheckLocked() }

    private fun selfCheckLocked(): List<String> {
        if (lifecycle != Lifecycle.ARMED) return emptyList()
        return Meters.selfCheckTime.time {
            trace.span("self-check", level = Level.Debug) { selfCheckSteps() }
        }
    }

    private fun selfCheckSteps(): List<String> {
        val problems = mutableListOf<String>()
        fun repaired(what: String, ok: Boolean) {
            Meters.selfCheckDrift.inc()
            if (ok) trace.warn("drift found and re-applied", "what" to what)
            else trace.error("drift found and could not be re-applied", "what" to what)
            problems += if (ok) "$what (re-applied)" else "$what (could not re-apply)"
        }
        // Each check on its own: one that throws must not skip the rest,
        // above all turning adb off and rescheduling the periodic job.
        fun step(what: String, block: () -> Unit) = trace.attempt("check $what", level = Level.Debug) { span ->
            try {
                block()
            } catch (e: RuntimeException) {
                span.recovered(e, "then" to "reported as a problem; the other checks still run")
                problems += "Could not check $what: " + (e.message ?: e.javaClass.simpleName)
            }
        }

        step("Private DNS") {
            val host = config.dnsHost
            val dnsSet = dnsInPlace()
            if (!dnsSet || !restricted(UserManager.DISALLOW_CONFIG_PRIVATE_DNS)) {
                val what = if (!dnsSet) "Private DNS was not set to $host" else "Private DNS settings were not locked"
                repaired(what, privateDns.apply(config.dnsHost, uncheckedFallback = true) == Result.Ok)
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
            browserPolicy.repair()?.let { repaired("A browser's configuration had changed", it) }
            if (browserRequired && !managedBrowserInstalled) problems += "No supported browser is installed"
        }

        // New apps are judged here too, so this covers installs the app was not running for.
        step("apps") { problems += apps.enforce() }
        step("pages in apps") { problems += appPages.apply() }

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
        if (problems.isEmpty()) trace.debug("all clear")
        else trace.info("the self-check found problems", "count" to problems.size, "list" to problems)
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
        if (!privateDns.hostSetAndLocked()) found += "private_dns"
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
        val left = failed + released
        if (left.isEmpty()) trace.info("rolled back: nothing left in place")
        else trace.error("the rollback left things in place", "failed" to left)
        return left
    }

    private fun teardownLocked(): Result = trace.span("teardown") { teardownSteps() }

    private fun teardownSteps(): Result {
        if (!isDeviceOwner) {
            trace.info("not device owner, nothing left to undo")
            store.removing = false
            return Result.Ok // Nothing left to undo.
        }
        if (store.armed) {
            trace.warn("refused: still armed")
            return Result.Failed(Reason.ARMED)
        }
        trace.info("started")
        // Until device owner is given up, upkeep retries this.
        store.removing = true

        val (failed, dnsLeft) = releasePolicies()

        if (failed.isNotEmpty()) {
            // Device owner is kept: what failed can only be undone by the
            // device owner, so giving it up now could leave it in place for
            // good. Upkeep tries again, and the screen says so.
            logTeardownFailure(failed)
            trace.error("steps failed", "failed" to failed, "then" to "device owner is kept and upkeep tries again")
            return Result.Failed(Reason.UNEXPECTED, failed.joinToString("; "))
        }

        trace.info("policies released, clearing enrolment and device owner", "private_dns_left" to dnsLeft)
        clearLabels()
        // Before the device ID goes, which a last message to the group needs.
        Circle.get(appContext).forgetForRemoval()
        WifiStore(appContext).clear()
        store.clearEnrolment()
        // Deprecated since API 26 as "for testing", but it is the only way to
        // give up device owner without a factory reset. See docs/src/dev/platform-facts.md.
        try {
            @Suppress("DEPRECATION")
            dpm.clearDeviceOwnerApp(appContext.packageName)
        } catch (e: RuntimeException) {
            val why = "device_owner: " + (e.message ?: e.javaClass.simpleName)
            trace.error("could not give up device owner", "then" to "upkeep tries again", cause = e)
            logTeardownFailure(listOf(why))
            return Result.Failed(Reason.UNEXPECTED, why)
        }
        store.loggedProblems = ""
        store.loggedTeardownFailure = ""
        store.removedDnsHost = dnsLeft
        store.removed = true
        store.removing = false
        log.record("teardown", dnsLeft?.let { mapOf("private_dns_left" to Json.Str(it)) } ?: emptyMap())
        trace.info("complete: device owner given up")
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
        fun step(what: String, block: () -> Unit) = trace.attempt("release $what", level = Level.Debug) { span ->
            try {
                block()
            } catch (e: RuntimeException) {
                span.recovered(e, "then" to "the other steps still run, so as much as possible is undone")
                failed += what + ": " + (e.message ?: e.javaClass.simpleName)
            }
        }
        step("apps") { apps.releaseAll() }
        for (name in Browsers.configured.sorted()) {
            step("browser $name") { browserPolicy.clear(name) }
        }
        step("pages in apps") { appPages.clearAll() }
        // Private DNS is the one step that may not take (unaffiliated users
        // block both ways of setting it). It must not hold the removal up:
        // once its lock below is cleared, the user can change it in Settings.
        var dnsLeft: String? = null
        step("dns_lock") { dpm.clearUserRestriction(admin, UserManager.DISALLOW_CONFIG_PRIVATE_DNS) }
        try {
            if (privateDns.release() != Result.Ok) dnsLeft = privateDns.currentHost()
        } catch (e: RuntimeException) {
            trace.warn("releasing Private DNS threw", "then" to "the user can change it in Settings", cause = e)
            dnsLeft = privateDns.currentHost()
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
        // Set only while a phone PIN or password is typed (SecretPad); never left behind.
        step("screen_capture") { dpm.setScreenCaptureDisabled(admin, false) }

        return failed to dnsLeft
    }

    /** Log a failed teardown when it differs from the last, so a retry every 15 minutes does not fill the log. */
    private fun logTeardownFailure(failed: List<String>) {
        val key = failed.sorted().joinToString("\n")
        if (key == store.loggedTeardownFailure) return
        store.loggedTeardownFailure = key
        log.record("teardown_failed", mapOf("failed" to Json.Arr(failed.map { Json.Str(it.take(300)) })))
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
         * Internal for the device tests, which hold it while they change policy
         * behind QuitLock's back and run the self-check, so that background
         * upkeep cannot repair the change first.
         */
        internal val POLICY_LOCK = Any()
    }
}
