package org.quitlock.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** [Services]: blocking a service in one step (docs/src/guide/content-in-apps.md). */
class ServicesTest {
    private fun parsed(json: Json.Obj) = assertNotNull(Config.parse(json))

    @Test
    fun blockingAddsTheAppAndItsSites() {
        for (service in Services.KNOWN) {
            assertFalse(Services.isBlocked(Config.DEFAULT, service), service.name)
            val blocked = parsed(Services.block(Config.DEFAULT.toJson(), service))
            assertEquals(service.packages, blocked.appBlocklist, service.name)
            assertEquals(service.sites, blocked.urlBlocklist, service.name)
            assertTrue(Services.isBlocked(blocked, service), service.name)
        }
    }

    /** It applies at once on an armed phone, so it must never count as loosening. */
    @Test
    fun blockingOnlyEverTightens() {
        val everySite = Services.KNOWN.flatMap { it.sites }.toSet()
        val everyApp = Services.KNOWN.flatMap { it.packages }.toSet()
        val starts = listOf(
            Config.DEFAULT,
            Config.DEFAULT.copy(urlAllowlist = everySite, appAllowlist = everyApp),
            Config.DEFAULT.copy(appBlocklist = setOf("com.example.app"), urlBlocklist = setOf("example.com")),
        )
        for (start in starts) for (service in Services.KNOWN) {
            val blocked = parsed(Services.block(start.toJson(), service))
            assertTrue(Config.isTightening(start, blocked), service.name)
            assertTrue(Services.isBlocked(blocked, service), service.name)
        }
    }

    /** Chrome lets an allowed site win over the same site blocked, so half a block is not one. */
    @Test
    fun theServicesOwnSitesLeaveTheAllowlist() {
        val reddit = Services.KNOWN.single { it.name == "Reddit" }
        val start = Config.DEFAULT.copy(
            appBlocklist = reddit.packages, urlBlocklist = reddit.sites,
            urlAllowlist = setOf("reddit.com", "old.reddit.com", "example.com"),
        )
        assertFalse(Services.isBlocked(start, reddit))
        assertEquals(setOf("old.reddit.com", "example.com"), parsed(Services.block(start.toJson(), reddit)).urlAllowlist)
    }

    @Test
    fun blockingTwiceChangesNothingAndUnknownKeysStay() {
        val chrome = Config.DEFAULT.toJson()["chrome"] as Json.Obj
        val start = Json.Obj(
            Config.DEFAULT.toJson().fields + ("future" to Json.Num(1)) +
                ("chrome" to Json.Obj(chrome.fields + ("later" to Json.Bool(true))))
        )
        val service = Services.KNOWN.first()
        val once = Services.block(start, service)
        assertEquals(once, Services.block(once, service))
        assertEquals(Json.Num(1), once["future"])
        assertEquals(Json.Bool(true), (once["chrome"] as Json.Obj)["later"])
    }

    /** An essential app is never suspended, and a blocked browser or store could leave the phone without one. */
    @Test
    fun noServiceIsAnAppThePhoneNeeds() {
        val packages = Services.KNOWN.flatMap { it.packages }
        assertEquals(packages.size, packages.toSet().size)
        val needed = AppRules.ESSENTIAL + Essentials.KNOWN.keys + Stores.KNOWN.keys +
            Browsers.KNOWN.map { it.pkg } + Config.DEFAULT.trustedInstallers + "org.quitlock"
        assertEquals(emptySet(), packages.toSet() intersect needed)
    }
}
