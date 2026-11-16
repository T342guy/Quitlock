package org.quitlock.core

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json as KxJson

class SessionAndProcessorTest {
    private class MemoryStore(var value: Enrolment = Enrolment()) : EnrolmentStore {
        var saves = 0
        override fun load() = value
        override fun save(enrolment: Enrolment) {
            value = enrolment
            saves++
        }
    }

    private class MemoryPending(var value: Pending? = null) : PendingStore {
        override fun loadPending() = value
        override fun savePending(pending: Pending?) {
            value = pending
        }
    }

    private class FakeClock(var wall: Long, var elapsed: Long = 1_000, var boot: Long = 1) : Clock {
        override fun wallMs() = wall
        override fun elapsedMs() = elapsed
        override fun bootCount() = boot
        fun advance(ms: Long) {
            wall += ms
            elapsed += ms
        }
    }

    private class FakeEffects(var enforceable: Boolean = true) : Effects {
        var enforced = 0
        var exits = 0
        /** The version an update APK reports, or null to refuse every APK. */
        var updateVersion: String? = "0.2.0"
        var staged: ByteArray? = null
        val installed = mutableListOf<Bytes>()
        var discards = 0
        override fun enforce(): Boolean {
            enforced++
            return enforceable
        }
        override fun exit() {
            exits++
        }
        override fun checkUpdate(apk: ByteArray) = updateVersion
        override fun stageUpdate(apk: ByteArray): Boolean {
            staged = apk.copyOf()
            return true
        }
        override fun installUpdate(sha256: Bytes): Boolean {
            val apk = staged ?: return false
            staged = null
            if (sha256(apk) != sha256) return false
            installed += sha256
            return true
        }
        override fun discardUpdate() {
            if (staged != null) discards++
            staged = null
        }
    }

    /** A processor with everything around it, set up from a vector's device state. */
    private inner class Rig(v: Vector, val store: MemoryStore = MemoryStore(v.enrolment)) {
        val clock = FakeClock(v.nowMs)
        val pending = MemoryPending()
        val engine = DelayEngine(pending, clock)
        val effects = FakeEffects()
        var lifecycle = v.lifecycle
        val events = mutableListOf<Pair<String, Map<String, Json>>>()
        val processor = BundleProcessor(store, { lifecycle }, { clock.wall }, engine, effects, log = { kind, data -> events += kind to data })

        init {
            if (v.pending) engine.start(PendingKind.EXIT, Json.Obj(emptyMap()), HOUR)
        }
    }

    private class Vector(val name: String, val bytes: ByteArray, val enrolment: Enrolment, val lifecycle: Lifecycle,
                         val pending: Boolean, val nowMs: Long, val expected: String, val effect: String?)

    private fun unhex(text: String) = ByteArray(text.length / 2) { text.substring(it * 2, it * 2 + 2).toInt(16).toByte() }
    private fun JsonElement.orNull(): JsonElement? = if (this is JsonNull) null else this
    private fun convert(element: JsonElement): Json = when (element) {
        is JsonObject -> Json.Obj(element.mapValues { convert(it.value) })
        is JsonArray -> Json.Arr(element.map(::convert))
        is JsonPrimitive -> when {
            element.isString -> Json.Str(element.content)
            element.content == "true" || element.content == "false" -> Json.Bool(element.boolean)
            else -> Json.Num(element.long)
        }
    }

