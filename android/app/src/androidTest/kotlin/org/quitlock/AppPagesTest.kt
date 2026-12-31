package org.quitlock

import android.webkit.WebView
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.Config
import org.quitlock.core.Enrolment
import org.quitlock.core.StandardSites

/**
 * QuitLock's own blocked sites in pages other apps show
 * (docs/src/design/enforcement.md, "Pages inside other apps"). The test app
 * "pages" shows one; "plain" cannot use the network.
 */
@RunWith(AndroidJUnit4::class)
class AppPagesTest {
    private lateinit var enforcer: Enforcer

    private val everySite = (StandardSites.SEARCH_ENGINES + StandardSites.PAGE_COPIES).sorted()

    /** The blocklist an app was given, or null when it has no configuration at all. */
    private fun given(pkg: String): List<String>? {
        val restrictions = Device.dpm.getApplicationRestrictions(Device.admin, pkg)
        if (restrictions.isEmpty) return null
        assertEquals("only the blocklist is given to $pkg", setOf(AppPagePolicy.BLOCKLIST), restrictions.keySet())
        return restrictions.getStringArray(AppPagePolicy.BLOCKLIST)!!.toList()
    }

    private fun install(app: String) {
        val out = Device.shell("pm install -t /data/local/tmp/quitlock-testapps/$app.apk")
        check("Success" in out) { "installing $app: $out" }
    }

    private fun useConfig(config: Config) {
        enforcer.store.save(enforcer.store.load().copy(config = config.toJson()))
        enforcer.applyConfigChange()
    }

    private fun arm(config: Config = Config.DEFAULT) {
        enforcer.store.save(Enrolment(config = config.toJson()))
        assertEquals(Enforcer.Result.Ok, Device.arm(enforcer))
    }

    @Before
    fun setUp() {
        Device.resetToUnarmed()
        uninstallAll()
        enforcer = Enforcer(Device.context)
    }

    @After
    fun tearDown() {
        uninstallAll()
        if (Device.isOwner) Device.resetToUnarmed()
    }

    private fun uninstallAll() = listOf(PAGES, PLAIN).forEach { Device.shell("pm uninstall $it") }

    @Test
    fun otherAppsGetQuitLocksSitesAndNothingOfTheUsers() {
        install("pages")
        install("plain")
        assertNull("given before arming", given(PAGES))
        arm(Config.DEFAULT.copy(urlBlocklist = setOf("private.example"), urlAllowlist = setOf("startpage.com", "good.example")))

        // The one the user allows is left out, and nothing says so.
        assertEquals(everySite - "startpage.com", given(PAGES))
        assertNull("an app that cannot use the network", given(PLAIN))
        assertNull("QuitLock itself", given(Device.context.packageName))
        // Browsers keep the configuration of their own.
        assertFalse(Device.dpm.getApplicationRestrictions(Device.admin, Enforcer.CHROME).containsKey(AppPagePolicy.BLOCKLIST))
        assertEquals(emptyList<String>(), enforcer.selfCheck())

        // The search engines follow SafeSearch.
        useConfig(Config.DEFAULT.copy(forceSafeSearch = false))
        assertEquals(StandardSites.PAGE_COPIES.sorted(), given(PAGES))
    }

    @Test
    fun anAppInstalledLaterGetsTheListAndLosesItWhenGone() {
        arm()
        install("pages")
        // New is not a problem to report; that it came from the shell is another rule's business.
        val problems = enforcer.selfCheck()
        assertTrue(problems.toString(), problems.none { "Search engines" in it })
        assertEquals(everySite, given(PAGES))

        Device.shell("pm uninstall $PAGES")
        assertTrue(PAGES in enforcer.store.pageListApps)
        enforcer.selfCheck()
        assertNull("Android keeps it unless QuitLock takes it back", given(PAGES))
        assertFalse(PAGES in enforcer.store.pageListApps)
    }

    /** Teardown is complete: also for an app uninstalled since the last check. */
    @Test
    fun aReleaseTakesTheListFromEveryApp() {
        install("pages")
        arm()
        val apps = enforcer.store.pageListApps
        assertTrue(PAGES in apps && apps.size > 1)
        Device.shell("pm uninstall $PAGES")
        assertEquals("Android dropped it by itself", everySite, given(PAGES))

        enforcer.store.armed = false
        assertEquals(Enforcer.Result.Ok, enforcer.releaseKeepingSetup())
        assertEquals(emptyList<String>(), apps.filter { given(it) != null })
        assertEquals(emptySet<String>(), enforcer.store.pageListApps)
    }

    /** What it is for: the page itself is refused. */
    @Test
    fun aBlockedSiteDoesNotOpenInsideAnApp() {
        val version = WebView.getCurrentWebViewPackage()?.versionName.orEmpty()
        assumeTrue("WebView $version is from before the setting (platform facts, item 49)", (version.substringBefore('.').toIntOrNull() ?: 0) >= 86)
        install("pages")
        arm()
        assertTrue(outcome("https://search.brave.com/images?q=a").contains(REFUSED))
        assertTrue(outcome("https://example-com.translate.goog/").contains(REFUSED))
        // Any other site is left to the DNS filter: this one does not exist.
        assertFalse(outcome("https://other.invalid/").contains(REFUSED))
    }

    /** Open [url] in the test app and wait for what it logs about it. */
    private fun outcome(url: String): String {
        Device.shell("am start -n $PAGES/.Main --es url $url")
        val until = System.currentTimeMillis() + 30_000
        while (System.currentTimeMillis() < until) {
            Device.shell("logcat -d -s QuitLockPages:I").lines().firstOrNull { url in it }?.let { return it }
            Thread.sleep(250)
        }
        error("the test app said nothing about $url")
    }

    private companion object {
        const val PAGES = "org.quitlock.testapp.pages"
        const val PLAIN = "org.quitlock.testapp.plain"
        const val REFUSED = "ERR_BLOCKED_BY_ADMINISTRATOR"
    }
}
