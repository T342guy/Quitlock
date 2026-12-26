package org.quitlock

import android.util.Log
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.AppRules.Reason
import org.quitlock.core.CanonicalJson
import org.quitlock.core.Enrolment
import org.quitlock.core.Json

/**
 * App rules on a real device (docs/src/design/enforcement.md, "App rules"). scripts/emulator-test.sh
 * copies the code-free apps from android/testapps to [DIR]; the tests
 * install them through the shell, which is an untrusted source.
 */
@RunWith(AndroidJUnit4::class)
class AppRulesTest {
    private lateinit var enforcer: Enforcer

    private fun install(app: String) {
        val out = Device.shell("pm install -t $DIR$app.apk")
        check("Success" in out) { "installing $app: $out" }
    }

    private fun uninstall(pkg: String) = Device.shell("pm uninstall $pkg")

    private fun suspended(pkg: String) = Device.dpm.isPackageSuspended(Device.admin, pkg)

    private fun list(items: Collection<String>) = items.joinToString(",") { "\"$it\"" }

    private fun config(
        policy: String = "trusted_installers",
        blocklist: Set<String> = emptySet(),
        allowlist: Set<String> = emptySet(),
        browsers: Set<String> = emptySet(),
    ): Json.Obj {
        val text = """{"apps":{"allowlist":[${list(allowlist.sorted())}],"blocklist":[${list(blocklist.sorted())}],""" +
            """"browser_allowlist":[${list(browsers.sorted())}],"install_policy":"$policy",""" +
            """"trusted_installers":["com.android.vending","org.fdroid.fdroid"]},"chrome":{"disable_incognito":true,""" +
            """"force_safesearch":true,"url_allowlist":[],"url_blocklist":[]},"delay":{"tier":"short"},""" +
            """"dns":{"provider_host":"family.cloudflare-dns.com"},"schema":1}"""
        return CanonicalJson.parse(text.toByteArray()) as Json.Obj
    }

    /** What a config bundle does once accepted: store, then put into force. */
    private fun useConfig(config: Json.Obj) {
        enforcer.store.save(enforcer.store.load().copy(config = config))
        enforcer.applyConfigChange()
    }

    private fun arm(config: Json.Obj = config()) {
        enforcer.store.save(Enrolment(config = config))
        assertEquals(Enforcer.Result.Ok, Device.arm(enforcer))
    }

    /**
     * The test apps QuitLock has suspended, and why. A system image can come
     * with a browser of its own (the API 36 image in CI has the WebView
     * Browser Tester, org.chromium.webview_shell), which arming rightly
     * suspends too: any app here that is not a test app must be a browser.
     */
    private fun suspendedTestApps(): Map<String, Reason> {
        val all = enforcer.apps.suspendedApps()
        val imageApps = all.filterKeys { it !in ALL }
        assertTrue("an app of the image suspended as not a browser: $imageApps", imageApps.values.all { it == Reason.BROWSER })
        return all.filterKeys { it in ALL }
    }

    @Before
    fun setUp() {
        Device.resetToUnarmed()
        ALL.forEach(::uninstall)
        // The browser rule as in tester mode and release builds; a plain dev build suspends no browser.
        enforcer = Enforcer(Device.context, browsersSuspended = true)
    }

    @After
    fun tearDown() {
        if (Device.isOwner) Device.resetToUnarmed()
        ALL.forEach(::uninstall)
    }

    @Test
    fun everyInstalledAppIsVisibleAndAdbInstallsAreFromTheShell() {
        ALL.forEach { install(it.substringAfterLast('.')) }
        val pm = Device.context.packageManager
        for (pkg in ALL) {
            // Throws if package visibility hides it from QuitLock.
            pm.getPackageInfo(pkg, 0)
            val source = if (android.os.Build.VERSION.SDK_INT >= 30) {
                pm.getInstallSourceInfo(pkg).let { "initiating=${it.initiatingPackageName} installing=${it.installingPackageName}" }
            } else {
                @Suppress("DEPRECATION")
                "installer=${pm.getInstallerPackageName(pkg)}"
            }
            Log.i("QuitLockTest", "install source of $pkg: $source")
        }
    }

    @Test
    fun appsPresentAtArmAreLeftAloneAndNewOnesAreJudged() {
        install("plain")
        arm()
        assertFalse("baseline app suspended", suspended(PLAIN))

        install("browser")
        install("hidden")
        enforcer.selfCheck()
        assertTrue(suspended(BROWSER))
        assertTrue(suspended(HIDDEN))
        assertFalse(suspended(PLAIN))
        assertEquals(
            mapOf(BROWSER to Reason.BROWSER, HIDDEN to Reason.UNTRUSTED_SOURCE),
            suspendedTestApps(),
        )
    }

