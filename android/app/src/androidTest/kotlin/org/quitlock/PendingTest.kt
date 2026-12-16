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
import org.quitlock.core.Bytes
import org.quitlock.core.CanonicalJson
import org.quitlock.core.Enrolment
import org.quitlock.core.Json
import org.quitlock.core.Lifecycle
import org.quitlock.core.PendingKind
import org.quitlock.core.RePair

/** Delayed actions on a real device, with a clock the test moves by hand. */
@RunWith(AndroidJUnit4::class)
class PendingTest {
    private val clock = Device.TestClock()
    private lateinit var core: Core
    private val hour = 60L * 60 * 1000

    private fun config(host: String, tier: String = "short"): Json.Obj {
        val text = """{"apps":{"allowlist":[],"blocklist":[],"browser_allowlist":[],"install_policy":"trusted_installers",""" +
            """"trusted_installers":[]},"chrome":{"disable_incognito":true,"force_safesearch":true,""" +
            """"url_allowlist":[],"url_blocklist":[]},"delay":{"tier":"$tier"},""" +
            """"dns":{"provider_host":"$host"},"schema":1}"""
        return CanonicalJson.parse(text.toByteArray()) as Json.Obj
    }

    private val ownerKey = Bytes(ByteArray(32) { 7 })

    @Before
    fun setUp() {
        Device.resetToUnarmed()
        core = Device.core(clock = clock)
        core.enforcer.store.save(
            Enrolment(deviceId = Bytes(ByteArray(16) { 1 }), ownerKeys = listOf(ownerKey), config = config("family-filter-dns.cleanbrowsing.org"))
        )
        assertEquals(Enforcer.Result.Ok, core.enforcer.arm())
    }

    @After
    fun tearDown() {
        Device.setOffline(false)
        if (Device.isOwner) Device.resetToUnarmed()
    }

    @Test
    fun aClockSetForwardIsNotCreditedAtTheNextReboot() {
        assertNotNull(core.engine.start(PendingKind.EXIT, Json.Obj(emptyMap()), 12 * hour))
        clock.wall += 10 * hour
        // What ClockReceiver does when Android says the clock was set.
        assertEquals(12 * hour, ClockReceiver.checkpoint(core))
        // A reboot right after: no time passed, so nothing is credited.
        clock.boot++
        clock.elapsed = 1_000
        assertEquals(12 * hour, core.engine.current()!!.countdown.remainingMs)
    }

    @Test
    fun aDueActionThatThrowsDoesNotStopTheSelfCheck() {
        // Damaged data: applying it throws every time.
        assertNotNull(core.engine.start(PendingKind.KEY_ADD, Json.Obj(emptyMap()), hour))
        Device.dpm.setRecommendedGlobalProxy(Device.admin, android.net.ProxyInfo.buildDirectProxy("192.0.2.1", 8080))
        clock.pass(hour)

        assertNull(core.upkeep()) // Does not throw.
        val proxy = android.provider.Settings.Global.getString(Device.context.contentResolver, "global_http_proxy_host")
        assertTrue("the self-check did not run: proxy $proxy", proxy.isNullOrEmpty())
        assertTrue(core.enforcer.store.upkeepError.orEmpty().startsWith("due:"))
        // Still pending, so it is tried again, and it can still be cancelled.
        assertEquals(PendingKind.KEY_ADD, core.engine.current()?.kind)
        assertTrue(core.processor.cancelPending())
        core.upkeep()
        assertNull(core.enforcer.store.upkeepError)
    }

    @Test
    fun aPendingActionSurvivesAProcessRestart() {
        assertNotNull(core.engine.start(PendingKind.EXIT, Json.Obj(emptyMap()), 3 * hour))
        clock.pass(hour)

        // A fresh Core reads everything back from storage, as after the app was killed.
        val restarted = Device.core(clock = clock)
        val pending = restarted.engine.current()
        assertEquals(PendingKind.EXIT, pending?.kind)
        assertEquals(3 * hour, pending?.totalMs)
        assertEquals(2 * hour, pending?.countdown?.remainingMs)
    }

    @Test
    fun cancelDropsTheActionAtOnce() {
        assertNotNull(core.engine.start(PendingKind.EXIT, Json.Obj(emptyMap()), 3 * hour))
        assertTrue(core.processor.cancelPending())
        assertEquals("pending_cancel", (Events.get(Device.context).latest(1).single()["kind"] as Json.Str).value)
        clock.pass(100 * hour)
        assertNull(core.upkeep())
        assertEquals(Lifecycle.ARMED, core.enforcer.lifecycle)
        assertTrue(Device.dnsLocked)
    }

    @Test
    fun aSoloRePairIsImmediateAndKeepsProtectionAndKeys() {
        assertEquals(RePair.Ready, core.processor.requestRePair())
        assertNull(core.engine.current())
        val enrolment = core.enforcer.store.load()
        assertEquals(listOf(ownerKey), enrolment.ownerKeys)
        assertTrue(enrolment.awaitingReEnrolment)
        // Still armed, still enforced.
        assertEquals(Lifecycle.ARMED, core.enforcer.lifecycle)
        assertTrue(Device.dnsLocked)
        assertEquals(emptyList<String>(), core.enforcer.selfCheck())

        core.processor.cancelRePair()
        assertFalse(core.enforcer.store.load().awaitingReEnrolment)
    }

    @Test
    fun aDelayedConfigChangeMovesTheDnsHostWhenItCompletes() {
        val data = Json.Obj(mapOf("config" to config("one.one.one.one")))
        assertNotNull(core.engine.start(PendingKind.CONFIG, data, 3 * hour))
        clock.pass(2 * hour)
        assertNull(core.upkeep())
        assertEquals("family-filter-dns.cleanbrowsing.org", Device.dnsHost)

        clock.pass(hour)
        assertEquals(PendingKind.CONFIG, core.upkeep()?.kind)
        assertEquals("one.one.one.one", Device.dnsHost)
        assertEquals("hostname", Device.dnsMode)
        assertTrue(Device.dnsLocked)
        assertEquals(emptyList<String>(), core.enforcer.selfCheck())
    }

    @Test
    fun aDelayedDnsChangeIsAppliedEvenOffline() {
        val data = Json.Obj(mapOf("config" to config("one.one.one.one")))
        assertNotNull(core.engine.start(PendingKind.CONFIG, data, 3 * hour))
        clock.pass(3 * hour)
        Device.setOffline(true)
        assertEquals(PendingKind.CONFIG, core.upkeep()?.kind)
        // Set without the resolver test; filtering is never dropped.
        assertEquals("one.one.one.one", Device.dnsHost)
        assertEquals("hostname", Device.dnsMode)
    }

    @Test
    fun onlyOneActionCanWait() {
        assertNotNull(core.engine.start(PendingKind.EXIT, Json.Obj(emptyMap()), 3 * hour))
        assertNull(core.engine.start(PendingKind.CONFIG, Json.Obj(emptyMap()), 3 * hour))
        assertEquals(PendingKind.EXIT, core.engine.current()?.kind)
    }
}