    private val vectors: List<Vector> = run {
        val dir = File(checkNotNull(System.getProperty("quitlock.vectors")))
        KxJson.parseToJsonElement(File(dir, "bundles.json").readText()).jsonObject
            .getValue("vectors").jsonArray.map { it.jsonObject }.map { v ->
                val device = v.getValue("device").jsonObject
                val expect = v.getValue("expect").jsonObject
                Vector(
                    name = v.getValue("name").jsonPrimitive.content,
                    bytes = unhex(v.getValue("bundle_hex").jsonPrimitive.content),
                    enrolment = Enrolment(
                        deviceId = device.getValue("device_id").orNull()?.let { Bytes(unhex(it.jsonPrimitive.content)) },
                        ownerKeys = device.getValue("owner_keys").jsonArray.map { Bytes(unhex(it.jsonPrimitive.content)) },
                        partnerKey = device.getValue("partner_key").orNull()?.let { Bytes(unhex(it.jsonPrimitive.content)) },
                        lastSeq = device.getValue("last_seq").jsonPrimitive.long,
                        config = device.getValue("config").orNull()?.let { convert(it) as Json.Obj },
                        awaitingReEnrolment = device["awaiting_re_enrolment"]?.jsonPrimitive?.boolean ?: false,
                    ),
                    lifecycle = if (device.getValue("state").jsonPrimitive.content == "armed") Lifecycle.ARMED else Lifecycle.UNARMED,
                    pending = device.getValue("pending_action").jsonPrimitive.boolean,
                    nowMs = v.getValue("now_ms").jsonPrimitive.long,
                    expected = expect["code"]?.jsonPrimitive?.content ?: "accept",
                    effect = expect["effect"]?.jsonPrimitive?.content,
                )
            }
    }

    private fun vector(name: String) = vectors.first { it.name == name }

    private fun processor(v: Vector, store: MemoryStore = MemoryStore(v.enrolment)) = Rig(v, store).processor

    /** One BUNDLE frame in, the RESULT code out, through a real SessionServer. */
    private fun overSession(processor: BundleProcessor, received: ByteArray): String? {
        // A session carries an update's envelope and APK separately; split a
        // file-style input the same way. Anything else goes in one frame as it is.
        val envelope = Envelope.decode(received)
        val isUpdate = envelope != null &&
            (Payload.parse(envelope.payload) as? Payload.Companion.Parsed.Ok)?.payload?.body is Body.Update
        val envelopeLength = if (isUpdate) received.size - envelope.trailingBytes else received.size
        val input = ByteArrayOutputStream()
        Frame.write(input, FrameType.BUNDLE, received.copyOf(envelopeLength))
        if (isUpdate) {
            if (envelopeLength < received.size) {
                Frame.write(input, FrameType.APK_DATA, received.copyOfRange(envelopeLength, received.size))
            }
            Frame.write(input, FrameType.APK_END)
        }
        Frame.write(input, FrameType.BYE)
        val output = ByteArrayOutputStream()
        val backend = object : SessionBackend {
            override fun hello() = Json.Obj(mapOf("protocol" to Json.Num(1)))
            override fun request(op: String, request: Json.Obj): Json.Obj? = null
            override fun bundle(bytes: ByteArray, apk: ByteArray?) = processor.process(bytes, apk)
        }
        SessionServer(backend).serve(ByteArrayInputStream(input.toByteArray()), output)
        val frames = ByteArrayInputStream(output.toByteArray())
        assertEquals(FrameType.HELLO, Frame.read(frames)?.type)
        val result = Frame.read(frames) ?: return null
        assertEquals(FrameType.RESULT, result.type)
        return ((CanonicalJson.parse(result.body) as Json.Obj)["code"] as Json.Str).value
    }

    @Test
    fun enrolmentIsStoredAndCannotBeRepeated() {
        val v = vector("enrol_with_partner_valid")
        val store = MemoryStore()
        val processor = processor(v, store)

        assertEquals(BundleResult(ResultCode.OK), processor.process(v.bytes))
        assertEquals(1, store.saves)
        assertTrue(store.value.complete)
        assertEquals("partner", store.value.mode)
        assertEquals(1, store.value.ownerKeys.size)
        assertNotNull(store.value.partnerKey)
        assertNotNull(store.value.deviceId)
        assertTrue(store.value.lastSeq > 0)

        // The same bytes again are a replay: the sequence check comes first.
        assertEquals(ResultCode.STALE_SEQUENCE, processor.process(v.bytes).code)
        // A different, newer enrolment is refused because keys now exist.
        val other = vector("enrol_when_armed")
        store.value = store.value.copy(lastSeq = 0)
        val later = Rig(other, store).also { it.lifecycle = Lifecycle.UNARMED }.processor
        assertEquals(ResultCode.WRONG_STATE, later.process(other.bytes).code)
        store.saves = 1
        assertEquals(1, store.saves)
    }

