package org.quitlock

import android.content.Context
import android.os.SystemClock
import android.provider.Settings
import dev.t342.tracemark.Level
import dev.t342.tracemark.attempt
import dev.t342.tracemark.logger
import org.quitlock.core.BundleProcessor
import org.quitlock.core.Bytes
import org.quitlock.core.Clock
import org.quitlock.core.DelayEngine
import org.quitlock.core.DelayTier
import org.quitlock.core.DnsFailover
import org.quitlock.core.DnsMigration
import org.quitlock.core.Effects
import org.quitlock.core.EventSink
import org.quitlock.core.Json
import org.quitlock.core.Meters
import org.quitlock.core.Pending
import org.quitlock.core.VersionChange
import org.quitlock.core.WatchedPendingStore

/** The developer log (docs/src/dev/debugging.md). */
private val trace = logger("Core")

/** The phone's real clocks. */
class DeviceClock(private val context: Context) : Clock {
    override fun wallMs() = System.currentTimeMillis()

    /** Includes time spent asleep. */
    override fun elapsedMs() = SystemClock.elapsedRealtime()

    override fun bootCount() = Settings.Global.getInt(context.contentResolver, Settings.Global.BOOT_COUNT, 0).toLong()
}

/**
 * The pieces every entry point shares (screen, session, file import, boot):
 * one enforcer, one delay engine, one bundle processor. One instance per process.
 */
