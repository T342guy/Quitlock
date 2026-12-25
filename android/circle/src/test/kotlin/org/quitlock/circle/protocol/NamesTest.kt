package org.quitlock.circle.protocol

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

class NamesTest {
    @Test
    fun namesAreTidied() {
        assertEquals("Dana Lee", Names.nickname("  Dana \n Lee "))
        assertEquals("Zoë", Names.nickname("Zoe\u0308"))
        assertNotNull(Names.nickname("明子"))
    }

    @Test
    fun namesThatCouldMisleadAreRefused() {
        assertNull(Names.nickname(""))
        assertNull(Names.nickname("   "))
        assertNull(Names.nickname("..."))
        assertNull(Names.nickname("x".repeat(33)))
        assertNull(Names.nickname("Dana\u202Enimda"), "text direction override")
        assertNull(Names.nickname("Da\u200Bna"), "zero-width space")
        assertNull(Names.title("x".repeat(41)))
    }

    @Test
    fun textFromAServerIsCleanedNotRefused() {
        assertEquals("Please gnp.exe", Names.shown("Please \u202Egnp.exe\u2069", 100), "text direction")
        assertEquals("one two", Names.shown("  one\u2028 two ", 100))
        assertEquals("ab", Names.shown("a\u200Bbcd", 2))
        assertEquals("\uD83D\uDE00", Names.shown("\uD83D\uDE00\uD83D\uDE00", 1), "never half a character")
        assertEquals("", Names.shown("\u200B", 10))
    }

    @Test
    fun namesPeopleReadAsOneAreOne() {
        assertEquals(Names.key("Dana"), Names.key("dana"))
        assertEquals(Names.key("Dana Lee"), Names.key("danalee"))
        assertEquals(Names.key("Dana"), Names.key("\uFF24ana"), "full-width letter")
    }

    @Test
    fun theRealRoleAlwaysShows() {
        assertEquals("Dana · Youth pastor (Leader)", Names.full("Dana", "Youth pastor", GroupRole.LEADER))
        assertEquals("Dana · Leader", Names.full("Dana", "leader", GroupRole.LEADER))
        assertEquals("Dana · Admin (Leader)", Names.full("Dana", "Admin", GroupRole.LEADER))
    }
}
