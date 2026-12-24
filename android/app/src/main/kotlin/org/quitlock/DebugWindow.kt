package org.quitlock

import android.content.Context
import android.os.SystemClock
import dev.t342.tracemark.logger
import dev.t342.tracemark.problem
import org.quitlock.core.Json
import org.quitlock.core.Meters
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit

/** The developer log (docs/src/dev/debugging.md). */
private val trace = logger("DebugWindow")

/**
 * The debugging window: on an armed release build, USB debugging turned on
 * for a few minutes by a tap on the phone, for a computer that cannot use
 * the USB accessory (docs/src/design/connecting.md). It is the only time an
 * armed phone has adb on (docs/src/design/invariants.md, "adb is off while armed").
 *
 * While it is open, the tamper watch checks every second for what an adb
 * shell could change, and ends the window on finding anything. Closing turns
 * adb off, puts the debugging restriction back and runs the full self-check.
 * Opening and closing are logged.
 *
 * Unarmed and in dev builds QuitLock leaves adb alone, so there is no window
 * to open. One instance per process; get it with [DebugWindow.get].
 */
class DebugWindow internal constructor(
    context: Context,
    private val core: Core,
    /** Overrides the time limit, for tests. */
    private val limitOverrideMs: Long? = null,
    /** For tests on a build that leaves adb alone: open a window anyway, to exercise the watch. */
    private val evenWithAdbUnmanaged: Boolean = false,
) {
    private val enforcer = core.enforcer
    private val appContext = context.applicationContext
    private val timer = Executors.newSingleThreadScheduledExecutor()
    private val lock = Any()

    private var timeout: ScheduledFuture<*>? = null
    private var watch: TamperWatch? = null
    private var limitMs = 0L

    /** When the open window ends (elapsedRealtime), or null. Read without the lock by the screen. */
    @Volatile
    private var deadline: Long? = null

    /** Milliseconds left before the window closes by itself, or null if none is open. Takes no lock. */
    val remainingMs: Long?
        get() = deadline?.let { (it - SystemClock.elapsedRealtime()).coerceAtLeast(0) }

    /** Whether a window may be opened: only where QuitLock keeps adb off. */
    val available: Boolean get() = enforcer.keepsAdbOff || (evenWithAdbUnmanaged && enforcer.lifecycle == org.quitlock.core.Lifecycle.ARMED)

    /**
     * Open the window: adb on until the limit. Called only from the button on
     * the phone. Returns false when there is nothing to open (not armed, a
     * dev build, or already open).
     */
    fun open(): Boolean {
        var failure: Exception? = null
        synchronized(lock) {
            if (deadline != null || !available) {
                trace.warn("debugging window not opened", "already_open" to (deadline != null), "available" to available, "keeps_adb_off" to enforcer.keepsAdbOff)
                return false
            }
            limitMs = limitOverrideMs ?: LIMIT_MS
            trace.info("opening a debugging window", "limit_ms" to limitMs)
            // From here an install may come through adb, so it is judged as one.
            enforcer.apps.sessionOpened(System.currentTimeMillis())
            // Marked open before adb comes on: a self-check in between would
            // otherwise see adb on outside a window and turn it off again.
            openFlag = true
            deadline = SystemClock.elapsedRealtime() + limitMs
            try {
                enforcer.store.sessionOpenedAt = System.currentTimeMillis()
                // Repair first, so the watch judges only what happens while adb is on.
                enforcer.selfCheck()
                enforcer.openAdbForSession()
                timeout = timer.schedule({ close("time_limit") }, limitMs, TimeUnit.MILLISECONDS)
                Events.get(appContext).record("debug_window_open", mapOf("limit_ms" to Json.Num(limitMs)))
                // If the process dies with adb on, this run turns it off,
                // and the alarm too, should a shell cancel the job.
                UpkeepJob.scheduleAfterSession(appContext, limitMs)
                WindowAlarmReceiver.set(appContext, limitMs)
                watch = TamperWatch(appContext, enforcer) { what, pkg -> tampered(what, pkg) }
                Meters.windowsOpened.inc()
                trace.info("debugging window open: adb on, tamper watch running")
            } catch (e: Exception) {
                trace.error("opening the debugging window failed; closing it at once", cause = e)
                failure = e
            }
        }
        LinkService.update(appContext)
        // Outside the lock: closing runs upkeep, which takes other locks.
        failure?.let {
            close("error")
            throw it
        }
        return true
    }

    /**
     * Close the window: adb off, restriction back, full self-check. Safe to
     * call at any time and more than once. [reason] goes to the event log.
     */
    fun close(reason: String = "turned_off") {
        synchronized(lock) {
            val end = deadline ?: return
            val openMs = limitMs - (end - SystemClock.elapsedRealtime()).coerceAtLeast(0)
            trace.info("closing the debugging window", "reason" to reason, "open_ms" to openMs)
            deadline = null
            openFlag = false
            timeout?.cancel(false)
            timeout = null
            // Nothing here may stop adb going off below.
            quietly { watch?.stop() }
            watch = null
            // If this throws, upkeep below (and every later one) tries again:
            // the self-check turns adb off whenever no window is open.
            quietly { enforcer.closeAdbAfterSession() }
            quietly { WindowAlarmReceiver.cancel(appContext) }
            quietly { enforcer.apps.sessionsClosed(System.currentTimeMillis()) }
            quietly { enforcer.store.sessionOpenedAt = null }
            quietly {
                Events.get(appContext).record(
                    "debug_window_close",
                    mapOf("reason" to Json.Str(reason), "open_ms" to Json.Num(openMs)),
                )
            }
        }
        LinkService.update(appContext)
        core.upkeep("debugging window closed")
    }

    /** The tamper watch found a change against policy: log it and close the window at once. */
    private fun tampered(what: List<String>, pkg: String?) {
        if (deadline == null) return
        // Everything closing the window does, upkeep included, is marked as part of this.
        trace.problem("tampering with the window open", "what" to what, "package" to pkg) {
            val data = linkedMapOf<String, Json>("what" to Json.Arr(what.map(Json::Str)))
            pkg?.let { data["package"] = Json.Str(it) }
            Events.get(appContext).record("tamper", data)
            close("tamper")
        }
    }

    /** The window's inner state, read-only, for the developer tools. */
    internal fun inspect(): List<Pair<String, String>> = listOf(
        "open" to (deadline != null).toString(),
        "available" to available.toString(),
        "remaining" to (remainingMs?.let { "${it / 1000} s" } ?: "-"),
        "watching" to (watch != null).toString(),
    )

    private inline fun quietly(action: () -> Unit) {
        try {
            action()
        } catch (e: Exception) {
            // Nothing useful to do; the steps after this one matter more.
            trace.warn("a step closing the debugging window failed", "then" to "the other steps still run", cause = e)
        }
    }

    companion object {
        /** Hard limit on a debugging window: adb is a shell on the phone. */
        const val LIMIT_MS = 5 * 60 * 1000L

        @Volatile
        private var openFlag = false

        /** Whether a window is open in this process. If the process died, none is. */
        val isOpen: Boolean get() = openFlag

        /**
         * At process start: a window the last process did not live to close
         * is logged as closed now. The self-check that follows turns adb off.
         * Older versions logged sessions here, under the same stored time.
         */
        fun closeOrphan(context: Context, store: StateStore) {
            val since = store.sessionOpenedAt ?: return
            if (openFlag) return
            trace.warn("a debugging window was left open by a process that died: logged as closed", "opened_ms_ago" to System.currentTimeMillis() - since)
            store.sessionOpenedAt = null
            Events.get(context).record(
                "debug_window_close",
                mapOf("reason" to Json.Str("app_stopped"), "open_ms" to Json.Num((System.currentTimeMillis() - since).coerceAtLeast(0))),
            )
        }

        @Volatile
        private var instance: DebugWindow? = null

        fun get(context: Context): DebugWindow =
            instance ?: synchronized(this) {
                instance ?: DebugWindow(context, Core.get(context)).also { instance = it }
            }

        /** The instance if one exists, without creating it. */
        fun peek(): DebugWindow? = instance
    }
}