    /** Issue #15: a browser that came with the phone (Samsung Internet) ran unfiltered. */
    @Test
    fun aBrowserPresentAtArmIsSuspendedUnlessAllowed() {
        install("browser")
        install("plain")
        arm()
        assertTrue("baseline browser not suspended", suspended(BROWSER))
        assertFalse(suspended(PLAIN))
        assertEquals(mapOf(BROWSER to Reason.BROWSER), suspendedTestApps())
        // Still known as a browser once suspended: it stays suspended.
        enforcer.selfCheck()
        assertTrue(suspended(BROWSER))

        // browser_allowlist releases it; being in the baseline, no install policy applies.
        useConfig(config(browsers = setOf(BROWSER)))
        assertFalse(suspended(BROWSER))
        useConfig(config())
        assertTrue(suspended(BROWSER))
    }

    /** The lock on VPN settings leaves gaps (platform facts, item 7), so an app with a VPN does not run at all. */
    @Test
    fun anAppWithAVpnIsSuspendedUnlessAllowed() {
        install("vpn")
        install("plain")
        arm()
        assertTrue("VPN app there at arming not suspended", suspended(VPN))
        assertEquals(mapOf(VPN to Reason.VPN), suspendedTestApps())
        // Still known to have one once suspended: it stays suspended.
        enforcer.selfCheck()
        assertTrue(suspended(VPN))

        useConfig(config(allowlist = setOf(VPN)))
        assertFalse("allowed VPN app still suspended", suspended(VPN))
        useConfig(config())
        assertTrue(suspended(VPN))

        // Installed later, and wherever it came from.
        uninstall(VPN)
        useConfig(config(policy = "open"))
        install("vpn")
        enforcer.selfCheck()
        assertEquals(mapOf(VPN to Reason.VPN), suspendedTestApps())
    }

    /** Tor Browser opens no web links, and apps like it have names QuitLock does not know. */
    @Test
    fun aBrowserThatOpensNoLinksIsFoundByItsOtherSigns() {
        install("tabs")
        arm()
        install("torbrowser")
        enforcer.selfCheck()
        assertEquals(mapOf(TABS to Reason.BROWSER, TOR to Reason.BROWSER), suspendedTestApps())
        assertTrue(suspended(TABS) && suspended(TOR))
        // Its files are not read again, and the answer is the same.
        enforcer.selfCheck()
        assertTrue(suspended(TOR))
        useConfig(config(policy = "open", browsers = setOf(TABS, TOR)))
        assertFalse(suspended(TABS) || suspended(TOR))
    }

    @Test
    fun whatThePhoneNeedsIsNeverSuspended() {
        // The keyboard and home screen in use, whichever they are on this device.
        val settings = android.provider.Settings.Secure.getString(
            Device.context.contentResolver, android.provider.Settings.Secure.DEFAULT_INPUT_METHOD,
        )
        val keyboard = settings?.let(android.content.ComponentName::unflattenFromString)?.packageName
        val home = Device.context.packageManager.resolveActivity(
            android.content.Intent(android.content.Intent.ACTION_MAIN).addCategory(android.content.Intent.CATEGORY_HOME), 0,
        )?.activityInfo?.packageName?.takeIf { it != "android" }
        val needed = listOfNotNull("com.android.settings", "com.android.systemui", keyboard, home).toSet()

        install("plain")
        arm(config(blocklist = needed + PLAIN))
        val problems = enforcer.selfCheck()
        for (pkg in needed) assertFalse("$pkg was suspended", suspended(pkg))
        assertTrue("blocklisted app not suspended", suspended(PLAIN))
        assertTrue(problems.toString(), problems.any { "phone needs" in it })
    }

    @Test
    fun configChangesTakeEffectOnInstalledAppsBothWays() {
        install("plain")
        arm()
        install("browser")
        install("hidden")
        enforcer.selfCheck()
        assertTrue(suspended(HIDDEN))

        useConfig(config(allowlist = setOf(HIDDEN)))
        assertFalse("allowlisted app still suspended", suspended(HIDDEN))
        // The general allowlist does not cover a browser.
        useConfig(config(allowlist = setOf(HIDDEN, BROWSER)))
        assertTrue(suspended(BROWSER))
        useConfig(config(allowlist = setOf(HIDDEN), browsers = setOf(BROWSER)))
        assertTrue("browser from the shell still needs approval as an app", suspended(BROWSER))
        useConfig(config(allowlist = setOf(HIDDEN, BROWSER), browsers = setOf(BROWSER)))
        assertFalse(suspended(BROWSER))

        // Tightening: approval withdrawn, a baseline app blocklisted.
        useConfig(config(blocklist = setOf(PLAIN)))
        assertTrue(suspended(HIDDEN))
        assertTrue(suspended(BROWSER))
        assertTrue("blocklisted baseline app not suspended", suspended(PLAIN))

        // Open policy: only browsers stay suspended.
        useConfig(config(policy = "open"))
        assertFalse(suspended(HIDDEN))
        assertFalse(suspended(PLAIN))
        assertTrue(suspended(BROWSER))

        useConfig(config(policy = "approval_required"))
        assertTrue(suspended(HIDDEN))
        assertFalse("baseline apps need no approval", suspended(PLAIN))
    }

