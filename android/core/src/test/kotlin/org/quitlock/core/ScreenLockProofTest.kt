package org.quitlock.core

import org.quitlock.core.BundleProcessor.Proof
import org.quitlock.core.BundleProcessor.Proof.ScreenLock
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The phone's screen lock standing in for the owner's phone secret
 * (docs/src/design/authorisation.md, "The screen lock"): off until the owner
 * turns it on with that secret, then worth exactly as much, and never for a
 * partner. A new secret from the computer and a re-pair turn it off too;
 * SessionAndProcessorTest checks that with the shared vectors.
 */
class ScreenLockProofTest {
    private class Rig(partner: Boolean = false) {
        var stored = Enrolment(
            deviceId = Bytes(ByteArray(16) { 1 }),
            ownerKeys = listOf(Bytes(ByteArray(32) { 2 })),
            config = Config.DEFAULT.toJson(),
            ownerSecret = HASHER.create(SecretKind.PIN, OWNER_PIN),
            partnerKeys = if (partner) listOf(Bytes(ByteArray(32) { 3 })) else emptyList(),
            partnerSecret = if (partner) HASHER.create(SecretKind.PIN, PARTNER_PIN) else null,
        )
        val events = mutableListOf<Pair<String, Map<String, Json>>>()
        private var pending: Pending? = null
        private val clock = object : Clock {
            override fun wallMs() = 1_800_000_000_000
            override fun elapsedMs() = 1_000L
            override fun bootCount() = 1L
        }
        private val engine = DelayEngine(
            object : PendingStore {
                override fun loadPending() = pending
                override fun savePending(pending: Pending?) {
                    this@Rig.pending = pending
                }
            },
            clock,
        )
        private val effects = object : Effects {
            override fun enforce() = true
            override fun exit() = Unit
            override fun checkUpdate(apk: ByteArray): String? = null
            override fun stageUpdate(apk: ByteArray) = false
            override fun installUpdate(sha256: Bytes) = false
            override fun discardUpdate() = Unit
        }
        val processor = BundleProcessor(
            object : EnrolmentStore {
                override fun load() = stored
                override fun save(enrolment: Enrolment) {
                    stored = enrolment
                }
            },
            { Lifecycle.ARMED }, clock::wallMs, engine, effects,
            log = { kind, data -> events += kind to data }, clock = clock, hasher = HASHER,
        )

        fun turnOn() = assertEquals(SecretCheck.Right, processor.turnOnScreenLock(OWNER_PIN))

        /** An exit that nobody signed, as `quitlock exit request --draft` sends it. */
        fun sendDraftExit() {
            val payload = Json.Obj(
                mapOf(
                    "body" to Json.Obj(emptyMap()), "device_id" to Json.Str(stored.deviceId!!.toHex()), "type" to Json.Str("exit"),
                    "seq" to Json.Num(clock.wallMs()), "expires" to Json.Num(clock.wallMs() + 1_000_000), "v" to Json.Num(1),
                )
            )
            assertTrue(processor.process(Envelope.encode(CanonicalJson.encode(payload), emptyList())).waiting)
        }

        fun steps(kind: String) = events.filter { it.first == kind }.map { (it.second["step"] as Json.Str).value }
    }

    private val notSet = Approval.Refused(SecretCheck.NotSet)

    @Test
    fun itApprovesNothingUntilTheOwnerTurnsItOn() {
        val rig = Rig()
        rig.sendDraftExit()
        assertEquals(notSet, rig.processor.approveWaiting(Role.OWNER, ScreenLock))
        assertEquals(SecretCheck.NotSet, rig.processor.checkOwner(ScreenLock))
        assertEquals(SecretChange.Refused(SecretCheck.NotSet), rig.processor.removeSecret(Role.OWNER, ScreenLock))
        rig.processor.cancelWaiting()
        assertEquals(notSet, rig.processor.requestExitOnPhone(ScreenLock))
        assertEquals(notSet, rig.processor.proposeConfigOnPhone(TIGHTER, ScreenLock))
        assertNull(rig.stored.waiting)
    }

    @Test
    fun turningItOnTakesTheOwnersOwnSecretAndCountsWrongTries() {
        val rig = Rig(partner = true)
        assertEquals(SecretCheck.Wrong(0), rig.processor.turnOnScreenLock(PARTNER_PIN))
        repeat(3) { rig.processor.turnOnScreenLock("000000") }
        assertEquals(SecretCheck.Wrong(30_000), rig.processor.turnOnScreenLock("000000"))
        assertTrue(rig.processor.turnOnScreenLock(OWNER_PIN) is SecretCheck.Locked)
        assertFalse(rig.stored.ownerScreenLock)
        assertEquals(emptyList(), rig.steps("screen_lock"))

        val none = Rig()
        none.stored = none.stored.copy(ownerSecret = null)
        assertEquals(SecretCheck.NotSet, none.processor.turnOnScreenLock(OWNER_PIN))
        assertFalse(none.stored.ownerScreenLock)
    }

