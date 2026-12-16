package org.quitlock.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class VersionChangeTest {
    @Test
    fun theFirstStartAndAnUnchangedVersionRecordNothing() {
        assertNull(VersionChange.step(before = null, now = 3, expected = null))
        assertNull(VersionChange.step(before = 3, now = 3, expected = null))
        assertNull(VersionChange.step(before = 3, now = 3, expected = 3))
    }

    @Test
    fun anExpectedVersionWasInstalledByQuitLock() {
        assertEquals(VersionChange.INSTALLED, VersionChange.step(before = 3, now = 4, expected = 4))
    }

    @Test
    fun anyOtherNewVersionCameFromOutside() {
        // adb install -r, with nothing noted.
        assertEquals(VersionChange.OUTSIDE, VersionChange.step(before = 3, now = 4, expected = null))
        // QuitLock was installing 5, and 4 arrived another way.
        assertEquals(VersionChange.OUTSIDE, VersionChange.step(before = 3, now = 4, expected = 5))
        // A downgrade is never QuitLock's: it refuses older versions.
        assertEquals(VersionChange.OUTSIDE, VersionChange.step(before = 4, now = 3, expected = null))
    }

    @Test
    fun aNotedVersionIsUsedOnceAndAPendingOneIsKept() {
        assertTrue(VersionChange.consumed(before = 3, now = 4, expected = 4))
        assertTrue(VersionChange.consumed(before = 3, now = 4, expected = 5))
        assertTrue(VersionChange.consumed(before = 3, now = 3, expected = 3))
        // Written for 4, not yet committed when the process restarted.
        assertFalse(VersionChange.consumed(before = 3, now = 3, expected = 4))
        assertFalse(VersionChange.consumed(before = 3, now = 4, expected = null))
    }
}