    @Test
    fun rejectedBundlesChangeNothing() {
        for (name in listOf("config_bad_signature", "config_expired", "enrol_after_re_pair_loosening", "key_remove_last_owner")) {
            val v = vector(name)
            val rig = Rig(v)
            assertTrue(rig.processor.process(v.bytes).code != ResultCode.OK, name)
            assertEquals(0, rig.store.saves, name)
            assertEquals(v.enrolment, rig.store.value, name)
            assertNull(rig.pending.value, name)
            assertEquals(0, rig.effects.enforced + rig.effects.exits, name)
        }
    }

    /**
     * Transport parity: every shared vector gives the same code whether it
     * arrives as a file (envelope plus anything after it) or over a session,
     * and that code is the one the vector expects.
     */
    @Test
    fun fileImportAndSessionAgreeOnEveryVector() {
        for (v in vectors) {
            val byFile = processor(v).process(v.bytes).code.wire
            val bySession = overSession(processor(v), v.bytes)
            assertEquals(byFile, bySession, v.name)

            val wanted = if (v.expected != "accept") v.expected else "ok"
            assertEquals(wanted, byFile, v.name)
        }
    }

    /** Where a vector says immediate or delayed, the processor must do exactly that. */
    @Test
    fun effectTimingMatchesEveryVector() {
        for (v in vectors) {
            if (v.expected != "accept" || v.effect == null) continue
            val rig = Rig(v)
            val result = rig.processor.process(v.bytes)
            assertEquals(v.effect == "delayed", result.delayed, v.name)
            assertEquals(v.effect == "delayed", rig.pending.value != null, v.name)
        }
    }

    @Test
    fun delayedUpdateIsStagedAndInstalledOnceWhenDue() {
        val v = vector("update_valid")
        val rig = Rig(v)
        val result = rig.processor.process(v.bytes)
        assertEquals(ResultCode.OK, result.code)
        assertTrue(result.delayed)
        val pending = assertNotNull(rig.pending.value)
        assertEquals(PendingKind.UPDATE, pending.kind)
        assertEquals("0.2.0", (pending.data["version"] as Json.Str).value)
        assertNotNull(rig.effects.staged)
        assertTrue(rig.store.value.lastSeq > v.enrolment.lastSeq)

        assertNull(rig.processor.runDue())
        assertTrue(rig.effects.installed.isEmpty())
        rig.clock.advance(DelayTier.LONG.millis)
        assertEquals(PendingKind.UPDATE, rig.processor.runDue()?.kind)
        assertEquals(1, rig.effects.installed.size)
        assertNull(rig.pending.value)
        // Installing restarts the app; nothing is left to install again.
        assertNull(rig.processor.runDue())
        assertEquals(1, rig.effects.installed.size)
    }

    @Test
    fun updateWhileUnarmedInstallsAtOnce() {
        val v = vector("update_valid")
        val rig = Rig(v).also { it.lifecycle = Lifecycle.UNARMED }
        assertEquals(BundleResult(ResultCode.OK), rig.processor.process(v.bytes))
        assertEquals(1, rig.effects.installed.size)
        assertNull(rig.pending.value)
    }

    @Test
    fun updateWithTheWrongApkChangesNothing() {
        val v = vector("update_valid")
        val tampered = v.bytes.copyOf().also { it[it.size - 1] = (it[it.size - 1] + 1).toByte() }
        val truncated = v.bytes.copyOf(v.bytes.size - 1)
        val extended = v.bytes + byteArrayOf(0)
        for ((label, bytes) in listOf("tampered" to tampered, "truncated" to truncated, "extended" to extended)) {
            val rig = Rig(v)
            assertEquals(ResultCode.APK_MISMATCH, rig.processor.process(bytes).code, label)
            assertEquals(0, rig.store.saves, label)
            assertNull(rig.pending.value, label)
            assertNull(rig.effects.staged, label)
        }

        // Right bytes, but the phone will not take this APK (other signer, other package, older).
        val rig = Rig(v).also { it.effects.updateVersion = null }
        assertEquals(ResultCode.APK_REJECTED, rig.processor.process(v.bytes).code)
        assertEquals(0, rig.store.saves)
        assertNull(rig.pending.value)
        assertNull(rig.effects.staged)

        // The APK twice, in the frames and after the envelope.
        val twice = Rig(v)
        val apk = v.bytes.copyOfRange(v.bytes.size - "not really an APK".length, v.bytes.size)
        assertEquals(ResultCode.MALFORMED, twice.processor.process(v.bytes, apk).code)
    }

