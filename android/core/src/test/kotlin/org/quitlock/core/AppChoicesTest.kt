package org.quitlock.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.quitlock.core.AppRules.PackageFacts
import org.quitlock.core.AppRules.Reason

/** [AppChoices]: what choosing an app does to the config (docs/src/guide/phone-app.md, "Choosing apps"). */
class AppChoicesTest {
    private val app = "com.example.app"
    private val current = Config.DEFAULT.toJson()

    private fun parsed(json: Json.Obj) = assertNotNull(Config.parse(json))

    private fun reason(facts: PackageFacts?, name: String = app, browser: Boolean = false, vpn: Boolean = false): (Config) -> Reason? =
        { AppRules.reason(name, facts, it, self = "org.quitlock", managed = setOf("com.android.chrome"), foundBrowser = browser, vpn = vpn) }

    private val fromAnywhere = PackageFacts(installer = null, duringSession = false, browser = false)

    /** Whatever keeps an app from running, allowing it must let it run, and must count as loosening. */
    @Test
    fun allowingAnAppLetsItRun() {
        val standard = StandardBlocklist.PACKAGES.first()
        val blocked = Config.DEFAULT.copy(appBlocklist = setOf(app))
        val cases = listOf(
            Triple("blocked", blocked, app to reason(null)),
            Triple("a browser", Config.DEFAULT, app to reason(null, browser = true)),
            Triple("a blocked browser", blocked, app to reason(null, browser = true)),
            Triple("from an unknown source", Config.DEFAULT, app to reason(fromAnywhere)),
            Triple("blocked, and from an unknown source", blocked, app to reason(fromAnywhere)),
            Triple("a browser from an unknown source", Config.DEFAULT, app to reason(fromAnywhere.copy(browser = true))),
            Triple("needs approval", Config.DEFAULT.copy(installPolicy = InstallPolicy.APPROVAL_REQUIRED), app to reason(fromAnywhere)),
            Triple("with a VPN", Config.DEFAULT, app to reason(null, vpn = true)),
            Triple("with a VPN, from an unknown source", Config.DEFAULT, app to reason(fromAnywhere, vpn = true)),
            Triple("a browser with a VPN", Config.DEFAULT, app to reason(null, browser = true, vpn = true)),
            Triple("on the standard blocklist", Config.DEFAULT, standard to reason(null, standard)),
        )
        for ((what, config, about) in cases) {
            val (name, reason) = about
            assertNotNull(reason(config), what)
            val allowed = parsed(AppChoices.allow(config.toJson(), name, AppChoices.needs(name, config, reason)))
            assertNull(reason(allowed), what)
            assertFalse(Config.isTightening(config, allowed), what)
        }
    }

    /** Only the lists an app needs: each entry is one more thing the phone lets through. */
    @Test
    fun anAppGoesOnNoListItDoesNotNeed() {
        assertEquals(emptySet(), AppChoices.needs(app, Config.DEFAULT.copy(appBlocklist = setOf(app)), reason(null)))
        assertEquals(setOf(AppList.BROWSERS), AppChoices.needs(app, Config.DEFAULT, reason(null, browser = true)))
        assertEquals(setOf(AppList.ALLOWED), AppChoices.needs(app, Config.DEFAULT, reason(fromAnywhere)))
        assertEquals(setOf(AppList.ALLOWED), AppChoices.needs(app, Config.DEFAULT, reason(fromAnywhere, vpn = true)))
        assertEquals(setOf(AppList.BROWSERS), AppChoices.needs(app, Config.DEFAULT, reason(null, browser = true, vpn = true)))
        assertEquals(AppList.entries.toSet(), AppChoices.needs(app, Config.DEFAULT, reason(fromAnywhere.copy(browser = true))))
    }

    /** It applies at once on an armed phone, so it must never count as loosening. */
    @Test
    fun blockingOnlyEverTightens() {
        for (start in listOf(Config.DEFAULT, Config.DEFAULT.copy(appAllowlist = setOf(app), browserAllowlist = setOf(app)))) {
            val blocked = parsed(AppChoices.block(start.toJson(), app))
            assertTrue(Config.isTightening(start, blocked))
            assertEquals(Reason.BLOCKLIST, reason(fromAnywhere)(blocked))
        }
    }

    @Test
    fun aChoiceTakenBackLeavesTheDraftAsItWas() {
        val starts = listOf(
            Config.DEFAULT,
            Config.DEFAULT.copy(appBlocklist = setOf(app, "com.example.other")),
            Config.DEFAULT.copy(appAllowlist = setOf(app), browserAllowlist = setOf(app)),
        ).map { it.toJson() }
        for (start in starts) {
            val chosen = listOf(AppChoices.block(start, app), AppChoices.allow(start, app, AppList.entries.toSet()), start)
            for (draft in chosen) assertEquals(start, AppChoices.undo(draft, start, app))
        }
        // The other changes in the draft stay.
        val draft = AppChoices.block(ConfigEdit.set(current, "delay", "tier", Json.Str("short")), app)
        assertEquals(setOf(Setting.DELAY_TIER), ConfigDiff.of(Config.DEFAULT, parsed(AppChoices.undo(draft, current, app))).map { it.setting }.toSet())
    }

    @Test
    fun aChoiceIsReadBackFromTheDraft() {
        val blocked = Config.DEFAULT.copy(appBlocklist = setOf(app)).toJson()
        assertFalse(AppChoices.blocks(current, current, app) || AppChoices.allows(current, current, app))
        assertTrue(AppChoices.blocks(AppChoices.block(current, app), current, app))
        assertFalse(AppChoices.allows(AppChoices.block(current, app), current, app))
        assertTrue(AppChoices.allows(AppChoices.allow(blocked, app, emptySet()), blocked, app))
        for (list in AppList.entries) assertTrue(AppChoices.allows(AppChoices.allow(current, app, setOf(list)), current, app))
        // Blocked again after being allowed: nothing is allowed.
        assertFalse(AppChoices.allows(AppChoices.block(AppChoices.allow(current, app, setOf(AppList.ALLOWED)), app), current, app))
    }

    @Test
    fun keysThisVersionDoesNotKnowStay() {
        val start = Json.Obj(current.fields + ("future" to Json.Num(1)))
        assertEquals(Json.Num(1), AppChoices.allow(AppChoices.block(start, app), app, AppList.entries.toSet())["future"])
        assertNull(ConfigEdit.set(ConfigEdit.set(start, "dns", "fallback_host", Json.Str("a.example")), "dns", "fallback_host", null)
            .let { it["dns"] as Json.Obj }["fallback_host"])
    }

    /** A title is what the app calls itself: it must not break the line it is on, or turn the words around it. */
    @Test
    fun titlesAreMadeSafeToShow() {
        assertEquals("Reddit", AppChoices.cleanTitle(" Reddit\n"))
        assertEquals("One two", AppChoices.cleanTitle("One\n\t two"))
        assertEquals("evil", AppChoices.cleanTitle("\u202Eev\u200Bil\u2069"))
        assertNull(AppChoices.cleanTitle("\u200B\u00A0 "))
        assertEquals("日本語 🔒", AppChoices.cleanTitle("日本語 🔒"))
        val long = AppChoices.cleanTitle("a".repeat(500))!!
        assertEquals(AppChoices.MAX_TITLE, long.length)
        assertTrue(long.endsWith("…"))
        // Cut in the middle of an emoji, it would show a broken character.
        val emoji = AppChoices.cleanTitle("a".repeat(AppChoices.MAX_TITLE - 2) + "🔒🔒🔒")!!
        assertFalse(emoji.any(Char::isSurrogate), emoji)
    }
}
