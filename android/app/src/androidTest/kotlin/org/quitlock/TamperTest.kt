package org.quitlock

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.Json

/**
 * The tamper watch (docs/src/design/connecting.md, "The debugging window"; docs/src/dev/platform-facts.md, item 16).
 * Each case does, from the adb shell the instrumentation runs as, one of the
 * things a shell can do against a device owner, and expects the debugging
 * window to close at once, the tamper to be logged and the self-check to repair it.
 *
 * Killing the app from the shell cannot be tested here: the test runs in the
 * app's own process. That was checked by hand (platform facts, item 16).
 */
@RunWith(AndroidJUnit4::class)
class TamperTest {
    private val pkg = Device.context.packageName
    private lateinit var core: Core
    private lateinit var window: DebugWindow

    @Before
    fun setUp() {
        Device.resetToUnarmed()
        core = Device.core()
        assertEquals(Enforcer.Result.Ok, Device.arm(core.enforcer))
        assertTrue("clean after arming", core.enforcer.selfCheck().isEmpty())
        window = DebugWindow(Device.context, core, limitOverrideMs = 60_000, evenWithAdbUnmanaged = true)
    }

    @After
    fun tearDown() {
        window.close()
        Device.shell("settings delete global http_proxy")
        Device.shell("cmd appops set $pkg RUN_ANY_IN_BACKGROUND allow")
        Device.shell("pm uninstall org.quitlock.testapp.plain")
        Device.resetToUnarmed()
    }

    @Test
    fun aGlobalProxyClosesTheWindow() {
        assertTrue(window.open())
        // A new value each time: writing the value already there changes nothing.
        Device.shell("settings put global http_proxy 10.0.2.2:" + (20000 + System.nanoTime() % 10000))
        assertEndedFor("proxy")
        assertTrue("proxy cleared", Device.shell("settings get global global_http_proxy_host").trim() in setOf("", "null"))
        // The setting the shell wrote stays, and the self-check says how to remove it.
        assertTrue(core.enforcer.selfCheck().single().contains("settings delete global http_proxy"))
        Device.shell("settings delete global http_proxy")
        assertTrue(core.enforcer.selfCheck().isEmpty())
    }

    @Test
    fun cancellingThePeriodicJobClosesTheWindow() {
        assertTrue(window.open())
        Device.shell("cmd jobscheduler cancel $pkg")
        assertEndedFor("job_cancelled")
        assertTrue("job scheduled again", UpkeepJob.scheduled(Device.context))
    }

    @Test
    fun aBackgroundRestrictionClosesTheWindow() {
        assertTrue(window.open())
        Device.shell("cmd appops set $pkg RUN_ANY_IN_BACKGROUND ignore")
        assertEndedFor("background_restricted")
        assertTrue(
            "the self-check reports what it cannot undo",
            core.enforcer.selfCheck().any { "restricts QuitLock in the background" in it },
        )
    }

    @Test
    fun aBackgroundRestrictionFromBeforeTheWindowIsLeftToTheSelfCheck() {
        Device.shell("cmd appops set $pkg RUN_ANY_IN_BACKGROUND ignore")
        assertTrue(window.open())
        Thread.sleep(3_000)
        assertNotNull("still open", window.remainingMs)
    }

    @Test
    fun removingTheBatteryExemptionClosesTheWindow() {
        assertTrue(Battery.exempt(Device.context))
        assertTrue(window.open())
        Device.shell("cmd deviceidle whitelist -$pkg")
        assertEndedFor("battery_optimized")
        assertTrue(core.enforcer.selfCheck().any { "Battery optimization applies to QuitLock" in it })
    }

    @Test
    fun noBatteryExemptionBeforeTheWindowIsLeftToTheSelfCheck() {
        Device.shell("cmd deviceidle whitelist -$pkg")
        assertTrue(window.open())
        Thread.sleep(3_000)
        assertNotNull("still open", window.remainingMs)
    }

    @Test
    fun anInstallThroughAdbClosesTheWindow() {
        assertTrue(window.open())
        Device.shell("pm install -t /data/local/tmp/quitlock-testapps/plain.apk")
        val entry = assertEndedFor("adb_install")
        assertEquals("org.quitlock.testapp.plain", (entry["data"] as Json.Obj)["package"].let { (it as Json.Str).value })
        assertTrue("suspended", Device.dpm.isPackageSuspended(Device.admin, "org.quitlock.testapp.plain"))
    }

    @Test
    fun driftFromBeforeTheWindowIsRepairedNotCountedAsTampering() {
        Device.shell("settings put global http_proxy 10.0.2.2:" + (30000 + System.nanoTime() % 10000))
        Thread.sleep(500)
        assertTrue(window.open())
        Thread.sleep(2_000)
        assertNotNull("still open", window.remainingMs)
        assertNull(lastOf("tamper", since = windowOpenIndex()))
        assertTrue(Device.shell("settings get global global_http_proxy_host").trim() in setOf("", "null"))
    }

    @Test
    fun quitLocksOwnWorkWhileDebuggingIsAllowedIsNotTampering() {
        assertTrue(window.open())
        // What QuitLock itself does while the window is open: the self-check,
        // putting a config into force, judging apps.
        repeat(3) {
            assertTrue(core.enforcer.selfCheck().isEmpty())
            assertTrue(core.enforcer.applyConfigChange())
            Thread.sleep(1_000)
        }
        assertNotNull("still open", window.remainingMs)
        assertNull(lastOf("tamper", since = windowOpenIndex()))
    }

    /** The window closed because of [code]; returns the tamper entry. */
    private fun assertEndedFor(code: String): Json.Obj {
        val until = System.currentTimeMillis() + 5_000
        while (window.remainingMs != null && System.currentTimeMillis() < until) Thread.sleep(100)
        assertNull("window closed", window.remainingMs)
        assertFalse(DebugWindow.isOpen)
        // The window is marked closed first and the closing logged after.
        while (lastOf("debug_window_close", windowOpenIndex()) == null && System.currentTimeMillis() < until) Thread.sleep(50)
        // Closing runs the self-check after the window is marked closed;
        // upkeep is synchronized, so this waits for that run to finish.
        core.upkeep()
        val since = windowOpenIndex()
        val tamper = lastOf("tamper", since)
        assertNotNull("tamper logged", tamper)
        tamper!!
        val what = ((tamper["data"] as Json.Obj)["what"] as Json.Arr).items.map { (it as Json.Str).value }
        assertTrue("$code in $what", code in what)
        val close = lastOf("debug_window_close", since)!!
        assertEquals("tamper", ((close["data"] as Json.Obj)["reason"] as Json.Str).value)
        return tamper
    }

    private fun entries() = Events.get(Device.context).latest(200)

    private fun kind(entry: Json.Obj) = (entry["kind"] as Json.Str).value

    private fun windowOpenIndex(): Int = entries().indexOfLast { kind(it) == "debug_window_open" }

    private fun lastOf(kind: String, since: Int): Json.Obj? =
        entries().drop(since).lastOrNull { kind(it) == kind }
}