    @Test
    fun anUnsuspendedAppIsSuspendedAgainBySelfCheck() {
        arm()
        install("hidden")
        enforcer.selfCheck()
        assertTrue(suspended(HIDDEN))
        // If an earlier test started the long-lived instance, its install
        // watcher may still be working: the lock keeps it from repairing the
        // drift before the self-check under test sees it.
        val problems = Device.holdingPolicy {
            Device.dpm.setPackagesSuspended(Device.admin, arrayOf(HIDDEN), false)
            enforcer.selfCheck()
        }
        assertTrue(problems.toString(), problems.any { "unsuspended" in it && HIDDEN in it })
        assertTrue(suspended(HIDDEN))
    }

    @Test
    fun reinstallingABaselineAppMakesItNew() {
        install("plain")
        arm()
        uninstall(PLAIN)
        enforcer.selfCheck()
        install("plain")
        enforcer.selfCheck()
        assertTrue(suspended(PLAIN))
    }

    @Test
    fun anAppDisabledAtArmIsJudgedWhenEnabled() {
        install("plain")
        Device.shell("pm disable-user --user 0 $PLAIN")
        arm()
        enforcer.selfCheck()
        assertFalse(suspended(PLAIN))
        Device.shell("pm enable --user 0 $PLAIN")
        enforcer.selfCheck()
        assertTrue("re-enabled app not judged", suspended(PLAIN))
    }

    @Test
    fun aNewInstallIsCaughtWhileTheAppRuns() {
        arm()
        // The long-lived instance listens for installs; no call into it here.
        Core.get(Device.context)
        install("hidden")
        val deadline = System.currentTimeMillis() + 15_000
        while (!suspended(HIDDEN) && System.currentTimeMillis() < deadline) Thread.sleep(200)
        assertTrue("install not noticed within 15 s", suspended(HIDDEN))
    }

    /**
     * On API 29 the shell can name any installer (`pm install -i`), so an
     * install claiming to come from the Play Store must still not be trusted
     * while a session is open. Later versions record the shell as initiator
     * whatever it claims; this holds there too.
     */
    @Test
    fun anInstallDuringASessionIsNeverTrusted() {
        arm()
        enforcer.apps.sessionOpened(System.currentTimeMillis())
        val out = Device.shell("pm install -t -i com.android.vending ${DIR}hidden.apk")
        check("Success" in out) { out }
        enforcer.apps.sessionsClosed(System.currentTimeMillis())
        enforcer.selfCheck()
        assertTrue(suspended(HIDDEN))
        assertEquals(Reason.UNTRUSTED_SOURCE, enforcer.apps.suspendedApps()[HIDDEN])
    }

    @Test
    fun releaseUnsuspendsAndForgets() {
        arm()
        install("hidden")
        install("browser")
        enforcer.selfCheck()
        assertTrue(suspended(HIDDEN) && suspended(BROWSER))
        enforcer.apps.releaseAll()
        assertFalse(suspended(HIDDEN))
        assertFalse(suspended(BROWSER))
        assertEquals(emptyMap<String, Reason>(), enforcer.apps.suspendedApps())
        assertEquals("what the apps are is kept after teardown", emptyMap<String, Any>(), storedKinds())
    }

    private fun storedKinds() = Device.context.createDeviceProtectedStorageContext()
        .getSharedPreferences("quitlock_app_contents", android.content.Context.MODE_PRIVATE).all

    /** Which apps are installed is not kept for a phone that is only being looked at. */
    @Test
    fun choosingAppsBeforeArmingStoresNothingAboutThem() {
        install("torbrowser")
        val config = org.quitlock.core.Config.parse(config())!!
        val tor = enforcer.apps.describe(setOf(TOR), config).single()
        assertEquals(Reason.BROWSER, tor.why)
        assertEquals(emptyMap<String, Any>(), storedKinds())
        arm()
        assertTrue("not stored once armed", TOR in storedKinds())
    }

    private companion object {
        const val DIR = "/data/local/tmp/quitlock-testapps/"
        const val PLAIN = "org.quitlock.testapp.plain"
        const val BROWSER = "org.quitlock.testapp.browser"
        const val HIDDEN = "org.quitlock.testapp.hidden"
        const val VPN = "org.quitlock.testapp.vpn"
        const val TABS = "org.quitlock.testapp.tabs"
        const val TOR = "org.quitlock.testapp.torbrowser"
        val ALL = listOf(PLAIN, BROWSER, HIDDEN, VPN, TABS, TOR)
    }
}
