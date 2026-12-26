package org.quitlock.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** When the countdown notification is posted again, and that it never stands in a countdown's way. */
class CountdownNoticeTest {
    private val hour = 60L * 60 * 1000
    private val now = 1_800_000_000_000
    private val nothing = Json.Obj(emptyMap())

    private fun pending(kind: PendingKind = PendingKind.EXIT, remainingMs: Long = 3 * hour, data: Json.Obj = nothing) =
        Pending(kind, data, 3 * hour, Countdown(remainingMs, now, 50_000, 7))

    @Test
    fun theNoticeEndsWhereTheCountdownDoes() {
        val notice = CountdownNotice.of(pending(remainingMs = 2 * hour), now)!!
        assertEquals(now + 2 * hour, notice.deadlineMs)
        assertEquals(2 * hour, notice.remainingMs)
        assertEquals(PendingKind.EXIT, notice.kind)
    }

    @Test
    fun nothingIsShownWithoutACountdownOrOnceItIsDone() {
        assertNull(CountdownNotice.of(null, now))
        assertNull(CountdownNotice.of(pending(remainingMs = 0), now))
    }

    @Test
    fun aCheckpointDoesNotPostAgainButAClockChangeDoes() {
        val posted = CountdownNotice.of(pending(), now)
        // A second later, a second less: the same deadline.
        assertFalse(CountdownNotice.changed(posted, CountdownNotice.of(pending(remainingMs = 3 * hour - 1000), now + 1000)))
        // Rounding of under a minute.
        assertFalse(CountdownNotice.changed(posted, CountdownNotice.of(pending(), now + CountdownNotice.DRIFT_MS)))
        // The clock was set an hour on: the estimated end moves with it.
        assertTrue(CountdownNotice.changed(posted, CountdownNotice.of(pending(), now + hour)))
    }

    @Test
    fun anotherActionStartingOrEndingPostsAgain() {
        val posted = CountdownNotice.of(pending(), now)
        assertTrue(CountdownNotice.changed(posted, null))
        assertTrue(CountdownNotice.changed(null, posted))
        assertFalse(CountdownNotice.changed(null, null))
        assertTrue(CountdownNotice.changed(posted, CountdownNotice.of(pending(PendingKind.UPDATE), now)))
        val other = Json.Obj(mapOf("version" to Json.Str("1.0.1")))
        assertTrue(CountdownNotice.changed(posted, CountdownNotice.of(pending(data = other), now)))
    }

    private class Store(var value: Pending? = null) : PendingStore {
        override fun loadPending() = value
        override fun savePending(pending: Pending?) {
            value = pending
        }
    }

    private class FixedClock : Clock {
        override fun wallMs() = 1_800_000_000_000
        override fun elapsedMs() = 50_000L
        override fun bootCount() = 7L
    }

    @Test
    fun theWatcherSeesEverySave() {
        val seen = mutableListOf<PendingKind?>()
        val engine = DelayEngine(WatchedPendingStore(Store()) { seen += it?.kind }, FixedClock())
        engine.start(PendingKind.EXIT, nothing, hour)
        engine.cancel()
        assertEquals(listOf(PendingKind.EXIT, null), seen)
    }

    @Test
    fun aFailingNotificationNeverStopsACountdownOrItsCancel() {
        val store = Store()
        val engine = DelayEngine(WatchedPendingStore(store) { throw IllegalStateException("no notifications here") }, FixedClock())
        engine.start(PendingKind.EXIT, nothing, hour)
        assertEquals(PendingKind.EXIT, store.value?.kind)
        assertTrue(engine.cancel())
        assertNull(store.value)
    }
}
