package org.quitlock

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import dev.t342.tracemark.atMostEvery
import dev.t342.tracemark.logger
import kotlin.time.Duration.Companion.minutes

/** The developer log (docs/src/dev/debugging.md). */
private val trace = logger("ClockReceiver")

/**
 * The wall clock was set (docs/src/design/delays.md, "Clock changes"). A
 * countdown credits the wall-clock difference only across a reboot, so a
 * jump followed by a reboot would count the jump. Saving a checkpoint the
 * moment the clock is set absorbs the jump: from then on the countdown
 * measures from the new time, having earned only the time that truly passed.
 *
 * `TIME_SET` is a protected broadcast that only the system sends, and it is
 * one of the implicit broadcasts a manifest receiver still gets
 * (docs/src/dev/platform-facts.md). Direct-boot aware, like [BootReceiver]:
 * the state it touches lives in device-protected storage.
 */
class ClockReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_TIME_CHANGED) return
        val result = goAsync()
        Crashes.thread("quitlock-clock") {
            try {
                checkpoint(Core.get(context))
            } finally {
                result.finish()
            }
        }.start()
    }

    companion object {
        /**
         * Bring [core]'s countdowns up to date and save them: the delay, and
         * the phone-secret lockouts and partner-ready window. Returns the
         * delay's time left, or null when none runs.
         */
        fun checkpoint(core: Core): Long? = try {
            val pending = core.engine.current()
            core.processor.checkpointClocks()
            // A clock that is set often (network time) would fill the log.
            trace.atMostEvery(1.minutes, "clock set")?.info(
                "the wall clock was set; countdown checkpointed",
                "pending" to (pending?.kind?.wire ?: "none"),
                "remaining_ms" to pending?.countdown?.remainingMs,
            )
            pending?.countdown?.remainingMs
        } catch (e: RuntimeException) {
            // Not fatal: the next reading saves a checkpoint too, and the
            // periodic job reads it every 15 minutes.
            trace.warn("checkpointing the countdown after a clock change failed", "then" to "the next upkeep saves one", cause = e)
            null
        }
    }
}
