package dev.t342.quitlock.core

import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class HostnamesTest {
    @Test
    fun acceptsOrdinaryHostNames() {
        for (host in listOf(Defaults.DNS_HOST, "dns.example", "a-b.c1.example.org", "x.y")) {
            assertTrue(Hostnames.isValid(host), host)
        }
    }

    @Test
    fun rejectsEverythingElse() {
        val bad = listOf(
            "", "localhost", "1.1.1.1", "example..org", ".example.org", "example.org.",
            "-a.example", "a-.example", "exa mple.org", "example.org/path", "https://example.org",
            "a_b.example", "example.org:853", "a".repeat(64) + ".example", "é.example",
            (List(64) { "abc" }.joinToString(".")),
        )
        for (host in bad) assertFalse(Hostnames.isValid(host), host)
    }
}
