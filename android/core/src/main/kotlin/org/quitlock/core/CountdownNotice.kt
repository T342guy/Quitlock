package org.quitlock.core

import dev.t342.tracemark.atMostEvery
import dev.t342.tracemark.logger
import kotlin.math.abs
import kotlin.time.Duration.Companion.minutes

/** The developer log (docs/src/dev/debugging.md): a countdown notice that could not be shown. */
private val trace = logger("core.CountdownNotice")

/**
 * What the phone's countdown notification shows (docs/src/guide/phone-app.md,
 * "Notifications"): which action is counting down, and when it should apply.
 * The app posts it; deciding when it must be posted again lives here, so it
 * can be tested.
 */
data class CountdownNotice(val kind: PendingKind, val data: Json.Obj, val deadlineMs: Long, val remainingMs: Long) {
    companion object {
        /**
         * The estimated end moves by more than this only when the clock was
         * set. Smaller moves come from rounding at each checkpoint, and
         * posting again for them would only make the notification flicker.
         */
        const val DRIFT_MS = 60_000L

        /** The notice for [pending] at wall-clock time [wallNowMs], or null when nothing is left to count down. */
        fun of(pending: Pending?, wallNowMs: Long): CountdownNotice? {
            if (pending == null || pending.countdown.done) return null
            val remaining = pending.countdown.remainingMs
            return CountdownNotice(pending.kind, pending.data, wallNowMs + remaining, remaining)
        }

        /** Whether the notification showing [posted] must change to show [next]. */
        fun changed(posted: CountdownNotice?, next: CountdownNotice?): Boolean = when {
            posted == null || next == null -> posted != next
            posted.kind != next.kind || posted.data != next.data -> true
            else -> abs(posted.deadlineMs - next.deadlineMs) > DRIFT_MS
        }
    }
}

/**
 * A [PendingStore] that tells [saved] after every save, so the countdown
 * notification follows the countdown however it changed: started, carried
 * across a reboot, cancelled or applied.
 *
 * [saved] runs inside the delay engine's lock and must never stand in the way
 * of a countdown: what it throws is logged and dropped, so cancelling and
 * applying always go through (docs/src/design/invariants.md, "Cancel always works").
 */
class WatchedPendingStore(private val inner: PendingStore, private val saved: (Pending?) -> Unit) : PendingStore {
    override fun loadPending(): Pending? = inner.loadPending()

    override fun savePending(pending: Pending?) {
        inner.savePending(pending)
        try {
            saved(pending)
        } catch (e: Exception) {
            trace.atMostEvery(1.minutes, "notice")
                ?.warn("the countdown notification could not follow a change", "then" to "the countdown itself is unaffected", cause = e)
        }
    }
}