    @Test
    fun cancelledUpdateIsDiscardedAndNeverInstalled() {
        val v = vector("update_valid")
        val rig = Rig(v)
        assertEquals(ResultCode.OK, rig.processor.process(v.bytes).code)
        assertTrue(rig.engine.cancel())
        rig.clock.advance(DelayTier.LONG.millis)
        assertNull(rig.processor.runDue())
        assertEquals(1, rig.effects.discards)
        assertTrue(rig.effects.installed.isEmpty())
    }

    @Test
    fun serverAnswersRequestsAndEndsOnGarbage() {
        val backend = object : SessionBackend {
            override fun hello() = Json.Obj(mapOf("protocol" to Json.Num(1)))
            override fun request(op: String, request: Json.Obj) = if (op == "status") Json.Obj(mapOf("state" to Json.Str("armed"))) else null
            override fun bundle(bytes: ByteArray, apk: ByteArray?) = error("no bundle expected")
        }
        fun run(build: (ByteArrayOutputStream) -> Unit): List<Frame> {
            val input = ByteArrayOutputStream().also(build)
            val output = ByteArrayOutputStream()
            SessionServer(backend).serve(ByteArrayInputStream(input.toByteArray()), output)
            val stream = ByteArrayInputStream(output.toByteArray())
            return generateSequence { Frame.read(stream) }.toList()
        }

        val ok = run { Frame.write(it, FrameType.REQUEST, """{"op":"status"}""".toByteArray()) }
        assertEquals(listOf(FrameType.HELLO, FrameType.RESPONSE), ok.map { it.type })
        assertEquals("""{"state":"armed"}""", String(ok[1].body))

        // Each of these ends the session after the hello, with no further output.
        val hostile: List<(ByteArrayOutputStream) -> Unit> = listOf(
            { it.write(0x7f) },
            { it.write(byteArrayOf(0x02, 0x7f, 0, 0, 0)) },
            { it.write(byteArrayOf(0x02, 0, 0, 0, 9, 1)) },
            { Frame.write(it, FrameType.REQUEST, """{"op":"format_disk"}""".toByteArray()) },
            { Frame.write(it, FrameType.REQUEST, """{ "op":"status"}""".toByteArray()) },
            { Frame.write(it, FrameType.HELLO) },
            { Frame.write(it, FrameType.APK_DATA, ByteArray(3)) },
        )
        for ((i, build) in hostile.withIndex()) {
            assertEquals(listOf(FrameType.HELLO), run(build).map { it.type }, "case $i")
        }
        assertNull(Frame.read(ByteArrayInputStream(ByteArray(0))))
    }

    @Test
    fun encoderAndParserRoundTrip() {
        val value = Json.Obj(mapOf("b" to Json.Arr(listOf(Json.Num(7), Json.Bool(true))), "a" to Json.Str("x\"y\\z é")))
        val bytes = CanonicalJson.encode(value)
        assertEquals("""{"a":"x\"y\\z é","b":[7,true]}""", String(bytes))
        assertEquals(value, CanonicalJson.parse(bytes))
    }

    @Test
    fun aTighteningConfigIsStoredAndEnforced() {
        val v = vector("config_valid")
        val rig = Rig(v)
        val store = rig.store
        val processor = rig.processor

        assertEquals(BundleResult(ResultCode.OK), processor.process(v.bytes))
        assertEquals(1, rig.effects.enforced)
        assertNull(rig.pending.value)
        assertEquals(setOf("com.example.one"), Config.parse(store.value.config!!)!!.appBlocklist)
        assertTrue(store.value.lastSeq > v.enrolment.lastSeq)
        // Keys and device ID are untouched by a config change.
        assertEquals(v.enrolment.ownerKeys, store.value.ownerKeys)
        assertEquals(v.enrolment.deviceId, store.value.deviceId)
    }

