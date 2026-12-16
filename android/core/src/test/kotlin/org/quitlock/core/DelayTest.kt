package org.quitlock.core

import dev.t342.tracemark.Level
import dev.t342.tracemark.assertLogged
import dev.t342.tracemark.captureLogs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The clock rules of docs/src/design/delays.md, driven with a fake clock. */
class DelayTest {
    private class FakeClock(var wall: Long = 1_800_000_000_000, var elapsed: Long = 50_000, var boot: Long = 7) : Clock {
        override fun wallMs() = wall
        override fun elapsedMs() = elapsed
        override fun bootCount() = boot

        /** Ordinary passing of time: both clocks move together. */
        fun pass(ms: Long) {
            wall += ms
            elapsed += ms
        }

        /** Power off for [offMs], then boot: the monotonic clock restarts. */
        fun reboot(offMs: Long, upMs: Long = 20_000) {
            wall += offMs + upMs
            elapsed = upMs
            boot++
        }
    }

    private class Store(var value: Pending? = null) : PendingStore {
        var saves = 0
        override fun loadPending() = value
        override fun savePending(pending: Pending?) {
            value = pending
            saves++
        }
    }

    private val clock = FakeClock()
    private val store = Store()
    private val engine = DelayEngine(store, clock)
    private val nothing = Json.Obj(emptyMap())
    private val hour = 60L * 60 * 1000

    private fun remaining() = engine.current()!!.countdown.remainingMs

    @Test
    fun timeWithinOneBootCountsDown() {
        engine.start(PendingKind.EXIT, nothing, 3 * hour)
        assertEquals(3 * hour, remaining())
        clock.pass(hour)
        assertEquals(2 * hour, remaining())
        clock.pass(2 * hour - 1)
        assertEquals(1, remaining())
        assertNull(engine.due())
        clock.pass(1)
        assertNotNull(engine.due())
        clock.pass(10 * hour)
        assertEquals(0, remaining())
    }

    @Test
    fun movingTheWallClockForwardWithinABootEarnsNothing() {
        engine.start(PendingKind.EXIT, nothing, 3 * hour)
        clock.wall += 100 * hour
        assertEquals(3 * hour, remaining())
        assertNull(engine.due())
        // And the jump is not banked for later either, even across a reboot,
        // because the check above saved a checkpoint at the new wall time.
        clock.reboot(offMs = 0, upMs = 1_000)
        assertEquals(3 * hour - 1_000, remaining())
    }

    @Test
    fun aWallClockJumpNothingCheckpointsIsCreditedAtTheNextReboot() {
        // Why the app saves a checkpoint the moment the clock is set
        // (ClockReceiver): with no look at the countdown between a jump and a
        // reboot, the jump counts as time spent powered off.
        engine.start(PendingKind.EXIT, nothing, 12 * hour)
        clock.wall += 10 * hour
        clock.reboot(offMs = 0, upMs = 0)
        assertEquals(2 * hour, remaining())
    }

    @Test
    fun movingTheWallClockBackLosesNothingAndGainsNothing() {
        engine.start(PendingKind.EXIT, nothing, 3 * hour)
        clock.pass(hour)
        assertEquals(2 * hour, remaining())
        clock.wall -= 50 * hour
        assertEquals(2 * hour, remaining())
        clock.pass(hour)
        assertEquals(hour, remaining())
    }

    @Test
    fun timeSpentPoweredOffIsCreditedFromTheWallClock() {
        engine.start(PendingKind.EXIT, nothing, 12 * hour)
        clock.pass(hour)
        assertEquals(11 * hour, remaining())
        clock.reboot(offMs = 4 * hour, upMs = 0)
        assertEquals(7 * hour, remaining())
        // After the reboot, the new boot's monotonic clock takes over.
        clock.pass(hour)
        assertEquals(6 * hour, remaining())
        clock.reboot(offMs = 100 * hour)
        assertNotNull(engine.due())
    }

    @Test
    fun aWallClockThatWentBackwardsAcrossARebootCreditsZero() {
        engine.start(PendingKind.EXIT, nothing, 12 * hour)
        clock.pass(hour)
        assertEquals(11 * hour, remaining())
        clock.wall -= 30 * hour
        clock.elapsed = 5_000
        clock.boot++
        assertEquals(11 * hour, remaining())
        clock.pass(hour)
        assertEquals(10 * hour, remaining())
    }

    @Test
    fun aRestartedMonotonicClockIsTreatedAsARebootEvenIfTheBootCountIsUnchanged() {
        engine.start(PendingKind.EXIT, nothing, 12 * hour)
        clock.pass(hour)
        assertEquals(11 * hour, remaining())
        // Monotonic clock restarted, boot counter (wrongly) the same, 2 hours of wall time gone.
        clock.elapsed = 10_000
        clock.wall += 2 * hour
        assertEquals(9 * hour, remaining())
    }

    @Test
    fun timeBeforeTheLastCheckpointIsNotLostAtReboot() {
        engine.start(PendingKind.EXIT, nothing, 12 * hour)
        // Three hours pass with nothing looking at the countdown, then a reboot.
        clock.pass(3 * hour)
        clock.reboot(offMs = hour, upMs = 0)
        assertEquals(8 * hour, remaining())
    }

    @Test
    fun onlyOneActionAtATime() {
        assertNotNull(engine.start(PendingKind.CONFIG, nothing, hour))
        assertNull(engine.start(PendingKind.EXIT, nothing, hour))
        assertEquals(PendingKind.CONFIG, engine.current()?.kind)
        assertTrue(engine.cancel())
        assertNull(engine.current())
        assertFalse(engine.cancel())
        assertNotNull(engine.start(PendingKind.EXIT, nothing, hour))
    }

    @Test
    fun aDueActionStaysUntilCompleted() {
        val started = engine.start(PendingKind.EXIT, nothing, hour)!!
        clock.pass(hour)
        val due = engine.due()!!
        assertEquals(started.kind, due.kind)
        // Still there if applying it is interrupted.
        assertNotNull(engine.due())
        engine.complete(due)
        assertNull(engine.current())
        // Completing something that is no longer the stored action does nothing.
        engine.start(PendingKind.CONFIG, nothing, hour)
        engine.complete(due)
        assertNotNull(engine.current())
    }

    @Test
    fun deadlineIsNowPlusWhatRemains() {
        val pending = engine.start(PendingKind.EXIT, nothing, 3 * hour)!!
        assertEquals(clock.wall + 3 * hour, engine.deadlineMs(pending))
        clock.pass(hour)
        assertEquals(clock.wall + 2 * hour, engine.deadlineMs(engine.current()!!))
    }

    @Test
    fun lookingSavesACheckpointOnlyWhenSomethingMoved() {
        engine.start(PendingKind.EXIT, nothing, hour)
        val before = store.saves
        engine.current()
        assertEquals(before, store.saves)
        clock.pass(1)
        engine.current()
        assertEquals(before + 1, store.saves)
    }

    @Test
    fun theDeveloperLogFollowsACountdownAcrossAReboot() {
        val engine = DelayEngine(Store(), clock)
        val records = captureLogs {
            engine.start(PendingKind.EXIT, Json.Obj(emptyMap()), 60 * 60_000L)
            clock.reboot(offMs = 10 * 60_000)
            engine.current()
            engine.cancel()
        }
        assertEquals(
            listOf("countdown started", "countdown carried across a reboot (wall-clock credit)", "countdown cancelled"),
            records.map { it.message },
        )
        records.assertLogged(Level.Info, "carried across a reboot", "boot_now" to 8L)
    }
}
