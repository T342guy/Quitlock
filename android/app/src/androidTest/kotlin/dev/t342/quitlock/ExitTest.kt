package dev.t342.quitlock

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import dev.t342.quitlock.core.BundleProcessor
import dev.t342.quitlock.core.Bytes
import dev.t342.quitlock.core.CanonicalJson
import dev.t342.quitlock.core.Enrolment
import dev.t342.quitlock.core.Json
import dev.t342.quitlock.core.Lifecycle
import dev.t342.quitlock.core.PendingKind
import dev.t342.quitlock.core.RePair
import dev.t342.quitlock.core.ResultCode

/**
 * The way out while armed, start to finish: pair a new key (no key needed,
 * immediate in solo mode), then a signed exit, which waits out the delay.
 * It gives up device owner, so like RemovalTest it runs on its own;
 * scripts/emulator-test.sh restores ownership before it.
 */
@RunWith(AndroidJUnit4::class)
class ExitTest {
    @Test
    fun aNewKeyThenASignedExitRemovesEverythingOnlyAfterTheDelay() {
        assertTrue(Device.NOT_OWNER, Device.isOwner)
        Device.resetToUnarmed()
        val clock = Device.TestClock()
        val core = Device.core(clock = clock)
        val deviceId = Bytes(ByteArray(16) { 3 })
        val lost = TestSigner("lost")
        val config = CanonicalJson.parse(
            ("""{"apps":{"allowlist":[],"blocklist":[],"browser_allowlist":[],"install_policy":"trusted_installers",""" +
                """"trusted_installers":[]},"chrome":{"disable_incognito":true,"force_safesearch":true,""" +
                """"url_allowlist":[],"url_blocklist":[]},"delay":{"tier":"long"},""" +
                """"dns":{"provider_host":"family-filter-dns.cleanbrowsing.org"},"schema":1}""").toByteArray()
        ) as Json.Obj
        core.enforcer.store.save(Enrolment(deviceId = deviceId, ownerKeys = listOf(lost.publicKey), config = config))
        assertEquals(Enforcer.Result.Ok, core.enforcer.arm())

        // The owner key is lost. Pairing a new one needs no key and no wait.
        assertEquals(RePair.Ready, core.processor.requestRePair())
        val fresh = TestSigner("fresh")
        val enrol = fresh.bundle(
            "enrol", deviceId, clock.wall,
            Json.Obj(
                mapOf(
                    "device_id" to Json.Str(deviceId.toHex()),
                    "owner_keys" to Json.Arr(listOf(Json.Str(fresh.publicKey.toHex()))),
                    "config" to config,
                )
            ),
        )
        assertEquals(ResultCode.OK, core.processor.process(enrol, via = BundleProcessor.Via.SESSION).code)
        assertEquals(listOf(fresh.publicKey), core.enforcer.store.load().ownerKeys)
        assertEquals(Lifecycle.ARMED, core.enforcer.lifecycle)

        // The new key asks for the exit; it waits the tier (long: 24 hours).
        clock.pass(1)
        val result = core.processor.process(fresh.bundle("exit", deviceId, clock.wall))
        assertEquals(ResultCode.OK, result.code)
        assertTrue(result.delayed)
        assertEquals(24L * 60 * 60 * 1000, core.engine.current()?.totalMs)

        clock.pass(24L * 60 * 60 * 1000 - 1)
        assertNull(core.upkeep())
        assertTrue(Device.isOwner)
        assertTrue(Device.dnsLocked)

        clock.pass(1)
        assertEquals(PendingKind.EXIT, core.upkeep()?.kind)
        assertFalse(Device.isOwner)
        assertEquals(Lifecycle.NOT_OWNER, core.enforcer.lifecycle)
        assertFalse(Device.dnsLocked)
        assertEquals("opportunistic", Device.dnsMode)
        assertEquals(emptyList<String>(), Enforcer.RESTRICTIONS.filter(Device::restricted))
        assertNull(core.engine.current())
        assertTrue("the screen offers to uninstall", core.enforcer.store.removed)
        assertFalse(core.enforcer.store.removing)

        // The whole story is in the event log, in order.
        val kinds = Events.get(Device.context).latest(40).map { (it["kind"] as Json.Str).value }
        val story = listOf("arm", "re_pair", "bundle", "keys", "bundle", "pending_start", "pending_done", "disarm", "teardown")
        var at = 0
        for (kind in kinds) if (at < story.size && kind == story[at]) at++
        assertEquals("event log: $kinds", story.size, at)
    }
}