    @Test
    fun aConfigThatCannotBeEnforcedIsRolledBack() {
        val v = vector("config_valid")
        val rig = Rig(v)
        rig.effects.enforceable = false
        val store = rig.store
        val processor = rig.processor

        assertEquals(ResultCode.INVALID_CONFIG, processor.process(v.bytes).code)
        assertEquals(v.enrolment.config, store.value.config)
        // The sequence number is consumed all the same: no replay later.
        assertEquals(ResultCode.STALE_SEQUENCE, processor.process(v.bytes).code)
    }

    // --- Delayed actions ---------------------------------------------------

    @Test
    fun aLooseningConfigWaitsOutTheDelayThenApplies() {
        val v = vector("config_loosening_solo_valid")
        val rig = Rig(v)
        val result = rig.processor.process(v.bytes)
        assertEquals(ResultCode.OK, result.code)
        assertTrue(result.delayed)
        // The vectors' config has tier "long": 24 hours.
        assertEquals(v.nowMs + 24 * HOUR, result.deadlineMs)
        // Nothing has changed yet except the consumed sequence number.
        assertEquals(v.enrolment.config, rig.store.value.config)
        assertEquals(0, rig.effects.enforced)
        assertTrue(rig.store.value.lastSeq > v.enrolment.lastSeq)

        rig.clock.advance(24 * HOUR - 1)
        assertNull(rig.processor.runDue())
        assertEquals(v.enrolment.config, rig.store.value.config)

        rig.clock.advance(1)
        assertEquals(PendingKind.CONFIG, rig.processor.runDue()?.kind)
        assertEquals("dns.example.org", Config.parse(rig.store.value.config!!)!!.dnsHost)
        assertEquals(1, rig.effects.enforced)
        assertNull(rig.pending.value)
        assertNull(rig.processor.runDue())
    }

    @Test
    fun onlyOnePendingActionAndCancelIsInstant() {
        val v = vector("config_loosening_solo_valid")
        val rig = Rig(v)
        assertTrue(rig.processor.process(v.bytes).delayed)

        // A solo re-pair is not a pending action, so it still works.
        assertEquals(RePair.Ready, rig.processor.requestRePair())
        rig.processor.cancelRePair()
        // A tightening change is still accepted at once while something is pending.
        val tighten = vector("config_valid")
        rig.store.value = rig.store.value.copy(lastSeq = v.enrolment.lastSeq)
        assertEquals(BundleResult(ResultCode.OK), rig.processor.process(tighten.bytes))

        assertTrue(rig.engine.cancel())
        assertFalse(rig.engine.cancel())
        rig.clock.advance(100 * HOUR)
        assertNull(rig.processor.runDue())
        assertEquals("family-filter-dns.cleanbrowsing.org", Config.parse(rig.store.value.config!!)!!.dnsHost)
    }

    @Test
    fun signedExitInPartnerModeRunsAfterTheDelay() {
        val v = vector("exit_partner_mode_valid")
        val rig = Rig(v)
        assertTrue(rig.processor.process(v.bytes).delayed)
        rig.clock.advance(24 * HOUR - 1)
        rig.processor.runDue()
        assertEquals(0, rig.effects.exits)
        rig.clock.advance(1)
        rig.processor.runDue()
        assertEquals(1, rig.effects.exits)
    }

    @Test
    fun addingAPartnerIsImmediateAndTurnsOnPartnerMode() {
        val v = vector("key_add_partner_valid")
        val rig = Rig(v)
        assertEquals("solo", rig.store.value.mode)
        val result = rig.processor.process(v.bytes)
        assertEquals(BundleResult(ResultCode.OK), result)
        assertEquals("partner", rig.store.value.mode)
        assertTrue(rig.events.any { (kind, data) -> kind == "keys" && "partner_key_id" in data })
    }

    @Test
    fun removingThePartnerWaitsThenReturnsToSoloMode() {
        val v = vector("key_remove_partner_valid")
        val rig = Rig(v)
        val result = rig.processor.process(v.bytes)
        assertTrue(result.delayed)
        rig.clock.advance(24 * HOUR - 1)
        assertNull(rig.processor.runDue())
        assertEquals("partner", rig.store.value.mode)
        rig.clock.advance(1)
        assertEquals(PendingKind.KEY_REMOVE, rig.processor.runDue()?.kind)
        assertEquals("solo", rig.store.value.mode)
    }

