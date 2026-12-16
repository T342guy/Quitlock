package org.quitlock

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.SystemClock
import dev.t342.tracemark.logger

/** The developer log (docs/src/dev/debugging.md). */
private val trace = logger("WindowAlarm")

/**
 * The second fallback that ends a debugging window ([DebugWindow]) whose
 * process died before its timer ran (docs/src/design/connecting.md). The
 * first is a one-off job ([UpkeepJob.scheduleAfterSession]), which an adb
 * shell in the window could cancel (`cmd jobscheduler cancel`,
 * docs/src/dev/platform-facts.md, item 16). No shell command is known to
 * cancel another app's alarm; that is still to be checked on a phone
 * (docs/src/dev/manual-checks.md).
 *
 * The alarm is inexact, so it needs no permission, and may come a little
 * late, never early. Firing starts a fresh process if need be, whose upkeep
 * turns adb off: no window is open in it.
 */
class WindowAlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        trace.info("the debugging window's alarm fired", "window_open" to DebugWindow.isOpen)
        val result = goAsync()
        // As in BootReceiver: never crash here, so the periodic job still runs.
        Crashes.thread("quitlock-window-alarm") {
            try {
                Core.get(context).upkeep("debugging window alarm")
            } finally {
                result.finish()
            }
        }.start()
    }

    companion object {
        /** After the window's own limit: the timer, and then the job, should have closed it by then. */
        private const val SLACK_MS = 60_000L

        /** Set the alarm for [limitMs] from now, plus a margin. Replaces any earlier one. */
        fun set(context: Context, limitMs: Long) {
            val at = SystemClock.elapsedRealtime() + limitMs + SLACK_MS
            // While idle (Doze) too: a window must not outlast its limit because the screen went off.
            alarms(context).setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, at, intent(context, PendingIntent.FLAG_UPDATE_CURRENT)!!)
            trace.debug("debugging window alarm set", "after_ms" to limitMs + SLACK_MS)
        }

        /** Cancel the alarm, when the window closed in time. Safe when none is set. */
        fun cancel(context: Context) {
            val pending = intent(context, PendingIntent.FLAG_NO_CREATE) ?: return
            alarms(context).cancel(pending)
            pending.cancel()
            trace.debug("debugging window alarm cancelled")
        }

        /** Whether an alarm is set, for tests: its PendingIntent exists only while one is. */
        fun isSet(context: Context): Boolean = intent(context, PendingIntent.FLAG_NO_CREATE) != null

        private fun alarms(context: Context) = context.getSystemService(AlarmManager::class.java)

        private fun intent(context: Context, flags: Int): PendingIntent? = PendingIntent.getBroadcast(
            context.applicationContext,
            0,
            Intent(context.applicationContext, WindowAlarmReceiver::class.java),
            flags or PendingIntent.FLAG_IMMUTABLE,
        )
    }
}
