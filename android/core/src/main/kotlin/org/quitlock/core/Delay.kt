package org.quitlock.core

import dev.t342.tracemark.logger

/** The developer log (docs/src/dev/debugging.md): countdowns started, cancelled, finished and carried across reboots. */
private val trace = logger("core.DelayEngine")

/** Time as the countdown needs it. Behind an interface so tests can drive it. */
interface Clock {
    /** Wall-clock time, Unix milliseconds. Can jump. */
    fun wallMs(): Long

    /** Monotonic milliseconds since boot, counting time asleep. Restarts at each boot. */
    fun elapsedMs(): Long

    /** A number that is different after every boot. */
    fun bootCount(): Long
}

/**
 * How much of a delay is left, and when that was last worked out.
 *
 * The rules (docs/src/design/delays.md): within one boot only the monotonic clock earns
 * progress, so moving the wall clock earns nothing. Across a reboot the
 * monotonic clock has restarted, so the wall-clock difference is credited,
 * never less than zero.
 */
data class Countdown(val remainingMs: Long, val wallMs: Long, val elapsedMs: Long, val bootCount: Long) {

    /** The countdown brought up to date with [clock]. */
    fun advancedTo(clock: Clock): Countdown {
        val nowElapsed = clock.elapsedMs()
        // A monotonic clock that went backwards also means a reboot happened.
        val sameBoot = clock.bootCount() == bootCount && nowElapsed >= elapsedMs
        val credit = if (sameBoot) nowElapsed - elapsedMs else clock.wallMs() - wallMs
        return Countdown(
            remainingMs = (remainingMs - credit.coerceAtLeast(0)).coerceAtLeast(0),
            wallMs = clock.wallMs(),
            elapsedMs = nowElapsed,
            bootCount = clock.bootCount(),
        )
    }

    val done: Boolean get() = remainingMs <= 0

    companion object {
        fun starting(durationMs: Long, clock: Clock) =
            Countdown(durationMs, clock.wallMs(), clock.elapsedMs(), clock.bootCount())
    }
}

/** The kinds of action that wait out a delay. */
enum class PendingKind(val wire: String) {
    CONFIG("config"),
    KEY_ADD("key_add"),
    KEY_REMOVE("key_remove"),
    PARTNER_REMOVE("partner_remove"),
    EXIT("exit"),

    /** A re-pair in partner mode. */
    KEY_REPLACEMENT("key_replacement"),
    UPDATE("update"),

    /** A weaker rule for the partners. */
    RULE("rule");

    companion object {
        fun of(wire: String): PendingKind? = entries.firstOrNull { it.wire == wire }
    }
}

/**
 * A loosening action counting down. [data] is what to apply when it
 * completes (for a bundle, its body). [totalMs] is fixed when the action
 * starts: a later change of delay tier does not move the deadline.
 */
data class Pending(val kind: PendingKind, val data: Json.Obj, val totalMs: Long, val countdown: Countdown)

/** Durable storage for the one pending action. [savePending] must be atomic. */
interface PendingStore {
    fun loadPending(): Pending?
    fun savePending(pending: Pending?)
}

/** Holds at most one pending action and keeps its countdown honest. */
class DelayEngine(private val store: PendingStore, private val clock: Clock) {

    /**
     * The pending action with its countdown brought up to date, or null.
     * Every call saves a checkpoint, so progress made so far survives a reboot
     * and a wall-clock jump before the next call earns nothing.
     */
    @Synchronized
    fun current(): Pending? {
        val stored = store.loadPending() ?: return null
        val updated = stored.copy(countdown = stored.countdown.advancedTo(clock))
        if (updated.countdown.bootCount != stored.countdown.bootCount || clock.elapsedMs() < stored.countdown.elapsedMs) {
            trace.info(
                "countdown carried across a reboot (wall-clock credit)", "kind" to stored.kind.wire,
                "remaining_before_ms" to stored.countdown.remainingMs, "remaining_now_ms" to updated.countdown.remainingMs,
                "boot_before" to stored.countdown.bootCount, "boot_now" to updated.countdown.bootCount,
            )
        }
        if (updated != stored) store.savePending(updated)
        return updated
    }

    /** Start a countdown. Returns null, changing nothing, if one is already running. */
    @Synchronized
    fun start(kind: PendingKind, data: Json.Obj, durationMs: Long): Pending? {
        require(durationMs > 0) { "a delay must be positive" }
        store.loadPending()?.let {
            trace.warn("countdown not started: one is already running", "wanted" to kind.wire, "running" to it.kind.wire)
            return null
        }
        trace.info("countdown started", "kind" to kind.wire, "delay_ms" to durationMs, "boot" to clock.bootCount())
        return Pending(kind, data, durationMs, Countdown.starting(durationMs, clock)).also(store::savePending)
    }

    /**
     * Swap the pending action's data, keeping its kind and countdown. Used
     * once, to move a counting-down config change off the old default DNS
     * filter ([DnsMigration]); nothing else rewrites a waiting action.
     */
    @Synchronized
    fun replaceData(data: Json.Obj) {
        val stored = store.loadPending() ?: return
        trace.info("countdown's action rewritten", "kind" to stored.kind.wire, "remaining_ms" to stored.countdown.remainingMs)
        store.savePending(stored.copy(data = data))
    }

    /** Cancel instantly. Returns whether there was anything to cancel. */
    @Synchronized
    fun cancel(): Boolean {
        val pending = store.loadPending() ?: return false
        trace.info("countdown cancelled", "kind" to pending.kind.wire, "remaining_ms" to pending.countdown.remainingMs)
        store.savePending(null)
        return true
    }

    /** The pending action if its delay has fully passed, else null. It stays stored until [complete]. */
    @Synchronized
    fun due(): Pending? = current()?.takeIf { it.countdown.done }

    /** Forget a due action once it has been applied. */
    @Synchronized
    fun complete(applied: Pending) {
        val stored = store.loadPending() ?: return
        val same = stored.kind == applied.kind && stored.data == applied.data
        trace.info("countdown finished and applied", "kind" to applied.kind.wire, "cleared" to same)
        if (same) store.savePending(null)
    }

    /** Estimated wall-clock time at which [pending] completes, for display only. */
    fun deadlineMs(pending: Pending): Long = clock.wallMs() + pending.countdown.remainingMs

    companion object {
        private const val PARTNER_RE_PAIR_MIN_MS = 72L * 60 * 60 * 1000

        /**
         * Delay before a re-pair in partner mode (docs/src/design/authorisation.md): the longer
         * of the tier and 72 hours. In solo mode a re-pair is immediate.
         */
        fun partnerRePairDelayMs(tier: DelayTier): Long = maxOf(tier.millis, PARTNER_RE_PAIR_MIN_MS)
    }
}