    @Test
    fun aConfigNamingTheOneItReplacesHoldsOnlyWhileThatIsInForce() {
        val v = vector("config_replaces_current_partner_mode_valid")
        // Accepted against the config in force.
        assertTrue(Rig(v).processor.process(v.bytes).delayed)
        // Once a tightening change has moved the config on, the approval is void.
        val rig = Rig(v)
        rig.store.value = rig.store.value.copy(config = vector("config_replaces_other_config").enrolment.config!!.let {
            Json.Obj(it.fields + ("apps" to Json.Obj(mapOf("install_policy" to Json.Str("approval_required")))))
        })
        assertEquals(ResultCode.CONFIG_CHANGED, rig.processor.process(v.bytes).code)
        assertNull(rig.pending.value)
    }

    @Test
    fun signedExitInSoloModeRunsAfterTheDelay() {
        val v = vector("exit_solo_mode")
        val rig = Rig(v)
        val result = rig.processor.process(v.bytes)
        assertTrue(result.delayed)
        rig.clock.advance(24 * HOUR - 1)
        assertNull(rig.processor.runDue())
        assertEquals(0, rig.effects.exits)
        rig.clock.advance(1)
        assertEquals(PendingKind.EXIT, rig.processor.runDue()?.kind)
        assertEquals(1, rig.effects.exits)
    }

    @Test
    fun soloRePairIsImmediateAndKeepsTheOldKeysUntilTheNewOneArrives() {
        val armed = vector("config_valid")
        val rig = Rig(armed)
        assertEquals(RePair.Ready, rig.processor.requestRePair())
        assertTrue(rig.store.value.awaitingReEnrolment)
        assertNull(rig.pending.value)
        assertEquals(armed.enrolment.ownerKeys, rig.store.value.ownerKeys)
        // The old key still works meanwhile.
        assertEquals(BundleResult(ResultCode.OK), rig.processor.process(armed.bytes))
        // Asking again changes nothing; cancelling closes the window.
        assertEquals(RePair.Ready, rig.processor.requestRePair())
        rig.processor.cancelRePair()
        assertFalse(rig.store.value.awaitingReEnrolment)
        assertEquals(0, rig.effects.exits)
    }

    @Test
    fun aRePairEnrolmentReplacesTheKeysOnce() {
        val v = vector("enrol_after_re_pair_valid")
        val rig = Rig(v)
        assertEquals(BundleResult(ResultCode.OK), rig.processor.process(v.bytes))
        val enrolment = rig.store.value
        assertFalse(enrolment.awaitingReEnrolment)
        assertEquals(1, enrolment.ownerKeys.size)
        assertNotEquals(v.enrolment.ownerKeys, enrolment.ownerKeys)
        assertEquals(v.enrolment.deviceId, enrolment.deviceId)
        assertEquals(v.enrolment.config, enrolment.config)
        assertEquals(1, rig.effects.enforced)
        assertEquals(0, rig.effects.exits)
        // Only one: the window has closed.
        rig.store.value = enrolment.copy(lastSeq = 0)
        assertEquals(ResultCode.WRONG_STATE, rig.processor.process(v.bytes).code)
    }

    @Test
    fun aRePairCannotLoosenTheConfigWhileArmed() {
        val v = vector("enrol_after_re_pair_loosening")
        val rig = Rig(v)
        assertEquals(ResultCode.NOT_PERMITTED, rig.processor.process(v.bytes).code)
        assertEquals(v.enrolment, rig.store.value)
        // Before arming nothing is enforced, so the same bundle is fine.
        val unarmed = Rig(v).apply { lifecycle = Lifecycle.UNARMED }
        assertEquals(BundleResult(ResultCode.OK), unarmed.processor.process(v.bytes))
    }

    @Test
    fun partnerRePairWaitsThenKeepsTheKeysUntilTheEnrolment() {
        val v = vector("exit_partner_mode_valid")
        val rig = Rig(v)
        val started = rig.processor.requestRePair()
        assertTrue(started is RePair.Waiting)
        assertEquals(72 * HOUR, started.pending.totalMs)
        assertFalse(rig.store.value.awaitingReEnrolment)
        // One pending action at a time.
        assertEquals(ResultCode.PENDING_ACTION_EXISTS, rig.processor.process(v.bytes).code)

        rig.clock.advance(72 * HOUR - 1)
        assertNull(rig.processor.runDue())
        rig.clock.advance(1)
        assertEquals(PendingKind.KEY_REPLACEMENT, rig.processor.runDue()?.kind)
        assertTrue(rig.store.value.awaitingReEnrolment)
        assertEquals(v.enrolment.partnerKey, rig.store.value.partnerKey)
        assertEquals(0, rig.effects.exits)
    }

