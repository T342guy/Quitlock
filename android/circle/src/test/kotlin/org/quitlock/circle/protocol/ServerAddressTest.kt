package org.quitlock.circle.protocol

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class ServerAddressTest {
    @Test
    fun whatPeopleTypeIsUnderstood() {
        val expected = ServerAddress("https://quitting.group.com", "quitting.group.com")
        for (typed in listOf("quitting.group.com", " Quitting.Group.com/ ", "https://quitting.group.com", "https://quitting.group.com:443")) {
            assertEquals(expected, ServerAddress.parse(typed), typed)
        }
        assertEquals("group.example:8443", ServerAddress.parse("group.example:8443")?.name)
        assertEquals(ServerAddress("http://localhost:8080", "localhost:8080"), ServerAddress.parse("http://localhost:8080"))
    }

    @Test
    fun anythingElseIsRefused() {
        for (typed in listOf("", "http://quitting.group.com", "ftp://group.com", "https://a@group.com", "group.com/path", "group.com?x=1", "two words")) {
            assertNull(ServerAddress.parse(typed), typed)
        }
    }
}
