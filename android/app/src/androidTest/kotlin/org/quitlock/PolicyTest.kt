package org.quitlock

import android.net.ProxyInfo
import android.os.Bundle
import android.provider.Settings
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.Browsers
import org.quitlock.core.CanonicalJson
import org.quitlock.core.Config
import org.quitlock.core.Enrolment
import org.quitlock.core.Json
import org.quitlock.core.StandardSites

/** Restrictions, Chrome configuration and config changes (docs/src/design/enforcement.md). */
@RunWith(AndroidJUnit4::class)
class PolicyTest {
    private lateinit var enforcer: Enforcer

    /**
     * The system keeps "no managed profile" in force on any device that has
     * a device owner, armed or not, and does not let the owner lift it.
     */
    private val liftable = Enforcer.RESTRICTIONS - android.os.UserManager.DISALLOW_ADD_MANAGED_PROFILE

    private val chrome: Bundle get() = Device.dpm.getApplicationRestrictions(Device.admin, Enforcer.CHROME)

    private val blockedSites: List<String> get() = chrome.getStringArray("URLBlocklist")!!.toList()

    /** QuitLock's own blocked sites, as they are given to a browser. */
    private val searchAndCopies = (StandardSites.SEARCH_ENGINES + StandardSites.PAGE_COPIES).sorted()

    private fun config(urlBlocklist: String = "", safeSearch: Boolean = true): Json.Obj {
        val text = """{"apps":{"allowlist":[],"blocklist":[],"browser_allowlist":[],"install_policy":"trusted_installers",""" +
            """"trusted_installers":["com.android.vending"]},"chrome":{"disable_incognito":true,"force_safesearch":$safeSearch,""" +
            """"url_allowlist":["good.example"],"url_blocklist":[$urlBlocklist]},"delay":{"tier":"short"},""" +
            """"dns":{"provider_host":"family.cloudflare-dns.com"},"schema":1}"""
        return CanonicalJson.parse(text.toByteArray()) as Json.Obj
    }

    @Before
    fun setUp() {
        Device.resetToUnarmed()
        enforcer = Enforcer(Device.context)
    }

    @After
    fun tearDown() {
        if (Device.isOwner) Device.resetToUnarmed()
    }

    @Test
    fun nothingIsAppliedBeforeArming() {
        assertEquals(emptyList<String>(), liftable.filter(Device::restricted))
        assertTrue(chrome.isEmpty)
        assertFalse(Device.dpm.isUninstallBlocked(Device.admin, Device.context.packageName))
    }

    /** Android's own screens name QuitLock, armed or not (docs/src/design/enforcement.md, "What Android says"). */
    @Test
    fun androidIsGivenQuitLocksNameAndMessage() {
        Device.dpm.setOrganizationName(Device.admin, null)
        Device.dpm.setShortSupportMessage(Device.admin, null)
        assertEquals(null, organizationName())
        val core = Device.core()
        core.upkeep("test")
        assertEquals(null, core.enforcer.store.upkeepError)
        assertEquals("QuitLock", organizationName())
        assertEquals("QuitLock has blocked this action.", Device.dpm.getShortSupportMessage(Device.admin)?.toString())
    }

    /** From the shell: Android tells a device owner everything about itself but this (platform facts, item 35). */
    private fun organizationName(): String? =
        Device.shell("dumpsys device_policy").lines().map(String::trim)
            .firstOrNull { it.startsWith("organizationName=") }?.substringAfter('=')?.takeIf { it != "null" }

    @Test
    fun armAppliesEveryRestrictionAndChromePolicy() {
        assertEquals(Enforcer.Result.Ok, Device.arm(enforcer))

        assertEquals(emptyList<String>(), Enforcer.RESTRICTIONS.filterNot(Device::restricted))
        assertTrue(Device.dpm.isUninstallBlocked(Device.admin, Device.context.packageName))
        assertEquals(1, Settings.Global.getInt(Device.context.contentResolver, Settings.Global.AUTO_TIME))
        // Never set: they would block F-Droid and the file fallback.
        assertFalse(Device.restricted(android.os.UserManager.DISALLOW_INSTALL_UNKNOWN_SOURCES))
        assertFalse(Device.restricted(android.os.UserManager.DISALLOW_USB_FILE_TRANSFER))

        // Default config: incognito off, SafeSearch on, Chrome's own DoH off, no proxy.
        assertEquals(1, chrome.getInt("IncognitoModeAvailability", -1))
        assertTrue(chrome.getBoolean("ForceGoogleSafeSearch"))
        assertEquals("off", chrome.getString("DnsOverHttpsMode"))
        assertEquals("direct", chrome.getString("ProxyMode"))
        // QuitLock's own sites, and none of the user's.
        assertEquals(searchAndCopies, blockedSites)
        assertArrayEquals(emptyArray<String>(), chrome.getStringArray("URLAllowlist"))
        assertEquals(emptyList<String>(), enforcer.selfCheck())
    }

    /**
     * Every verified and candidate browser gets the same bundle, installed or
     * not, so one installed later has it before it first opens. Brave is not
     * installed on a test image.
     */
    @Test
    fun everyConfiguredBrowserGetsThePolicyInstalledOrNot() {
        assertEquals(Enforcer.Result.Ok, Device.arm(enforcer))
        assertTrue("com.brave.browser" in Browsers.configured)
        for (name in Browsers.configured) {
            val bundle = Device.dpm.getApplicationRestrictions(Device.admin, name)
            assertEquals(name, 1, bundle.getInt("IncognitoModeAvailability", -1))
            assertEquals(name, "off", bundle.getString("DnsOverHttpsMode"))
            assertEquals(name, "direct", bundle.getString("ProxyMode"))
        }
        // Unsupported browsers get nothing: they would ignore it anyway.
        assertTrue(Device.dpm.getApplicationRestrictions(Device.admin, "com.sec.android.app.sbrowser").isEmpty)
    }