class Core internal constructor(
    context: Context,
    val enforcer: Enforcer,
    clock: Clock,
) {
    private val appContext = context.applicationContext

    /** The delay engine. Each save also updates the countdown notification ([Countdowns]). */
    val engine = DelayEngine(WatchedPendingStore(enforcer.store) { Countdowns.follow(appContext, it, clock.wallMs()) }, clock)

    val updater = Updater(context)

    val processor = BundleProcessor(
        store = enforcer.store,
        lifecycle = { enforcer.lifecycle },
        nowMs = clock::wallMs,
        engine = engine,
        effects = object : Effects {
            override fun enforce(): Boolean {
                // At each change, so that none passes unseen while nothing asks.
                enforcer.storedConfig?.let { WifiStore(appContext).on(it.wifi) }
                return enforcer.applyConfigChange()
            }
            override fun exit() {
                enforcer.exitAfterDelay()
            }
            override fun enrolled() = enforcer.enrolled()
            override fun checkUpdate(apk: ByteArray) = updater.check(apk)
            override fun stageUpdate(apk: ByteArray) = updater.stage(apk)
            override fun installUpdate(sha256: Bytes) = updater.install(sha256)
            override fun discardUpdate() = updater.discard()
        },
        // A change, an approval or a countdown is what a group's leaders act
        // on, so each asks for a sync, which does nothing in no group.
        log = Events.get(context).let { events ->
            EventSink { kind, data ->
                events.record(kind, data)
                Circle.get(appContext).syncSoon("history: $kind")
            }
        },
        clock = clock,
    )

    /**
     * Remove QuitLock from an UNARMED phone. Holds the bundle processor's
     * lock first, as every change of state does (processor, then policy):
     * a bundle being processed cannot then save its keys back after
     * teardown has cleared them.
     */
    fun teardown(): Enforcer.Result = synchronized(processor) { enforcer.teardown() }

    /**
     * Arm, holding the bundle processor's lock first, as every change of
     * state does: a change the verifier judged while the phone was not armed
     * (so at once) cannot then be applied to a phone that has just armed.
     */
    fun arm(): Enforcer.Result = synchronized(processor) { enforcer.arm() }.also {
        if (it == Enforcer.Result.Ok) Circle.get(appContext).syncSoon("armed")
    }

    /** How long a re-pair waits in partner mode. In solo mode it is immediate. */
    val partnerRePairDelayMs: Long
        get() = DelayEngine.partnerRePairDelayMs(enforcer.config.delayTier)

    val tier: DelayTier get() = enforcer.config.delayTier

    /**
     * Routine upkeep: apply a pending action whose delay has passed, move
     * Private DNS to or from the fallback filter, then verify policy, then install an update that waited for a debugging window
     * to close. Called on app open, on a timer while the screen shows, at boot,
     * after an update and when a debugging window closes. Returns the action applied, if any.
     * [reason] says who asked, for the developer log.
     */
    @Synchronized
    fun upkeep(reason: String = "unspecified"): Pending? = Meters.upkeepTime.time {
        trace.span("upkeep", "reason" to reason) { upkeepSteps(reason) }
    }

    private fun upkeepSteps(reason: String): Pending? {
        trace.debug("started", "reason" to reason, "lifecycle" to enforcer.lifecycle, "removing" to enforcer.store.removing)
        // Each step on its own: one that throws must not stop the others,
        // above all the self-check, which turns adb off after a debugging window and
        // re-suspends apps. A due action that fails stays pending and is
        // tried again next time; it can still be cancelled on the phone.
        val errors = mutableListOf<String>()
        // An attempt, so the developer log shows each step's outcome, and
        // what a step logs carries its name. A step that throws is reported
        // as RECOVERED: the others still run. Only exceptions are caught, as
        // before; an Error still ends the process.
        fun <T> step(name: String, block: () -> T): T? = trace.attempt("step $name", level = Level.Debug) { span ->
            try {
                block()
            } catch (e: Exception) {
                span.recovered(e, "then" to "the other steps still run")
                errors += "$name: " + (e.message ?: e.javaClass.simpleName)
                null
            }
        }
        val applied = step("due") { processor.runDue() }
        // A removal that did not finish (a failed step, or the process died part-way).
        step("removal") { synchronized(processor) { enforcer.finishRemoval() } }
        step("removed") {
            if (enforcer.store.removed && enforcer.isDeviceOwner) {
                // Set up again since the last removal.
                enforcer.store.removed = false
                enforcer.store.removedDnsHost = null
            }
        }
        step("labels") { enforcer.applyLabels() }
        step("app_icon") { AppIcon.repair(appContext) }
        step("dns_fallback") { enforcer.dnsFailover() }
        step("self_check") { enforcer.selfCheck() }
        step("update") { updater.commitIfFree() }
        Meters.upkeepFailedSteps.inc(errors.size.toLong())
        noteErrors(errors)
        noteState(reason, errors)
        // The reason again: Logcat shows a span's name without its fields.
        trace.info("done", "reason" to reason, "applied" to applied?.kind?.wire, "errors" to errors.size)
        return applied
    }

    /**
     * For the periodic job, after [upkeep]: a network that does not work
     * counts only once it has stayed so for a while ([DnsFailover]), and a
     * process started for the job has only just seen it. Wait that out here,
     * while the job keeps the process running, rather than until the next
     * job. Returns at once when there is nothing to wait for.
     */
    fun awaitDnsFallback() {
        val waitMs = enforcer.dnsRecheckInMs() ?: return
        trace.debug("waiting to see whether the network starts working", "wait_ms" to waitMs)
        Thread.sleep(waitMs)
        enforcer.dnsFailover()
    }

    /**
     * Record what upkeep could not do, for the status screen, and in the
     * event log when it differs from last time, so a failure that repeats
     * every 15 minutes is written once. Never throws.
     */
    private fun noteErrors(errors: List<String>) {
        try {
            val text = errors.joinToString("; ").take(500).ifEmpty { null }
            val store = enforcer.store
            if (text == store.upkeepError) return
            store.upkeepError = text
            if (text != null) {
                Events.get(appContext).record("upkeep_error", mapOf("errors" to Json.Arr(errors.map { Json.Str(it.take(300)) })))
            }
        } catch (e: Exception) {
            // Storage itself is failing; the next upkeep tries again.
            trace.error("could not record upkeep errors", cause = e)
        }
    }

    /**
     * Keep QuitLock's state as text for a log dump ([Logs.noteState]). Reads
     * only what is stored: the stored action rather than [DelayEngine.current],
     * which saves a checkpoint of the countdown. Never throws.
     */
    private fun noteState(reason: String, errors: List<String>) {
        try {
            val store = enforcer.store
            val problems = enforcer.lastProblems
            Logs.noteState(
                "after" to "upkeep, $reason",
                "lifecycle" to enforcer.lifecycle.name.lowercase() + if (store.removing) ", removal not finished" else "",
                "build" to BuildKind.current.wire + if (TesterMode.on(appContext)) ", tester mode" else "",
                "debugging window" to if (DebugWindow.isOpen) "open" else "closed",
                "waiting action" to store.loadPending()?.let { "${it.kind.wire}, ${it.countdown.remainingMs / 60_000} of ${it.totalMs / 60_000} min left" },
                "DNS filter" to if (enforcer.onDnsFallback) "the fallback is in use" else "the fallback is not in use",
                "suspended apps" to enforcer.apps.suspendedCount,
                "self-check problems" to problems.joinToString("; ").ifEmpty { null },
                "upkeep errors" to errors.joinToString("; ").ifEmpty { null },
                "last update error" to store.lastUpdateError,
            )
        } catch (e: Exception) {
            trace.warn("could not note the state for log dumps", "then" to "a dump shows the one before", cause = e)
        }
    }

    /**
     * Run [upkeep] off the caller's thread. Requests that arrive while one is
     * waiting to run are folded into it, so a burst of broadcasts costs one run.
     */
    fun upkeepSoon() {
        if (!queued.compareAndSet(false, true)) return
        background.execute {
            queued.set(false)
            upkeep("soon (install broadcast or screen)")
        }
    }

    private val background = java.util.concurrent.Executors.newSingleThreadExecutor()
    private val queued = java.util.concurrent.atomic.AtomicBoolean(false)

    /**
     * Things only the one long-lived instance does: close a debugging window
     * left open by a process that died while it was open, listen for installs
     * while the process lives, and make sure the periodic job is scheduled.
     */
    private fun startWatching(context: Context) {
        trace.info(
            "process started", "version" to BuildConfig.VERSION_NAME, "build" to BuildKind.current.wire,
            "android" to android.os.Build.VERSION.SDK_INT, "lifecycle" to enforcer.lifecycle,
        )
        Logs.noteState("after" to "process start, before any upkeep", "lifecycle" to enforcer.lifecycle.name.lowercase())
        if (!DebugWindow.isOpen) {
            DebugWindow.closeOrphan(context.applicationContext, enforcer.store)
            enforcer.apps.sessionsClosed(System.currentTimeMillis())
        }
        noteVersion(context)
        // Off the caller's thread: enforcing the moved config may wait on the network.
        background.execute { migrateDnsOnce() }
        PackageWatcher.register(context.applicationContext, this)
        // A network change can mean the DNS filter stopped or started
        // answering; between upkeeps, only while the process lives.
        NetworkState.watch(context.applicationContext) {
            background.execute {
                try {
                    enforcer.dnsFailover()
                } catch (e: Exception) {
                    trace.warn("DNS fallback check failed; upkeep tries again", cause = e)
                }
            }
        }
        UpkeepJob.schedule(context.applicationContext)
    }

    /**
     * Move a phone off the old default DNS filter, once, at the first start
     * of a version that does it ([DnsMigration]). Under the processor's lock,
     * as every change of state is. Remembered only once done, so a process
     * that dies part-way tries again; running twice changes nothing.
     */
    private fun migrateDnsOnce() {
        try {
            val store = enforcer.store
            if (store.dnsMigrated) return
            synchronized(processor) {
                val moved = DnsMigration.run(store, engine, Events.get(appContext))
                store.dnsMigrated = true
                if (moved != null) enforcer.applyConfigChange()
            }
        } catch (e: Exception) {
            trace.error("moving off the old default DNS filter failed; the next start tries again", cause = e)
        }
    }

    /**
     * A new version since the last start is logged once, with the version it
     * brought and whether QuitLock's own update installed it
     * ([org.quitlock.core.VersionChange]).
     */
    private fun noteVersion(context: Context) {
        val store = enforcer.store
        val now = BuildConfig.VERSION_CODE.toLong()
        val before = store.lastVersionCode
        val expected = store.expectedVersionCode
        if (VersionChange.consumed(before, now, expected)) store.expectedVersionCode = null
        if (before == now) return
        store.lastVersionCode = now
        val step = VersionChange.step(before, now, expected)
        if (step == VersionChange.OUTSIDE) {
            trace.warn("the app was replaced outside QuitLock's own update", "before" to before, "now" to now, "expected" to expected)
        } else {
            trace.info("app version changed since last start", "before" to before, "now" to now)
        }
        step?.let {
            Events.get(context).record(
                "update",
                mapOf("step" to Json.Str(it), "version" to Json.Str(BuildConfig.VERSION_NAME)),
            )
        }
    }

    companion object {
        @Volatile
        private var instance: Core? = null

        fun get(context: Context): Core =
            instance ?: synchronized(this) {
                instance ?: Core(context, Enforcer(context), DeviceClock(context.applicationContext)).also {
                    instance = it
                    it.startWatching(context)
                }
            }
    }
}
