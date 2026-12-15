package org.quitlock

import android.annotation.SuppressLint
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.database.ContentObserver
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.provider.Settings
import dev.t342.tracemark.logger

/** The developer log (docs/src/dev/debugging.md). */
private val trace = logger("TamperWatch")

/**
 * Watches for tampering while USB debugging is allowed on an armed phone
 * ([DebugWindow], docs/src/design/connecting.md). That gives the computer an adb shell, and a
 * shell can change some things a device owner has set; docs/src/dev/platform-facts.md,
 * item 16, lists what it can and cannot change.
 *
 * Policy is checked every second, and at once when a global setting
 * changes, an app is installed or released from suspension, or a user
 * restriction changes. The first thing found is reported once to
 * [onTamper], which closes the window; the self-check that follows repairs
 * what it can.
 *
 * Checks look at whether policy still holds ([Enforcer.drift]), not at what
 * changed, so QuitLock's own changes meanwhile never count.
 */
class TamperWatch(
    context: Context,
    private val enforcer: Enforcer,
    private val onTamper: (what: List<String>, pkg: String?) -> Unit,
) {
    private val appContext = context.applicationContext
    private val thread = HandlerThread("quitlock-tamper").apply { start() }
    private val handler = Handler(thread.looper)

    /** Until [stop]: the observer and receivers are registered. */
    @Volatile
    private var running = true

    /** Once something was reported: nothing more is checked or reported. */
    @Volatile
    private var tripped = false

    /**
     * QuitLock cannot undo these two by itself. A background restriction is
     * lifted only from an adb shell, so only while debugging is allowed; the
     * battery exemption may never have been given. If either was already
     * there when the window opened, it does not close the window (else the
     * window that could fix it would close at once); the self-check keeps
     * reporting it.
     */
    private val accepted = enforcer.drift().filter { it in UNFIXABLE }.toSet()

    private val observer = object : ContentObserver(handler) {
        override fun onChange(selfChange: Boolean, uri: Uri?) = check()
    }

    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (!running || tripped) return
            if (intent.action == Intent.ACTION_PACKAGE_ADDED) {
                val name = intent.data?.schemeSpecificPart
                if (name != null && enforcer.apps.cameThroughAdb(name)) {
                    report(listOf("adb_install"), name)
                    return
                }
            }
            check()
        }
    }

    private val poll = object : Runnable {
        override fun run() {
            check()
            if (running && !tripped) handler.postDelayed(this, POLL_MS)
        }
    }

    init {
        // Every global setting: the proxy, Private DNS, automatic time and
        // wireless debugging all live there, and checking costs little.
        appContext.contentResolver.registerContentObserver(Settings.Global.CONTENT_URI, true, observer)
        val packages = IntentFilter().apply {
            addAction(Intent.ACTION_PACKAGE_ADDED)
            addDataScheme("package")
        }
        val system = IntentFilter().apply {
            addAction(Intent.ACTION_PACKAGES_UNSUSPENDED)
            addAction(ACTION_USER_RESTRICTIONS_CHANGED)
        }
        listen(packages)
        listen(system)
        handler.post(poll)
        trace.info("watching for tampering", "poll_ms" to POLL_MS, "accepted_already" to accepted)
    }

    /** Only the system sends these broadcasts. Before API 33 there is no flag to say so. */
    @SuppressLint("UnspecifiedRegisterReceiverFlag")
    private fun listen(filter: IntentFilter) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            appContext.registerReceiver(receiver, filter, null, handler, Context.RECEIVER_NOT_EXPORTED)
        } else {
            appContext.registerReceiver(receiver, filter, null, handler)
        }
    }

    /** Stop watching. Safe to call more than once and from any thread. */
    @Synchronized
    fun stop() {
        if (!running) return
        running = false
        trace.info("tamper watch stopped", "tripped" to tripped)
        appContext.contentResolver.unregisterContentObserver(observer)
        try {
            appContext.unregisterReceiver(receiver)
        } catch (e: IllegalArgumentException) {
            // Already unregistered.
        }
        handler.removeCallbacksAndMessages(null)
        thread.quitSafely()
    }

    private fun check() {
        if (!running || tripped) return
        val found = enforcer.drift() - accepted
        if (found.isNotEmpty()) report(found, null)
    }

    private fun report(what: List<String>, pkg: String?) {
        synchronized(this) {
            if (!running || tripped) return
            tripped = true
        }
        trace.warn("tampering found", "what" to what, "package" to pkg)
        // Off this thread: closing the window stops this watch.
        Crashes.thread("quitlock-tamper-end") { onTamper(what, pkg) }.start()
    }

    private companion object {
        const val POLL_MS = 1_000L
        val UNFIXABLE = setOf("background_restricted", "battery_optimized")
        /** Sent by the system when a user restriction changes; not named in the public SDK. */
        const val ACTION_USER_RESTRICTIONS_CHANGED = "android.os.action.USER_RESTRICTIONS_CHANGED"
    }
}
