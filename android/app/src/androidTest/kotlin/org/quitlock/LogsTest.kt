package org.quitlock

import androidx.test.ext.junit.runners.AndroidJUnit4
import dev.t342.tracemark.Tracemark
import dev.t342.tracemark.dump
import dev.t342.tracemark.dumps
import dev.t342.tracemark.logger
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/** What a saved app log holds, and that dumps cannot fill the phone (docs/src/dev/debugging.md, "Dumps"). */
@RunWith(AndroidJUnit4::class)
class LogsTest {
    private val trace = logger("LogsTest")

    @Before
    fun setUp() {
        if (Device.isOwner) Device.resetToUnarmed()
    }

    @Test
    fun aSavedLogSaysWhatStateQuitLockIsIn() {
        Core.get(Device.context).upkeep("LogsTest")
        val report = Logs.report()

        assertTrue(report.take(200), report.startsWith("Tracemark dump"))
        assertTrue(section(report, "state"), "after: upkeep, LogsTest" in section(report, "state"))
        assertTrue(section(report, "state"), "lifecycle: " in section(report, "state"))
        assertTrue(section(report, "metrics"), "upkeep.time_ms{count=" in section(report, "metrics"))
        assertTrue("no records in the dump", "LogsTest" in section(report, "recent records"))
    }

    @Test
    fun aSecretLoggedByMistakeIsNotWritten() {
        trace.info("a line that should not exist", "pin" to "246813", "Phrase" to "abandon ability")
        val records = section(Logs.report(), "recent records")

        assertTrue(records, "a line that should not exist" in records)
        assertFalse(records, "246813" in records)
        assertFalse(records, "abandon ability" in records)
    }

    @Test
    fun onlyTheNewestDumpsAreKept() {
        // One contained failure a minute writes a dump, so they are made here directly.
        repeat(7) { Tracemark.dump(reason = "LogsTest $it") }
        val kept = Tracemark.dumps()

        assertEquals(5, kept.size)
        assertTrue(kept.first().readText().take(400), "LogsTest 6" in kept.first().readText())
    }

    /** The part of a dump under the heading that starts with [title]. */
    private fun section(dump: String, title: String): String =
        dump.substringAfter("\n== $title", "").substringBefore("\n== ")
}
