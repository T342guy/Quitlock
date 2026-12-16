package org.quitlock

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.ApprovalTally
import org.quitlock.core.Bytes
import org.quitlock.core.BundleProcessor
import org.quitlock.core.CanonicalJson
import org.quitlock.core.Config
import org.quitlock.core.Enrolment
import org.quitlock.core.Json
import org.quitlock.core.Lifecycle
import org.quitlock.core.PendingKind
import org.quitlock.core.ResultCode
import org.quitlock.core.Role
import org.quitlock.core.Rule

/**
 * Several partners on a real, armed device (docs/src/design/authorisation.md):
 * a loosening change signed by the owner waits for a partner, any one of the
 * two partners starts its countdown, and partners alone never loosen
 * anything without the owner.
 */
@RunWith(AndroidJUnit4::class)
class PartnersTest {
    private val clock = Device.TestClock()
    private lateinit var core: Core
    private val deviceId = Bytes(ByteArray(16) { 2 })
    private val owner = TestSigner("partners test owner")
    private val partnerA = TestSigner("partners test partner a")
    private val partnerB = TestSigner("partners test partner b")

    private fun config(safeSearch: Boolean): Json.Obj {
        val text = """{"apps":{"allowlist":[],"blocklist":[],"browser_allowlist":[],"install_policy":"trusted_installers",""" +
            """"trusted_installers":[]},"chrome":{"disable_incognito":true,"force_safesearch":$safeSearch,""" +
            """"url_allowlist":[],"url_blocklist":[]},"delay":{"tier":"short"},""" +
            """"dns":{"provider_host":"family-filter-dns.cleanbrowsing.org"},"schema":1}"""
        return CanonicalJson.parse(text.toByteArray()) as Json.Obj
    }

    /** Turning SafeSearch off: loosening, so it needs the owner and one partner, then waits out the delay. */
    private val looser get() = Json.Obj(mapOf("config" to config(safeSearch = false)))

    /** The same change signed by [signer]: equal arguments give equal payload bytes. */
    private fun signedBy(signer: TestSigner, seq: Long) = signer.bundle("config", deviceId, seq, looser)

    @Before
    fun setUp() {
        Device.resetToUnarmed()
        core = Device.core(clock = clock)
        core.enforcer.store.save(
            Enrolment(
                deviceId = deviceId,
                ownerKeys = listOf(owner.publicKey),
                partnerKeys = listOf(partnerA.publicKey, partnerB.publicKey),
                config = config(safeSearch = true),
                // One partner to loosen after the delay, both to loosen at once, one to tighten.
                rule = Rule(delayed = 1, atOnce = 2, tighten = 1),
            )
        )
        assertEquals(Enforcer.Result.Ok, core.enforcer.arm())
    }

    @After
    fun tearDown() {
        if (Device.isOwner) Device.resetToUnarmed()
    }

    private fun safeSearchInForce(): Boolean =
        Config.parse(core.enforcer.store.load().config!!)!!.forceSafeSearch

    @Test
    fun anyOnePartnerStartsTheCountdownOfALooseningChange() {
        val seq = clock.wall
        val first = core.processor.process(signedBy(owner, seq), via = BundleProcessor.Via.FILE)
        assertEquals(ResultCode.OK, first.code)
        assertTrue("the owner alone is not enough", first.waiting)
        assertEquals(setOf(Role.PARTNER), first.needs)
        assertEquals(1, first.partnersNeeded)

        // What the approval bar shows: the owner ticked, both partners open, 1 of 2.
        val waiting = core.processor.waitingInfo()!!
        val tally = ApprovalTally.of(waiting.approved, waiting.needs, waiting.partnersSigned, waiting.partnersNeeded, listOf(partnerA.publicKey, partnerB.publicKey))
        assertEquals(1 to 2, tally.approved to tally.required)
        assertEquals(listOf(true, false, false), tally.marks.map { it.approved })

        // Partner B signs the same change: complete, so it waits out the delay. Partner A is not needed.
        val second = core.processor.process(signedBy(partnerB, seq), via = BundleProcessor.Via.FILE)
        assertEquals(ResultCode.OK, second.code)
        assertFalse(second.waiting)
        assertTrue("a loosening change waits out the delay", second.delayed)
        assertFalse("one partner is not enough to skip the delay", second.atOnce)
        assertNull(core.processor.waitingInfo())
        assertEquals(PendingKind.CONFIG, core.engine.current()?.kind)
        assertTrue("nothing loosens before the delay is over", safeSearchInForce())

        clock.pass(Config.parse(config(safeSearch = true))!!.delayTier.millis)
        assertEquals(PendingKind.CONFIG, core.upkeep()?.kind)
        assertFalse(safeSearchInForce())
        assertEquals(Lifecycle.ARMED, core.enforcer.lifecycle)
    }

    @Test
    fun partnersAloneNeverLoosenWithoutTheOwner() {
        val seq = clock.wall
        val first = core.processor.process(signedBy(partnerA, seq), via = BundleProcessor.Via.FILE)
        assertEquals(ResultCode.OK, first.code)
        assertTrue(first.waiting)
        assertEquals(setOf(Role.OWNER), first.needs)

        // Both partners, enough for at once by the rule, still wait for the owner.
        val second = core.processor.process(signedBy(partnerB, seq), via = BundleProcessor.Via.FILE)
        assertEquals(ResultCode.OK, second.code)
        assertTrue(second.waiting)
        assertEquals(setOf(Role.OWNER), second.needs)
        assertNull(core.engine.current())
        assertTrue(safeSearchInForce())

        val waiting = core.processor.waitingInfo()!!
        assertEquals(setOf(partnerA.publicKey, partnerB.publicKey), waiting.partnersSigned.toSet())
    }
}