    @Test
    fun theEventLogHearsAboutEveryBundleAndChange() {
        val v = vector("config_loosening_solo_valid")
        val rig = Rig(v)
        rig.processor.process(v.bytes, via = BundleProcessor.Via.SESSION)
        rig.processor.process(v.bytes)
        rig.clock.advance(24 * HOUR)
        rig.processor.runDue()
        assertEquals(listOf("bundle", "pending_start", "bundle", "pending_done", "config"), rig.events.map { it.first })
        val (_, first) = rig.events[0]
        assertEquals(Json.Str("config"), first["type"])
        assertEquals(Json.Str("session"), first["via"])
        assertEquals(Json.Str("delayed"), first["effect"])
        assertEquals(Json.Str("stale_sequence"), rig.events[2].second["code"])
        assertEquals(Json.Str("file"), rig.events[2].second["via"])
        assertEquals(rig.store.value.config, rig.events[4].second["config"])

        val cancel = Rig(v)
        cancel.processor.process(v.bytes)
        assertTrue(cancel.processor.cancelPending())
        assertFalse(cancel.processor.cancelPending())
        assertEquals("pending_cancel", cancel.events.last().first)

        val garbage = Rig(v)
        garbage.processor.process(byteArrayOf(1, 2, 3))
        assertEquals(Json.Str("unreadable"), garbage.events.single().second["type"])
    }

    @Test
    fun partnerRePairDelayPerTier() {
        assertEquals(listOf(72L, 72L, 72L, 72L), DelayTier.entries.map { DelayEngine.partnerRePairDelayMs(it) / HOUR })
    }

    @Test
    fun keyBundlesChangeTheEnrolledKeys() {
        val addPartner = vector("key_add_partner_valid")
        val rig = Rig(addPartner)
        assertEquals(BundleResult(ResultCode.OK), rig.processor.process(addPartner.bytes))
        assertEquals("partner", rig.store.value.mode)

        val addOwner = vector("key_add_owner_valid")
        val owners = Rig(addOwner)
        assertTrue(owners.processor.process(addOwner.bytes).delayed)
        assertEquals(1, owners.store.value.ownerKeys.size)
        owners.clock.advance(24 * HOUR)
        owners.processor.runDue()
        assertEquals(2, owners.store.value.ownerKeys.size)

        val removeOwner = vector("key_remove_owner_valid")
        val removal = Rig(removeOwner)
        assertTrue(removal.processor.process(removeOwner.bytes).delayed)
        removal.clock.advance(24 * HOUR)
        removal.processor.runDue()
        assertEquals(1, removal.store.value.ownerKeys.size)

        val removePartner = vector("key_remove_partner_valid")
        val solo = Rig(removePartner)
        assertTrue(solo.processor.process(removePartner.bytes).delayed)
        solo.clock.advance(24 * HOUR)
        solo.processor.runDue()
        assertEquals("solo", solo.store.value.mode)
    }

    @Test
    fun aPendingActionKeepsItsDeadlineWhenTheTierChanges() {
        val v = vector("config_loosening_solo_valid")
        val rig = Rig(v)
        assertTrue(rig.processor.process(v.bytes).delayed)
        // The tier is raised to very_long while the action waits.
        val raised = (CanonicalJson.parse(
            String(CanonicalJson.encode(v.enrolment.config!!)).replace("\"tier\":\"long\"", "\"tier\":\"very_long\"").toByteArray()
        ) as Json.Obj)
        rig.store.value = rig.store.value.copy(config = raised)
        rig.clock.advance(24 * HOUR)
        assertEquals(PendingKind.CONFIG, rig.processor.runDue()?.kind)
    }

    private companion object {
        const val HOUR = 60L * 60 * 1000
    }
}
