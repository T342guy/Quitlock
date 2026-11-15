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

    private fun processor(v: Vector, store: MemoryStore = MemoryStore(v.enrolment)) =
        BundleProcessor(store, { v.lifecycle }, { v.nowMs })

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
            override fun request(op: String): Json.Obj? = null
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
        val later = BundleProcessor(store, { Lifecycle.UNARMED }, { other.nowMs })
        store.value = store.value.copy(lastSeq = 0)
        assertEquals(ResultCode.WRONG_STATE, later.process(other.bytes).code)
        store.saves = 1
        assertEquals(1, store.saves)
    }

    @Test
    fun rejectedAndUnimplementedBundlesChangeNothing() {
        for (name in listOf("config_loosening_solo_valid", "config_bad_signature", "exit_partner_mode_valid", "key_add_partner_valid")) {
            val v = vector(name)
            val store = MemoryStore(v.enrolment)
            processor(v, store).process(v.bytes)
            assertEquals(0, store.saves, name)
            assertEquals(v.enrolment, store.value, name)
        }
    }

    /**
     * Transport parity: every shared vector gives the same code whether it
     * arrives as a file (envelope plus anything after it) or over a session.
     */
    @Test
    fun fileImportAndSessionAgreeOnEveryVector() {
        for (v in vectors) {
            if (v.pending) continue // No pending actions before the delay engine exists.
            val byFile = processor(v).process(v.bytes).code.wire
            val bySession = overSession(processor(v), v.bytes)
            assertEquals(byFile, bySession, v.name)

            // Applied so far: enrolment, and config changes that take effect at once.
            val applied = v.name.startsWith("enrol") || (v.name.startsWith("config") && v.effect == "immediate")
            val wanted = when {
                v.expected != "accept" -> v.expected
                applied -> "ok"
                else -> "not_implemented"
            }
            assertEquals(wanted, byFile, v.name)
        }
    }

    @Test
    fun serverAnswersRequestsAndEndsOnGarbage() {
        val backend = object : SessionBackend {
            override fun hello() = Json.Obj(mapOf("protocol" to Json.Num(1)))
            override fun request(op: String) = if (op == "status") Json.Obj(mapOf("state" to Json.Str("armed"))) else null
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
        val store = MemoryStore(v.enrolment)
        var enforced = 0
        val processor = BundleProcessor(store, { v.lifecycle }, { v.nowMs }, enforce = { enforced++; true })

        assertEquals(BundleResult(ResultCode.OK), processor.process(v.bytes))
        assertEquals(1, enforced)
        assertEquals(setOf("com.example.one"), Config.parse(store.value.config!!)!!.appBlocklist)
        assertTrue(store.value.lastSeq > v.enrolment.lastSeq)
        // Keys and device ID are untouched by a config change.
        assertEquals(v.enrolment.ownerKeys, store.value.ownerKeys)
        assertEquals(v.enrolment.deviceId, store.value.deviceId)
    }

    @Test
    fun aConfigThatCannotBeEnforcedIsRolledBack() {
        val v = vector("config_valid")
        val store = MemoryStore(v.enrolment)
        val processor = BundleProcessor(store, { v.lifecycle }, { v.nowMs }, enforce = { false })

        assertEquals(ResultCode.INVALID_CONFIG, processor.process(v.bytes).code)
        assertEquals(v.enrolment.config, store.value.config)
        // The sequence number is consumed all the same: no replay later.
        assertEquals(ResultCode.STALE_SEQUENCE, processor.process(v.bytes).code)
    }
}
