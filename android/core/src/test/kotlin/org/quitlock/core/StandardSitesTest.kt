package org.quitlock.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** QuitLock's own list of blocked sites (docs/src/guide/browsers.md, "Sites QuitLock blocks"). */
class StandardSitesTest {
    private val all = StandardSites.SEARCH_ENGINES + StandardSites.PAGE_COPIES
    private val base = Config.DEFAULT

    /** Whether Chromium's filter [entry] matches [url]: the host or a subdomain of it, and the start of the path. */
    private fun covers(entry: String, url: String): Boolean {
        val (host, path) = entry.substringBefore('/') to entry.substringAfter('/', "")
        val (urlHost, urlPath) = url.substringBefore('/') to url.substringAfter('/', "")
        return (urlHost == host || urlHost.endsWith(".$host")) && urlPath.startsWith(path)
    }

    @Test
    fun everyEntryIsAHostOrTheStartOfAPath() {
        for (entry in all) {
            assertTrue(Hostnames.isValid(entry.substringBefore('/')), entry)
            assertTrue(Regex("[a-z0-9.-]+(/[a-z]+)?").matches(entry), entry)
            // A second entry for the same pages would have to be allowed separately.
            assertFalse(all.any { it != entry && covers(it, entry) }, "$entry is covered by another entry")
        }
    }

    @Test
    fun theEnginesTheFilterLocksStayOpen() {
        val open = listOf(
            "www.google.com/search", "google.com", "images.google.com", "www.bing.com/images", "bing.com",
            "duckduckgo.com", "www.duckduckgo.com", "yandex.com/search", "yandex.ru/images", "ya.ru/search",
            // Not search engines, though they share a name with one.
            "yandex.kz/maps", "archive.org/details", "translate.google.com", "mail.yahoo.com",
        )
        for (url in open) assertFalse(all.any { covers(it, url) }, url)
        assertTrue(all.any { covers(it, "www.search.brave.com/images") })
        assertTrue(all.any { covers(it, "uk.images.search.yahoo.com/search/images") })
        assertTrue(all.any { covers(it, "example-com.translate.goog/page") })
    }

    @Test
    fun searchEnginesFollowSafeSearchAndPageCopiesDoNot() {
        assertEquals(all, StandardSites.blocked(base))
        assertEquals(StandardSites.PAGE_COPIES, StandardSites.blocked(base.copy(forceSafeSearch = false)))
    }

    @Test
    fun anAllowedSiteIsLeftOutAndNoOther() {
        val config = base.copy(urlAllowlist = setOf("startpage.com", "web.archive.org", "yandex.kz", "good.example"))
        // Allowing all of a site does not allow the part of it on the list, as in Chrome.
        assertEquals(all - "startpage.com" - "web.archive.org", StandardSites.blocked(config))
    }

    @Test
    fun aFullListOfTheUsersOwnPushesNothingOut() {
        val mine = (1..Config.MAX_LIST).map { "0site$it.example" }.toSet()
        val list = StandardSites.forBrowsers(base.copy(urlBlocklist = mine))
        // They sort before QuitLock's own, and still come after them.
        assertEquals(all, list.take(all.size).toSet())
        assertEquals(all + mine, list.toSet())
        assertTrue(list.size <= CHROMIUM_READS, "${list.size} entries, and Chromium reads $CHROMIUM_READS")
    }

    @Test
    fun aSiteOnBothListsIsNamedOnce() {
        val list = StandardSites.forBrowsers(base.copy(urlBlocklist = setOf("qwant.com", "bad.example")))
        assertEquals(list.toSet().size, list.size)
        assertEquals("bad.example", list.last())
        // Blocked by the user and allowed at once: Chrome decides, as for any other site.
        val both = base.copy(urlBlocklist = setOf("qwant.com"), urlAllowlist = setOf("qwant.com"))
        assertEquals("qwant.com", StandardSites.forBrowsers(both).last())
    }

    /** What the classifier lets through at once can never open a site this list blocks. */
    @Test
    fun aTighteningChangeNeverUnblocksASite() {
        val configs = listOf(true, false).flatMap { safe ->
            listOf(emptySet(), setOf("startpage.com"), setOf("startpage.com", "archive.ph")).flatMap { allowed ->
                listOf(emptySet(), setOf("bad.example")).map { mine ->
                    base.copy(forceSafeSearch = safe, urlAllowlist = allowed, urlBlocklist = mine)
                }
            }
        }
        for (from in configs) for (to in configs) {
            val lost = StandardSites.forBrowsers(from).toSet() - StandardSites.forBrowsers(to).toSet()
            if (Config.isTightening(from, to)) assertEquals(emptySet(), lost)
        }
        // And opening one is loosening, so it waits out the delay.
        assertFalse(Config.isTightening(base, base.copy(urlAllowlist = setOf("startpage.com"))))
        assertFalse(Config.isTightening(base, base.copy(forceSafeSearch = false)))
    }

    private companion object {
        /** kMaxUrlFiltersPerPolicy (docs/src/dev/platform-facts.md, item 48). */
        const val CHROMIUM_READS = 1500
    }
}