    @Test
    fun armUsesTheEnrolledConfig() {
        enforcer.store.save(Enrolment(config = config(urlBlocklist = "\"b.example\",\"a.example\"", safeSearch = false)))
        assertEquals(Enforcer.Result.Ok, Device.arm(enforcer))
        assertFalse(chrome.getBoolean("ForceGoogleSafeSearch"))
        // Without SafeSearch the search engines are open. QuitLock's entries come first.
        assertEquals(StandardSites.PAGE_COPIES.sorted() + listOf("a.example", "b.example"), blockedSites)
        assertArrayEquals(arrayOf("good.example"), chrome.getStringArray("URLAllowlist"))
    }

    @Test
    fun selfCheckRestoresEachRestriction() {
        assertEquals(Enforcer.Result.Ok, Device.arm(enforcer))
        for (restriction in liftable) {
            Device.holdingPolicy {
                Device.dpm.clearUserRestriction(Device.admin, restriction)
                assertFalse(restriction, Device.restricted(restriction))
                assertEquals(restriction, 1, enforcer.selfCheck().size)
            }
            assertTrue(restriction, Device.restricted(restriction))
        }
        Device.holdingPolicy {
            Device.dpm.setUninstallBlocked(Device.admin, Device.context.packageName, false)
            assertEquals(1, enforcer.selfCheck().size)
        }
        assertTrue(Device.dpm.isUninstallBlocked(Device.admin, Device.context.packageName))
        assertEquals(emptyList<String>(), enforcer.selfCheck())
    }

    @Test
    fun selfCheckRestoresChromePolicy() {
        assertEquals(Enforcer.Result.Ok, Device.arm(enforcer))
        Device.holdingPolicy {
            Device.dpm.setApplicationRestrictions(Device.admin, Enforcer.CHROME, Bundle().apply {
                putInt("IncognitoModeAvailability", 0)
            })
            assertEquals(1, enforcer.selfCheck().size)
        }
        assertEquals(1, chrome.getInt("IncognitoModeAvailability", -1))
        assertEquals("off", chrome.getString("DnsOverHttpsMode"))
    }

    /** A new version may set up the browsers differently. Nobody changed anything, so the history does not say so. */
    @Test
    fun browsersSetUpByAnOlderVersionAreBroughtUpToDateQuietly() {
        assertEquals(Enforcer.Result.Ok, Device.arm(enforcer))
        fun olderList() = Device.dpm.setApplicationRestrictions(Device.admin, Enforcer.CHROME, Bundle(chrome).apply {
            putStringArray("URLBlocklist", emptyArray())
        })
        Device.holdingPolicy {
            olderList()
            // As after an update from 1.0.0-rc6, which did not keep it.
            enforcer.store.browsersSetBy = null
            assertEquals(emptyList<String>(), enforcer.selfCheck())
            assertEquals(searchAndCopies, blockedSites)
            // The same change under the version that set them up is one to report.
            olderList()
            assertEquals(1, enforcer.selfCheck().size)
        }
        assertEquals(searchAndCopies, blockedSites)
    }

    @Test
    fun selfCheckClearsAGlobalProxy() {
        assertEquals(Enforcer.Result.Ok, Device.arm(enforcer))
        Device.holdingPolicy {
            Device.dpm.setRecommendedGlobalProxy(Device.admin, ProxyInfo.buildDirectProxy("192.0.2.1", 8080))
            assertEquals("192.0.2.1", Settings.Global.getString(Device.context.contentResolver, PROXY_HOST))
            assertEquals(1, enforcer.selfCheck().size)
        }
        assertTrue(Settings.Global.getString(Device.context.contentResolver, PROXY_HOST).isNullOrEmpty())
        assertEquals(emptyList<String>(), enforcer.selfCheck())
    }

    @Test
    fun aConfigChangeWhileArmedReachesChrome() {
        enforcer.store.save(Enrolment(config = config()))
        assertEquals(Enforcer.Result.Ok, Device.arm(enforcer))
        assertEquals(searchAndCopies, blockedSites)

        enforcer.store.save(Enrolment(config = config(urlBlocklist = "\"new.example\"")))
        assertTrue(enforcer.applyConfigChange())
        assertEquals(searchAndCopies + "new.example", blockedSites)
        assertEquals(emptyList<String>(), enforcer.selfCheck())

        // Allowing one of QuitLock's sites opens that one alone.
        enforcer.store.save(Enrolment(config = Config.DEFAULT.copy(urlAllowlist = setOf("startpage.com")).toJson()))
        assertTrue(enforcer.applyConfigChange())
        assertEquals(searchAndCopies - "startpage.com", blockedSites)
        assertArrayEquals(arrayOf("startpage.com"), chrome.getStringArray("URLAllowlist"))
    }

    @Test
    fun aConfigChangeBeforeArmingEnforcesNothing() {
        enforcer.store.save(Enrolment(config = config(urlBlocklist = "\"new.example\"")))
        assertTrue(enforcer.applyConfigChange())
        assertTrue(chrome.isEmpty)
    }

    private companion object {
        const val PROXY_HOST = "global_http_proxy_host"
    }
}
