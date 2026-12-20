package org.quitlock.core

import kotlin.test.Test
import kotlin.test.assertEquals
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

    /** The same answers as the desktop library's `provider` (config_tests.rs). */
    @Test
    fun providerIsTheRegisteredDomain() {
        val cases = mapOf(
            "family.cloudflare-dns.com" to "cloudflare-dns.com",
            "one.one.one.one" to "cloudflare-dns.com",
            "Adult-Filter-DNS.CleanBrowsing.org" to "cleanbrowsing.org",
            "cleanbrowsing.org" to "cleanbrowsing.org",
            "dns.example.co.uk" to "example.co.uk",
            "dns.example.com.au" to "example.com.au",
            "example.co.uk" to "example.co.uk",
            "dns.example.de" to "example.de",
            "a.b.example.museum" to "example.museum",
        )
        for ((host, expected) in cases) assertEquals(expected, Hostnames.provider(host), host)
        assertTrue(Hostnames.sameProvider("family-filter-dns.cleanbrowsing.org", "adult-filter-dns.cleanbrowsing.org"))
        assertFalse(Hostnames.sameProvider("family.cloudflare-dns.com", "adult-filter-dns.cleanbrowsing.org"))
    }
}
