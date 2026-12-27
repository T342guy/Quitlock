package org.quitlock.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class StoredEnrolmentTest {
    private val now = 1_800_000_000_000L
    private val owner = Bytes(ByteArray(32) { 7 })
    private val partner = Bytes(ByteArray(32) { 9 })
    private val config = Config.DEFAULT.copy(delayTier = DelayTier.VERY_LONG, appBlocklist = setOf("com.example.app")).toJson()
    private val whole = Enrolment(
        deviceId = Bytes(ByteArray(16) { 1 }),
        ownerKeys = listOf(owner),
        partnerKeys = listOf(partner),
        rule = Rule(1, 1, 0),
        lastSeq = 1_700_000_000_000L,
        config = config,
        ownerSecret = PhoneSecret(SecretKind.PIN, Bytes(ByteArray(16) { 2 }), Bytes(ByteArray(32) { 3 }), 19456, 2),
    )

    private fun decode(values: Map<String, Any?>) = StoredEnrolment.decode(values.filterValues { it != null }, now)

    @Test
    fun whatIsStoredReadsBackTheSame() {
        val back = decode(StoredEnrolment.encode(whole))
        assertEquals(emptyList(), back.damaged)
        assertEquals(whole, back.enrolment)
        assertFalse(back.enrolment.damaged)
    }

    @Test
    fun theScreenLockIsOffUnlessStoredBesideTheSecretItStandsInFor() {
        // As a version from before it existed stored it.
        assertFalse(decode(StoredEnrolment.encode(whole)).enrolment.ownerScreenLock)
        assertTrue(decode(StoredEnrolment.encode(whole.copy(ownerScreenLock = true))).enrolment.ownerScreenLock)
        assertFalse(decode(StoredEnrolment.encode(whole.copy(ownerScreenLock = true, ownerSecret = null))).enrolment.ownerScreenLock)
        val people = """{"owner_screen_lock":"yes","owner_secret":${String(CanonicalJson.encode(PeopleCodec.secret(whole.ownerSecret!!)))}}"""
        val odd = decode(StoredEnrolment.encode(whole) + (StoredEnrolment.PEOPLE to people)).enrolment
        assertEquals(whole.ownerSecret, odd.ownerSecret)
        assertFalse(odd.ownerScreenLock)
    }

    @Test
    fun aLeftoverSinglePartnerKeyIsDamageAndIsCleared() {
        // Stored by a development build that had one partner key, never released.
        val values = StoredEnrolment.encode(whole.copy(partnerKeys = emptyList(), rule = null)).toMutableMap()
        values.remove(StoredEnrolment.PARTNER_KEYS)
        values[StoredEnrolment.PARTNER_KEY] = partner.toHex()
        val back = decode(values)
        assertEquals(listOf(StoredEnrolment.PARTNER_KEY), back.damaged)
        assertEquals(emptyList(), back.enrolment.partnerKeys)
        // Damage assumes a partner, so nothing is looser than before.
        assertTrue(back.enrolment.damaged)
        assertEquals(null, StoredEnrolment.encode(back.enrolment)[StoredEnrolment.PARTNER_KEY])
    }

    @Test
    fun nothingStoredIsNotDamage() {
        val back = decode(emptyMap())
        assertEquals(emptyList(), back.damaged)
        assertEquals(Enrolment(), back.enrolment)
        assertTrue(back.empty)
    }

    @Test
    fun everyDamagedValueIsReplacedByTheStrictOneAndNamed() {
        val values = StoredEnrolment.encode(whole).toMutableMap()
        values[StoredEnrolment.DEVICE_ID] = "not hex"
        values[StoredEnrolment.PARTNER_KEYS] = "abc"
        values[StoredEnrolment.RULE] = "{\"delayed\":"
        values[StoredEnrolment.LAST_SEQ] = "12" // Wrong type.
        values[StoredEnrolment.CONFIG] = "{\"schema\":"
        values[StoredEnrolment.PEOPLE] = "[1,2"
        val back = decode(values)
        assertEquals(
            listOf(
                StoredEnrolment.DEVICE_ID, StoredEnrolment.PARTNER_KEYS, StoredEnrolment.RULE,
                StoredEnrolment.LAST_SEQ, StoredEnrolment.CONFIG, StoredEnrolment.PEOPLE,
            ),
            back.damaged,
        )
        val e = back.enrolment
        assertEquals(null, e.deviceId)
        assertEquals(emptyList(), e.partnerKeys)
        // No bundle signed before the damage can be replayed.
        assertEquals(now, e.lastSeq)
        // The defaults, which are what the phone enforces without a config.
        assertEquals(Config.DEFAULT, Config.parse(e.config!!))
        assertEquals(null, e.ownerSecret)
        // Intact values are kept.
        assertEquals(listOf(owner), e.ownerKeys)
        assertTrue(e.damaged)
    }

    @Test
    fun aValidJsonThatIsNotAConfigIsDamage() {
        val values = StoredEnrolment.encode(whole).toMutableMap()
        values[StoredEnrolment.CONFIG] = "{\"schema\":2}"
        assertEquals(listOf(StoredEnrolment.CONFIG), decode(values).damaged)
    }

    @Test
    fun aDamagedOwnerKeyIsDroppedAndTheRestKept() {
        val values = StoredEnrolment.encode(whole).toMutableMap()
        values[StoredEnrolment.OWNER_KEYS] = owner.toHex() + ",zz"
        val back = decode(values)
        assertEquals(listOf(StoredEnrolment.OWNER_KEYS), back.damaged)
        assertEquals(listOf(owner), back.enrolment.ownerKeys)
    }

    @Test
    fun theMarkerLastsUntilANewEnrolment() {
        // Saved again after damage: nothing is unreadable now, but the marker stays.
        val salvaged = whole.copy(damaged = true)
        val back = decode(StoredEnrolment.encode(salvaged))
        assertEquals(emptyList(), back.damaged)
        assertTrue(back.enrolment.damaged)
        // An enrolment builds a new Enrolment, without it.
        assertFalse(decode(StoredEnrolment.encode(Enrolment(ownerKeys = listOf(owner)))).enrolment.damaged)
    }

    @Test
    fun theDefaultConfigRoundTrips() {
        assertEquals(Config.DEFAULT, Config.parse(Config.DEFAULT.toJson()))
        val full = Config.DEFAULT.copy(
            appAllowlist = setOf("a.b"), browserAllowlist = setOf("c.d"), urlAllowlist = setOf("x.org"),
            urlBlocklist = setOf("y.org"), installPolicy = InstallPolicy.APPROVAL_REQUIRED,
        )
        assertEquals(full, Config.parse(full.toJson()))
    }

    // --- Damaged state reads as the strictest case --------------------------

    @Test
    fun damagedStateCountsAsPartnerMode() {
        val state = DeviceState(Lifecycle.ARMED, null, listOf(owner), emptyList(), 0, false, config, damaged = true)
        assertTrue(state.partnerMode)
        assertFalse(state.copy(damaged = false).partnerMode)
    }

    @Test
    fun aRePairOfDamagedStateWaitsAsInPartnerMode() {
        val store = object : EnrolmentStore {
            var value = whole.copy(partnerKeys = emptyList(), rule = null, ownerSecret = null, damaged = true)
            override fun load() = value
            override fun save(enrolment: Enrolment) {
                value = enrolment
            }
        }
        val clock = object : Clock {
            override fun wallMs() = now
            override fun elapsedMs() = 1_000L
            override fun bootCount() = 1L
        }
        val pendingStore = object : PendingStore {
            var value: Pending? = null
            override fun loadPending() = value
            override fun savePending(pending: Pending?) {
                value = pending
            }
        }
        val engine = DelayEngine(pendingStore, clock)
        val effects = object : Effects {
            override fun enforce() = true
            override fun exit() = Unit
            override fun checkUpdate(apk: ByteArray): String? = null
            override fun stageUpdate(apk: ByteArray) = false
            override fun installUpdate(sha256: Bytes) = false
            override fun discardUpdate() = Unit
        }
        val processor = BundleProcessor(store, { Lifecycle.ARMED }, { now }, engine, effects, clock = clock)
        val result = processor.requestRePair()
        assertTrue(result is RePair.Waiting, "got $result")
        assertEquals(72L * 60 * 60 * 1000, result.pending.totalMs)
    }
}
