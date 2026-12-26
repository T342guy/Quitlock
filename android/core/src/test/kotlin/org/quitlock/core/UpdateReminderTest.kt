package org.quitlock.core

import org.junit.jupiter.api.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The weekly reminder to look for an update goes by the calendar, and a wrong clock cannot silence it. */
class UpdateReminderTest {
    private val day = 24L * 60 * 60 * 1000
    private val now = 1_800_000_000_000L

    @Test
    fun itComesAWeekAfterTheLastEvent() {
        assertFalse(UpdateReminder.due(now, now))
        assertFalse(UpdateReminder.due(now, now - 7 * day + 1))
        assertTrue(UpdateReminder.due(now, now - 7 * day))
    }

    /** An update or an answer each start the week again; one that never happened does not count. */
    @Test
    fun theLatestEventCounts() {
        assertFalse(UpdateReminder.due(now, now - 90 * day, now - day))
        assertFalse(UpdateReminder.due(now, now - day, now - 90 * day))
        assertFalse(UpdateReminder.due(now, now - day, 0))
        assertTrue(UpdateReminder.due(now, now - 8 * day, 0))
    }

    @Test
    fun aTimeNotedWhileTheClockWasWrongIsNotCounted() {
        assertTrue(UpdateReminder.due(now, now + 400 * day))
        assertFalse(UpdateReminder.due(now, now + 400 * day, now - day))
        assertFalse(UpdateReminder.due(now, now + 60_000), "set right by a minute")
    }
}
