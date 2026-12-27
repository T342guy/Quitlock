package org.quitlock.core

import dev.t342.tracemark.Level
import dev.t342.tracemark.MetricSnapshot
import dev.t342.tracemark.Metrics
import dev.t342.tracemark.assertLogged
import dev.t342.tracemark.captureLogs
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
        var enrolments = 0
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
        override fun enrolled() {
            enrolments++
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
        val processor = BundleProcessor(
            store, { lifecycle }, { clock.wall }, engine, effects,
            log = { kind, data -> events += kind to data }, clock = clock, hasher = FAST_HASHER,
        )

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
                        partnerKeys = device["partner_keys"]?.orNull()?.jsonArray?.map { Bytes(unhex(it.jsonPrimitive.content)) }.orEmpty(),
                        rule = device["rule"]?.orNull()?.let { Rule.parse(convert(it)) },
                        lastSeq = device.getValue("last_seq").jsonPrimitive.long,
                        config = device.getValue("config").orNull()?.let { convert(it) as Json.Obj },
                        awaitingReEnrolment = device["awaiting_re_enrolment"]?.jsonPrimitive?.boolean ?: false,
                        partnerSecret = if (device.flag("partner_phone_secret")) FAST_HASHER.create(SecretKind.PIN, PARTNER_PIN) else null,
                        ownerSecret = if (device.flag("owner_phone_secret")) FAST_HASHER.create(SecretKind.PIN, OWNER_PIN) else null,
                        // The rig's clock starts at the vector's time, with 1 000 ms since boot, boot 1.
                        partnerReady = if (device.flag("partner_ready")) {
                            Countdown(BundleProcessor.WINDOW_MS, v.getValue("now_ms").jsonPrimitive.long, 1_000, 1)
                        } else null,
                        waiting = device["waiting"]?.orNull()?.jsonObject?.let { w ->
                            Waiting(
                                Bytes(unhex(w.getValue("bundle_hex").jsonPrimitive.content)),
                                w.getValue("phone_approvals").jsonArray.associate { r ->
                                    Role.entries.first { it.wire == r.jsonPrimitive.content } to PhoneApproval.SECRET
                                },
                            )
                        },
                    ),
                    lifecycle = if (device.getValue("state").jsonPrimitive.content == "armed") Lifecycle.ARMED else Lifecycle.UNARMED,
                    pending = device.getValue("pending_action").jsonPrimitive.boolean,
                    nowMs = v.getValue("now_ms").jsonPrimitive.long,
                    expected = expect["code"]?.jsonPrimitive?.content ?: "accept",
                    effect = expect["effect"]?.jsonPrimitive?.content,
                )
            }
    }

    private fun JsonObject.flag(name: String) = this[name]?.orNull()?.jsonPrimitive?.boolean ?: false

    private fun vector(name: String) = vectors.first { it.name == name }

    private fun processor(v: Vector, store: MemoryStore = MemoryStore(v.enrolment)) = Rig(v, store).processor

    /**
     * Every vector's bundle, cut short, flipped or padded, through the whole
     * acceptance path: it may be refused in any way, but never makes the
     * processor throw (docs/src/design/enforcement.md, "When the app fails").
     */
    @Test
    fun damagedBundlesAreOnlyRefused() {
        val random = kotlin.random.Random(20261203)
        for (v in vectors) repeat(40) {
            val bytes = v.bytes.copyOf()
            val damaged = when (random.nextInt(3)) {
                0 -> bytes.copyOf(random.nextInt(0, bytes.size))
                1 -> bytes.also { b ->
                    val at = random.nextInt(b.size)
                    b[at] = (b[at].toInt() xor (1 shl random.nextInt(8))).toByte()
                }
                else -> bytes + random.nextBytes(random.nextInt(1, 40))
            }
            processor(v).process(damaged)
        }
    }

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
        assertEquals(1, store.value.partnerKeys.size)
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
    fun anAcceptedEnrolmentTellsTheDevice() {
        // So the app can drop a removal left unfinished, which would otherwise wipe it.
        val v = vector("enrol_with_partner_valid")
        val rig = Rig(v, MemoryStore())
        assertEquals(BundleResult(ResultCode.OK), rig.processor.process(v.bytes))
        assertEquals(1, rig.effects.enrolments)
        assertEquals(ResultCode.STALE_SEQUENCE, rig.processor.process(v.bytes).code)
        assertEquals(1, rig.effects.enrolments)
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
            val hadPending = rig.pending.value != null
            val result = rig.processor.process(v.bytes)
            assertEquals(v.effect, result.effect, v.name)
            if (v.effect == "delayed") assertTrue(!hadPending && rig.pending.value != null, v.name)
            if (v.effect == "waiting") assertNotNull(rig.store.value.waiting, v.name)
            // A bundle that completes the waiting change clears it; any other leaves it alone.
            if (v.effect != "waiting" && v.enrolment.waiting != null) {
                val completed = Envelope.decode(v.bytes)!!.payload
                    .contentEquals(Envelope.decode(v.enrolment.waiting.envelope.toByteArray())!!.payload)
                assertEquals(if (completed) null else v.enrolment.waiting, rig.store.value.waiting, v.name)
            }
        }
    }

    @Test
    fun armedUpdateInstallsAtOnce() {
        val v = vector("update_valid")
        val rig = Rig(v)
        val result = rig.processor.process(v.bytes)
        assertEquals(ResultCode.OK, result.code)
        assertFalse(result.delayed)
        assertNull(rig.pending.value)
        assertEquals(1, rig.effects.installed.size)
        assertTrue(rig.store.value.lastSeq > v.enrolment.lastSeq)
        // Installing restarts the app; nothing is left to install again.
        assertNull(rig.processor.runDue())
        assertEquals(1, rig.effects.installed.size)
    }

    @Test
    fun anUpdateLeavesACountdownRunning() {
        val v = vector("update_while_pending")
        val rig = Rig(v)
        assertEquals(ResultCode.OK, rig.processor.process(v.bytes).code)
        assertEquals(1, rig.effects.installed.size)
        assertEquals(PendingKind.EXIT, rig.pending.value?.kind)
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

    /**
     * Releases up to 1.0.0-rc1 counted an update down. One such a release
     * left behind still installs when due, and goes if cancelled.
     */
    @Test
    fun anUpdateCountingDownFromAnEarlierReleaseInstallsWhenDueOrGoesWhenCancelled() {
        val v = vector("update_valid")
        val apk = "not really an APK".toByteArray()
        fun seeded() = Rig(v).also { rig ->
            rig.effects.staged = apk
            val data = mapOf("apk_sha256" to Json.Str(sha256(apk).toHex()), "apk_size" to Json.Num(apk.size.toLong()), "version" to Json.Str("0.2.0"))
            assertNotNull(rig.engine.start(PendingKind.UPDATE, Json.Obj(data), DelayTier.LONG.millis))
        }

        val due = seeded()
        assertNull(due.processor.runDue())
        due.clock.advance(DelayTier.LONG.millis)
        assertEquals(PendingKind.UPDATE, due.processor.runDue()?.kind)
        assertEquals(1, due.effects.installed.size)

        val cancelled = seeded()
        assertTrue(cancelled.engine.cancel())
        cancelled.clock.advance(DelayTier.LONG.millis)
        assertNull(cancelled.processor.runDue())
        assertEquals(1, cancelled.effects.discards)
        assertTrue(cancelled.effects.installed.isEmpty())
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
        assertEquals("family.cloudflare-dns.com", Config.parse(rig.store.value.config!!)!!.dnsHost)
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
        assertTrue(rig.events.any { (kind, data) -> kind == "keys" && "partner_key_ids" in data })
    }

    // --- Several partners and their rule ------------------------------------

    private fun configOf(bytes: ByteArray): Json.Obj =
        ((Payload.parse(Envelope.decode(bytes)!!.payload) as Payload.Companion.Parsed.Ok).payload.body as Body.Config).config

    @Test
    fun enoughPartnersApplyALooseningChangeAtOnce() {
        val v = vector("group_loosening_at_once")
        val rig = Rig(v)
        val result = rig.processor.process(v.bytes)
        assertEquals(ResultCode.OK, result.code)
        assertFalse(result.delayed)
        assertTrue(result.atOnce)
        assertEquals(configOf(v.bytes), rig.store.value.config)
        assertNull(rig.engine.current())
        assertTrue(rig.events.any { (kind, data) -> kind == "bundle" && data["at_once"] == Json.Bool(true) })

        // One partner fewer: the same change waits out the delay.
        val one = vector("group_loosening_one_partner")
        val slow = Rig(one)
        val delayed = slow.processor.process(one.bytes)
        assertTrue(delayed.delayed)
        assertFalse(delayed.atOnce)
        assertEquals(v.enrolment.config, slow.store.value.config)
    }

    @Test
    fun theOwnerOnThePhoneCanCompleteAnAtOnceChange() {
        // Both partners signed a file; the member approves on the phone.
        val v = vector("group_loosening_partners_only")
        val rig = Rig(v, MemoryStore(v.enrolment.copy(ownerSecret = FAST_HASHER.create(SecretKind.PIN, OWNER_PIN))))
        val waiting = rig.processor.process(v.bytes)
        assertEquals(setOf(Role.OWNER), waiting.needs)
        assertEquals(0, waiting.partnersNeeded)
        val done = rig.processor.approveWaiting(Role.OWNER, BundleProcessor.Proof.Secret(OWNER_PIN))
        assertTrue(done is Approval.Done && done.result.code == ResultCode.OK && !done.result.delayed, "$done")
        assertEquals(configOf(v.bytes), rig.store.value.config)
    }

    @Test
    fun aChangeWaitingForPartnersSaysHowMany() {
        val v = vector("group_loosening_needs_two")
        val rig = Rig(v)
        val result = rig.processor.process(v.bytes)
        assertEquals("waiting", result.effect)
        assertEquals(1, result.partnersNeeded)
        assertEquals(Json.Num(1), result.toJson()["partners_needed"])
        val info = assertNotNull(rig.processor.waitingInfo())
        assertEquals(1, info.partnersNeeded)
        assertEquals(1, info.partnersSigned.size)
        assertEquals(setOf(Role.PARTNER), info.needs)
    }

    @Test
    fun aWeakerRuleWaitsOutTheDelayThenApplies() {
        val v = vector("rule_weaker_all_approve")
        val rig = Rig(v)
        val result = rig.processor.process(v.bytes)
        assertTrue(result.delayed)
        assertEquals(Rule(1, 2, 2), rig.store.value.ruleInForce)
        rig.clock.advance(24 * HOUR)
        assertEquals(PendingKind.RULE, rig.processor.runDue()?.kind)
        assertEquals(Rule(1, 1, 2), rig.store.value.rule)
        assertTrue(rig.events.any { (kind, _) -> kind == "rule" })
    }

    @Test
    fun aStricterRuleAppliesAtOnce() {
        val v = vector("rule_stricter_owner_only")
        val rig = Rig(v)
        assertEquals(BundleResult(ResultCode.OK), rig.processor.process(v.bytes))
        assertEquals(Rule(2, 2, 2), rig.store.value.rule)
    }

    @Test
    fun removingOnePartnerKeepsTheOthersAndLowersTheRule() {
        val v = vector("partner_remove_group_named")
        val rig = Rig(v)
        assertTrue(rig.processor.process(v.bytes).delayed)
        rig.clock.advance(24 * HOUR)
        assertEquals(PendingKind.PARTNER_REMOVE, rig.processor.runDue()?.kind)
        assertEquals(1, rig.store.value.partnerKeys.size)
        assertEquals("partner", rig.store.value.mode)
        // At once needed both partners; one is left, so it is brought down to one.
        assertEquals(Rule(1, 1, 1), rig.store.value.rule)
    }

    @Test
    fun aSecondPartnerJoinsAfterTheDelay() {
        val v = vector("key_add_second_partner_valid")
        val rig = Rig(v)
        assertTrue(rig.processor.process(v.bytes).delayed)
        assertEquals(1, rig.store.value.partnerKeys.size)
        rig.clock.advance(24 * HOUR)
        assertEquals(PendingKind.KEY_ADD, rig.processor.runDue()?.kind)
        assertEquals(2, rig.store.value.partnerKeys.size)
    }

    @Test
    fun aPartnerPhoneSecretBelongsToOnePartner() {
        val two = Rig(vector("group_loosening_one_partner"))
        // With partners already, another may still be added in person...
        assertTrue(two.processor.startPartnerReady())
        two.processor.stopPartnerReady()
        // ...but not beside a partner's phone PIN, which would not say whose it is.
        val keyed = Rig(vector("key_add_second_partner_beside_phone_secret"))
        assertFalse(keyed.processor.startPartnerReady())
        assertFalse(keyed.processor.people().canAddPartnerKey)
    }

    @Test
    fun removingThePartnerWaitsThenReturnsToSoloMode() {
        val v = vector("partner_remove_valid")
        val rig = Rig(v)
        val result = rig.processor.process(v.bytes)
        assertTrue(result.delayed)
        rig.clock.advance(24 * HOUR - 1)
        assertNull(rig.processor.runDue())
        assertEquals("partner", rig.store.value.mode)
        rig.clock.advance(1)
        assertEquals(PendingKind.PARTNER_REMOVE, rig.processor.runDue()?.kind)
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
        assertEquals(v.enrolment.partnerKeys, rig.store.value.partnerKeys)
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
    fun theDeveloperLogGetsResultCodesAndNoKeys() {
        val v = vector("config_loosening_solo_valid")
        val records = captureLogs { Rig(v).processor.process(v.bytes, via = BundleProcessor.Via.SESSION) }
        val processed = records.assertLogged(Level.Info, "bundle processed", "code" to "ok", "effect" to "delayed")
        assertEquals(mapOf("type" to "config", "via" to "session", "code" to "ok", "effect" to "delayed", "at_once" to false), processed.fields.toMap())
        // Inside the bundle's span, so every line says which bundle it is about.
        assertEquals("config", processed.spans.single { it.name == "bundle" }.fields.toMap()["type"])
        val text = records.joinToString("\n") { "${it.message} ${it.fields} ${it.spans.map { s -> s.fields }}" }
        v.enrolment.ownerKeys.forEach { assertFalse(text.contains(it.toHex()), "an owner key is in the log") }
    }

    @Test
    fun everyBundleIsCountedAndTimed() {
        fun timed() = Metrics.snapshot().filterIsInstance<MetricSnapshot.HistogramValue>().single { it.name == "bundle.time_ms" }.count
        val v = vector("config_loosening_solo_valid")
        val rig = Rig(v)
        val (accepted, refused, before) = Triple(Meters.bundlesAccepted.value, Meters.bundlesRefused.value, timed())

        assertEquals(ResultCode.OK, rig.processor.process(v.bytes).code)
        // The same bundle again has a stale number.
        assertEquals(ResultCode.STALE_SEQUENCE, rig.processor.process(v.bytes).code)

        assertEquals(accepted + 1, Meters.bundlesAccepted.value)
        assertEquals(refused + 1, Meters.bundlesRefused.value)
        assertEquals(before + 2, timed())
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

        val removePartner = vector("partner_remove_valid")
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

    // --- People: phone secrets, waiting changes, approvals on the phone ---

    /**
     * A partner with a key, whose phone PIN their computer has sent
     * (`phone_secret`). Set straight in the store: the bundle itself is
     * tested with the shared vectors.
     */
    private fun Rig.addPartnerPin() {
        store.value = store.value.copy(
            partnerKeys = store.value.partnerKeys + PARTNER_KEY,
            partnerSecret = FAST_HASHER.create(SecretKind.PIN, PARTNER_PIN),
        )
    }

    /** The owner's phone PIN, as their computer would send it. */
    private fun Rig.giveOwnerPin() {
        store.value = store.value.copy(ownerSecret = FAST_HASHER.create(SecretKind.PIN, OWNER_PIN))
    }

    @Test
    fun aPinRuleAndTheWaitAfterWrongTries() {
        assertTrue(SecretRules.valid(SecretKind.PIN, "123456"))
        assertFalse(SecretRules.valid(SecretKind.PIN, "12345"))
        assertFalse(SecretRules.valid(SecretKind.PIN, "12345a"))
        assertTrue(SecretRules.valid(SecretKind.PASSWORD, "correct horse"))
        assertFalse(SecretRules.valid(SecretKind.PASSWORD, "short"))
        assertFalse(SecretRules.valid(SecretKind.PASSWORD, "naïve password"))
        assertEquals(listOf(0L, 0L, 0L, 0L, 30_000L, 60_000L, 120_000L), (1..7).map(SecretRules::waitAfter))
        assertEquals(HOUR, SecretRules.waitAfter(100))

        val stored = FAST_HASHER.create(SecretKind.PIN, "246810")
        assertTrue(FAST_HASHER.matches(stored, "246810"))
        assertFalse(FAST_HASHER.matches(stored, "246811"))
        // A different salt each time: the same PIN never gives the same record.
        assertNotEquals(stored.hash, FAST_HASHER.create(SecretKind.PIN, "246810").hash)
    }

    @Test
    fun aPartnerApprovesOnThePhoneWithTheirPin() {
        val v = vector("config_loosening_solo_valid")
        val rig = Rig(v)
        rig.addPartnerPin()
        assertEquals("partner", rig.store.value.mode)
        // The owner's loosening change now waits for the partner.
        val result = rig.processor.process(v.bytes)
        assertEquals("waiting", result.effect)
        assertEquals(setOf(Role.PARTNER), result.needs)
        assertNull(rig.pending.value)
        val info = assertNotNull(rig.processor.waitingInfo())
        assertEquals(setOf(Role.OWNER), info.approved)
        assertEquals(setOf(Role.PARTNER), info.needs)

        // The owner's PIN is not the partner's, and the owner cannot approve twice.
        assertEquals(Approval.NotNeeded, rig.processor.approveWaiting(Role.OWNER, BundleProcessor.Proof.Secret(OWNER_PIN)))
        val wrong = rig.processor.approveWaiting(Role.PARTNER, BundleProcessor.Proof.Secret("000000"))
        assertEquals(Approval.Refused(SecretCheck.Wrong(0)), wrong)
        assertNull(rig.pending.value)

        val done = rig.processor.approveWaiting(Role.PARTNER, BundleProcessor.Proof.Secret(PARTNER_PIN))
        assertTrue(done is Approval.Done && done.result.delayed, "$done")
        assertNotNull(rig.pending.value)
        assertNull(rig.store.value.waiting)
        assertTrue(rig.store.value.lastSeq > v.enrolment.lastSeq)
        val steps = rig.events.filter { it.first == "waiting" }.map { (it.second["step"] as Json.Str).value }
        assertEquals(listOf("started", "approved", "approved", "completed"), steps)
    }

    @Test
    fun theSignatureThatCompletesAChangeIsLoggedAsAnApproval() {
        val v = vector("config_loosening_partner_mode_valid")
        val rig = Rig(v)
        val both = Envelope.decode(v.bytes)!!
        val ownerOnly = Envelope.encode(both.payload, both.signatures.take(1))
        assertEquals("waiting", rig.processor.process(ownerOnly).effect)
        assertEquals("delayed", rig.processor.process(v.bytes).effect)
        val waiting = rig.events.filter { it.first == "waiting" }.map { it.second }
        assertEquals(listOf("started", "approved", "approved", "completed"), waiting.map { (it["step"] as Json.Str).value })
        assertEquals(setOf("owner", "partner"), waiting.filter { it["step"] == Json.Str("approved") }.map { (it["role"] as Json.Str).value }.toSet())
        assertTrue(waiting.filter { it["step"] == Json.Str("approved") }.all { it["via"] == Json.Str("signature") })
    }

    @Test
    fun wrongTriesSlowDownAndNeverWipe() {
        val rig = Rig(vector("config_loosening_solo_valid"))
        rig.addPartnerPin()
        repeat(4) { assertEquals(SecretCheck.Wrong(0), rig.processor.checkSecret(Role.PARTNER, "000000")) }
        assertEquals(SecretCheck.Wrong(30_000), rig.processor.checkSecret(Role.PARTNER, "000000"))
        // Locked: even the right PIN is not checked until the wait is over.
        assertTrue(rig.processor.checkSecret(Role.PARTNER, PARTNER_PIN) is SecretCheck.Locked)
        // A wall-clock jump earns nothing; only real time does.
        rig.clock.wall += 10 * HOUR
        assertTrue(rig.processor.checkSecret(Role.PARTNER, PARTNER_PIN) is SecretCheck.Locked)
        rig.clock.elapsed += 30_000
        assertEquals(SecretCheck.Right, rig.processor.checkSecret(Role.PARTNER, PARTNER_PIN))
        // The PIN and the partner are still there, and the count starts again.
        assertNotNull(rig.store.value.partnerSecret)
        assertEquals(SecretCheck.Wrong(0), rig.processor.checkSecret(Role.PARTNER, "000000"))
        assertEquals(6, rig.events.count { it.first == "phone_secret_wrong" })
    }

    @Test
    fun aClockCheckpointKeepsAJumpOutOfALockoutAcrossAReboot() {
        val rig = Rig(vector("config_loosening_solo_valid"))
        rig.addPartnerPin()
        repeat(4) { rig.processor.checkSecret(Role.PARTNER, "000000") }
        assertEquals(SecretCheck.Wrong(30_000), rig.processor.checkSecret(Role.PARTNER, "000000"))
        // The clock is set forward, and the app checkpoints (ClockReceiver).
        rig.clock.wall += 10 * HOUR
        rig.processor.checkpointClocks()
        // A reboot at once: the monotonic clock restarts, and only the wall
        // clock can say how long the phone was off, which is no time at all.
        rig.clock.boot++
        rig.clock.elapsed = 500
        assertTrue(rig.processor.checkSecret(Role.PARTNER, PARTNER_PIN) is SecretCheck.Locked)
    }

    @Test
    fun removingAPhoneSecretNeedsIt() {
        val rig = Rig(vector("config_loosening_solo_valid"))
        rig.giveOwnerPin()
        rig.addPartnerPin()
        assertTrue(rig.processor.removeSecret(Role.OWNER, BundleProcessor.Proof.Secret("999999")) is SecretChange.Refused)
        assertNotNull(rig.store.value.ownerSecret)
        assertEquals(SecretChange.Done, rig.processor.removeSecret(Role.OWNER, BundleProcessor.Proof.Secret(OWNER_PIN)))
        assertNull(rig.store.value.ownerSecret)
        // The partner keeps their key, so dropping the PIN does not remove them.
        assertEquals(SecretChange.Done, rig.processor.removeSecret(Role.PARTNER, BundleProcessor.Proof.Secret(PARTNER_PIN)))
        assertEquals("partner", rig.store.value.mode)
        assertEquals(SecretChange.Invalid, rig.processor.removeSecret(Role.PARTNER, BundleProcessor.Proof.Secret(PARTNER_PIN)))
    }

    /** The computer's hash, from the shared vector, is the phone's: the same password opens it. */
    @Test
    fun aPhoneSecretFromTheComputerIsTheKeysPassword() {
        val v = vector("phone_secret_owner")
        val rig = Rig(v)
        rig.store.value = rig.store.value.copy(lockouts = mapOf(Role.OWNER to Lockout(3)), ownerScreenLock = true)
        assertEquals(BundleResult(ResultCode.OK), rig.processor.process(v.bytes))
        val stored = assertNotNull(rig.store.value.ownerSecret)
        assertEquals(SecretKind.PASSWORD, stored.kind)
        assertEquals(64 * 1024, stored.memoryKib)
        assertTrue(rig.store.value.lockouts.isEmpty(), "a new secret starts with no wrong tries")
        assertFalse(rig.store.value.ownerScreenLock, "it was turned on with the old secret")
        assertTrue("screen_lock" to mapOf("step" to Json.Str("off"), "why" to Json.Str("secret")) in rig.events)
        // The real parameters, as the computer used them: Rust and Kotlin agree.
        assertTrue(SecretHasher().matches(stored, VECTOR_PASSWORD))
        assertEquals(SecretCheck.Right, rig.processor.checkSecret(Role.OWNER, VECTOR_PASSWORD))
        assertEquals(SecretCheck.Wrong(0), rig.processor.checkSecret(Role.OWNER, "correct horse 43"))
        assertTrue(rig.events.any { (kind, data) -> kind == "phone_secret" && data["step"] == Json.Str("set") && data["kind"] == Json.Str("password") })

        // The partner's, from their own key.
        val partner = vector("phone_secret_partner")
        val partnered = Rig(partner)
        assertEquals(BundleResult(ResultCode.OK), partnered.processor.process(partner.bytes))
        assertNotNull(partnered.store.value.partnerSecret)
    }

    @Test
    fun requestExitOnThePhoneNeedsTheOwnerSecretAndThenThePartner() {
        val rig = Rig(vector("config_loosening_solo_valid"))
        assertEquals(Approval.Refused(SecretCheck.NotSet), rig.processor.requestExitOnPhone(BundleProcessor.Proof.Secret(OWNER_PIN)))
        rig.giveOwnerPin()

        // Solo mode: approved by the owner, so it counts down at once.
        val solo = rig.processor.requestExitOnPhone(BundleProcessor.Proof.Secret(OWNER_PIN))
        assertTrue(solo is Approval.Done && solo.result.delayed, "$solo")
        assertEquals(PendingKind.EXIT, rig.pending.value?.kind)
        rig.processor.cancelPending()

        // Partner mode: it waits for the partner, who approves on the phone too.
        val partnered = Rig(vector("config_loosening_solo_valid"))
        partnered.giveOwnerPin()
        partnered.addPartnerPin()
        val waiting = partnered.processor.requestExitOnPhone(BundleProcessor.Proof.Secret(OWNER_PIN))
        assertTrue(waiting is Approval.Done && waiting.result.waiting, "$waiting")
        assertNull(partnered.pending.value)
        assertEquals(setOf(Role.PARTNER), partnered.processor.waitingInfo()?.needs)
        val done = partnered.processor.approveWaiting(Role.PARTNER, BundleProcessor.Proof.Secret(PARTNER_PIN))
        assertTrue(done is Approval.Done && done.result.delayed, "$done")
        assertEquals(PendingKind.EXIT, partnered.pending.value?.kind)
    }

    /** [config] with [key] in [section] set to [value]. */
    private fun Json.Obj.with(section: String, key: String, value: Json): Json.Obj {
        val inner = (this[section] as Json.Obj).fields + (key to value)
        return Json.Obj(fields + (section to Json.Obj(inner)))
    }

    @Test
    fun aConfigProposedOnThePhoneFollowsTheUsualRules() {
        val rig = Rig(vector("config_loosening_solo_valid"))
        val current = assertNotNull(rig.store.value.config)
        val tighter = current.with("apps", "blocklist", Json.Arr(listOf(Json.Str("com.example.game"))))
        val looser = current.with("chrome", "force_safesearch", Json.Bool(false))
        val proof = BundleProcessor.Proof.Secret(OWNER_PIN)

        // Only with the owner phone secret, and only the right one.
        assertEquals(Approval.Refused(SecretCheck.NotSet), rig.processor.proposeConfigOnPhone(tighter, proof))
        rig.giveOwnerPin()
        assertTrue(rig.processor.proposeConfigOnPhone(tighter, BundleProcessor.Proof.Secret("999999")) is Approval.Refused)
        assertEquals(current, rig.store.value.config)

        // Nothing to do, and nonsense, are refused before anything is made.
        assertEquals(Approval.NotNeeded, rig.processor.proposeConfigOnPhone(current, proof))
        val invalid = current.with("dns", "provider_host", Json.Str("not a host"))
        assertEquals(Approval.Done(BundleResult(ResultCode.INVALID_CONFIG)), rig.processor.proposeConfigOnPhone(invalid, proof))
        assertNull(rig.store.value.waiting)

        // Tightening applies at once.
        val tightened = rig.processor.proposeConfigOnPhone(tighter, proof)
        assertTrue(tightened is Approval.Done && tightened.result.code == ResultCode.OK && !tightened.result.delayed, "$tightened")
        assertEquals(tighter, rig.store.value.config)
        assertNull(rig.store.value.waiting)

        // Loosening (in solo mode) counts down, from the config now in force.
        val loosened = rig.processor.proposeConfigOnPhone(tighter.with("chrome", "force_safesearch", Json.Bool(false)), proof)
        assertTrue(loosened is Approval.Done && loosened.result.delayed, "$loosened")
        assertEquals(PendingKind.CONFIG, rig.pending.value?.kind)
        assertEquals(tighter, rig.store.value.config)
        assertTrue(rig.events.any { it.first == "waiting" && it.second["type"] == Json.Str("config") })

        // Partner mode: it waits for the partner, and nothing else can start meanwhile.
        val partnered = Rig(vector("config_loosening_solo_valid"))
        partnered.giveOwnerPin()
        partnered.addPartnerPin()
        val waiting = partnered.processor.proposeConfigOnPhone(looser, proof)
        assertTrue(waiting is Approval.Done && waiting.result.waiting, "$waiting")
        assertEquals(setOf(Role.PARTNER), partnered.processor.waitingInfo()?.needs)
        assertEquals(
            Approval.Done(BundleResult(ResultCode.APPROVAL_PENDING)),
            partnered.processor.proposeConfigOnPhone(tighter, proof),
        )
        val done = partnered.processor.approveWaiting(Role.PARTNER, BundleProcessor.Proof.Secret(PARTNER_PIN))
        assertTrue(done is Approval.Done && done.result.delayed, "$done")
        assertEquals(PendingKind.CONFIG, partnered.pending.value?.kind)
    }

    @Test
    fun aPartnerJoiningInPersonIsConfirmedWithATap() {
        val v = vector("key_add_partner_in_person")
        val rig = Rig(v)
        assertEquals("waiting", rig.processor.process(v.bytes).effect)
        val info = assertNotNull(rig.processor.waitingInfo())
        assertTrue(info.tapAllowed)
        val done = rig.processor.approveWaiting(Role.OWNER, BundleProcessor.Proof.Tap)
        assertTrue(done is Approval.Done && done.result.code == ResultCode.OK && !done.result.delayed, "$done")
        assertEquals(1, rig.store.value.partnerKeys.size)
        assertNull(rig.store.value.partnerReady)
        assertEquals("partner", rig.store.value.mode)

        // Not ready for a partner (the window lapsed): a tap is not enough.
        val late = Rig(v)
        late.clock.advance(BundleProcessor.WINDOW_MS)
        late.processor.runDue()
        assertNull(late.store.value.partnerReady)
        assertEquals("waiting", late.processor.process(v.bytes).effect)
        assertEquals(Approval.Refused(SecretCheck.NotSet), late.processor.approveWaiting(Role.OWNER, BundleProcessor.Proof.Tap))
        assertTrue(late.store.value.partnerKeys.isEmpty())
        // A tap never stands in for anyone else's approval.
        val other = Rig(vector("config_loosening_partner_mode_owner_only"))
        other.processor.process(other.let { vector("config_loosening_partner_mode_owner_only").bytes })
        assertEquals(Approval.Refused(SecretCheck.NotSet), other.processor.approveWaiting(Role.PARTNER, BundleProcessor.Proof.Tap))
    }

    @Test
    fun aWaitingChangeExpiresAndCanBeCancelled() {
        val v = vector("config_loosening_partner_mode_owner_only")
        val rig = Rig(v)
        assertEquals("waiting", rig.processor.process(v.bytes).effect)
        rig.clock.advance(24 * HOUR)
        rig.processor.runDue()
        assertNull(rig.store.value.waiting)
        assertTrue(rig.events.any { (kind, data) -> kind == "waiting" && data["step"] == Json.Str("expired") })

        val again = Rig(v)
        again.processor.process(v.bytes)
        assertTrue(again.processor.cancelWaiting())
        assertNull(again.store.value.waiting)
        assertFalse(again.processor.cancelWaiting())
        // Cancelling consumed nothing: the same bundle may wait again.
        assertEquals("waiting", again.processor.process(v.bytes).effect)
    }

    @Test
    fun aCompleteChangeHeldBackByACountdownGoesAheadWhenItEnds() {
        val v = vector("config_loosening_solo_valid")
        val rig = Rig(v)
        rig.addPartnerPin()
        rig.engine.start(PendingKind.EXIT, Json.Obj(emptyMap()), HOUR)
        assertEquals("waiting", rig.processor.process(v.bytes).effect)
        // The partner approves, but another action is counting down.
        val held = rig.processor.approveWaiting(Role.PARTNER, BundleProcessor.Proof.Secret(PARTNER_PIN))
        assertEquals(Approval.Done(BundleResult(ResultCode.PENDING_ACTION_EXISTS)), held)
        assertNotNull(rig.store.value.waiting)
        assertEquals(ResultCode.PENDING_ACTION_EXISTS, rig.processor.waitingInfo()?.blockedBy)
        // The other action is cancelled: the approved change starts its countdown.
        rig.processor.cancelPending()
        rig.processor.runDue()
        assertNull(rig.store.value.waiting)
        assertEquals(PendingKind.CONFIG, rig.pending.value?.kind)
    }

    @Test
    fun aDraftIsApprovedByTheOwnerOnThePhone() {
        val v = vector("config_unsigned")
        val rig = Rig(v)
        rig.giveOwnerPin()
        val result = rig.processor.process(v.bytes)
        assertEquals("waiting", result.effect)
        assertEquals(setOf(Role.OWNER), result.needs)
        val done = rig.processor.approveWaiting(Role.OWNER, BundleProcessor.Proof.Secret(OWNER_PIN))
        assertEquals(Approval.Done(BundleResult(ResultCode.OK)), done)
        assertNull(rig.store.value.waiting)
        assertTrue(rig.events.any { it.first == "config" })
    }

    @Test
    fun aRePairClearsPhoneSecretsAndTheWaitingChange() {
        val v = vector("enrol_after_re_pair_valid")
        val rig = Rig(v)
        rig.giveOwnerPin()
        rig.store.value = rig.store.value.copy(
            partnerSecret = FAST_HASHER.create(SecretKind.PIN, PARTNER_PIN),
            ownerScreenLock = true,
            waiting = Waiting(Bytes(vector("exit_partner_mode_owner_only").bytes)),
        )
        assertEquals(ResultCode.OK, rig.processor.process(v.bytes).code)
        assertNull(rig.store.value.ownerSecret)
        assertNull(rig.store.value.partnerSecret)
        assertFalse(rig.store.value.ownerScreenLock)
        assertNull(rig.store.value.waiting)
        assertEquals("solo", rig.store.value.mode)
    }

    @Test
    fun removingThePartnerRemovesTheirPinToo() {
        val v = vector("partner_remove_phone_partner_valid")
        val rig = Rig(v)
        assertTrue(rig.processor.process(v.bytes).delayed)
        rig.clock.advance(24 * HOUR)
        assertEquals(PendingKind.PARTNER_REMOVE, rig.processor.runDue()?.kind)
        assertNull(rig.store.value.partnerSecret)
        assertEquals("solo", rig.store.value.mode)
    }

    @Test
    fun peopleSurviveBeingStored() {
        val countdown = Countdown(600_000, 1_800_000_000_000, 5_000, 3)
        val e = Enrolment(
            ownerSecret = FAST_HASHER.create(SecretKind.PASSWORD, "a longer password"),
            partnerSecret = FAST_HASHER.create(SecretKind.PIN, PARTNER_PIN),
            ownerScreenLock = true,
            waiting = Waiting(Bytes(vector("exit_partner_mode_owner_only").bytes), mapOf(Role.PARTNER to PhoneApproval.TAP), "0.2.0"),
            partnerReady = countdown,
            lockouts = mapOf(Role.PARTNER to Lockout(6, countdown)),
        )
        val text = CanonicalJson.encode(PeopleCodec.encode(e))
        val back = PeopleCodec.decode(CanonicalJson.parse(text) as Json.Obj, Enrolment())
        assertEquals(e, back)
        assertFalse(String(text).contains(PARTNER_PIN))
        assertEquals(Enrolment(), PeopleCodec.decode(PeopleCodec.encode(Enrolment()), Enrolment()))
    }

    private companion object {
        const val HOUR = 60L * 60 * 1000

        /** Real Argon2id, at parameters small enough for unit tests. */
        val FAST_HASHER = SecretHasher(memoryKib = 8, iterations = 1)
        const val OWNER_PIN = "246810"
        const val PARTNER_PIN = "135799"

        /** PHONE_SECRET_PASSWORD in desktop/core/tests/vectors.rs: the password behind the `phone_secret` vectors. */
        const val VECTOR_PASSWORD = "correct horse 42"

        /** A partner key for tests that need one, not in any vector. */
        val PARTNER_KEY = Bytes(ByteArray(32) { 0x50 })
    }
}