    /** The same answer as with the PIN, for everything the owner approves on the phone, alone and with a partner. */
    @Test
    fun onceOnItIsWorthExactlyWhatThePinIs() {
        val looser = Config.DEFAULT.copy(forceSafeSearch = !Config.DEFAULT.forceSafeSearch).toJson()
        val actions = mapOf<String, (Rig, Proof) -> Any>(
            "check" to { rig, proof -> rig.processor.checkOwner(proof) },
            "approve" to { rig, proof ->
                rig.sendDraftExit()
                rig.processor.approveWaiting(Role.OWNER, proof)
            },
            "exit" to { rig, proof -> rig.processor.requestExitOnPhone(proof) },
            "tighten" to { rig, proof -> rig.processor.proposeConfigOnPhone(TIGHTER, proof) },
            "loosen" to { rig, proof -> rig.processor.proposeConfigOnPhone(looser, proof) },
            "remove the secret" to { rig, proof -> rig.processor.removeSecret(Role.OWNER, proof) },
        )
        for (partner in listOf(false, true)) for ((name, action) in actions) {
            fun run(proof: Proof) = Rig(partner).let { rig ->
                rig.turnOn()
                action(rig, proof) to rig.stored.copy(ownerSecret = null, partnerSecret = null)
            }
            assertEquals(run(Proof.Secret(OWNER_PIN)), run(ScreenLock), "$name, partner: $partner")
        }
    }

    @Test
    fun itIsNeverAPartnersApproval() {
        val rig = Rig(partner = true)
        rig.turnOn()
        assertTrue((rig.processor.requestExitOnPhone(ScreenLock) as Approval.Done).result.waiting)
        assertEquals(notSet, rig.processor.approveWaiting(Role.PARTNER, ScreenLock))
        assertEquals(setOf(Role.PARTNER), rig.processor.waitingInfo()?.needs)
        assertEquals(SecretChange.Refused(SecretCheck.NotSet), rig.processor.removeSecret(Role.PARTNER, ScreenLock))
    }

    @Test
    fun theHistorySaysHowItWasApproved() {
        val rig = Rig()
        rig.turnOn()
        rig.sendDraftExit()
        rig.processor.approveWaiting(Role.OWNER, ScreenLock)
        val approved = rig.events.single { it.first == "waiting" && it.second["step"] == Json.Str("approved") }.second
        assertEquals(Json.Str("phone"), approved["via"], "what released programs read")
        assertEquals(Json.Str("screen_lock"), approved["with"])

        val typed = Rig()
        typed.processor.requestExitOnPhone(Proof.Secret(OWNER_PIN))
        assertTrue(typed.events.none { "with" in it.second })
    }

    @Test
    fun itEndsWithTheSecretItStandsInFor() {
        val rig = Rig()
        rig.turnOn()
        rig.processor.removeSecret(Role.OWNER, Proof.Secret(OWNER_PIN))
        assertFalse(rig.stored.ownerScreenLock)
        assertEquals(listOf("on", "off"), rig.steps("screen_lock"))
        assertEquals(Json.Str("secret"), rig.events.last { it.first == "screen_lock" }.second["why"])
        // A partner's secret is nothing to do with it.
        val partnered = Rig(partner = true)
        partnered.turnOn()
        partnered.processor.removeSecret(Role.PARTNER, Proof.Secret(PARTNER_PIN))
        assertTrue(partnered.stored.ownerScreenLock)
    }

    @Test
    fun turningItOffNeedsNothingAndIsSaidOnce() {
        val rig = Rig()
        rig.turnOn()
        assertTrue(rig.processor.people().ownerScreenLock)
        repeat(2) { rig.processor.turnOffScreenLock(ScreenLockOff.LOCK_REMOVED) }
        assertFalse(rig.processor.people().ownerScreenLock)
        assertEquals(listOf("on", "off"), rig.steps("screen_lock"))
        assertEquals(SecretCheck.Right, rig.processor.checkOwner(Proof.Secret(OWNER_PIN)))
    }

    private companion object {
        /** Real Argon2id, at parameters small enough for unit tests. */
        val HASHER = SecretHasher(memoryKib = 8, iterations = 1)
        const val OWNER_PIN = "246810"
        const val PARTNER_PIN = "135799"
        val TIGHTER = Config.DEFAULT.copy(appBlocklist = setOf("com.example.app")).toJson()
    }
}
