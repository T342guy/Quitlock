package org.quitlock.core

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * Everything the phone reads from a computer, fed garbage: random bytes, and
 * well-formed input cut short, flipped and padded. Each parser must only
 * refuse it, in the way it declares; never throw anything else, since a
 * crash here would take the app, and every way out, with it
 * (docs/src/design/enforcement.md, "When the app fails").
 */
class GarbageInputTest {
    private val random = Random(20261203)

    /** Random bytes, and mutations of [seeds]. */
    private fun inputs(seeds: List<ByteArray>, count: Int = 4000): Sequence<ByteArray> = sequence {
        repeat(count) { yield(random.nextBytes(random.nextInt(0, 300))) }
        for (seed in seeds) repeat(count / seeds.size.coerceAtLeast(1)) { yield(mutate(seed)) }
    }

    private fun mutate(seed: ByteArray): ByteArray {
        val bytes = seed.copyOf()
        return when (random.nextInt(5)) {
            0 -> bytes.copyOf(random.nextInt(0, bytes.size + 1))
            1 -> bytes.also { if (it.isNotEmpty()) it[random.nextInt(it.size)] = random.nextInt(256).toByte() }
            2 -> bytes + random.nextBytes(random.nextInt(1, 64))
            3 -> {
                val at = random.nextInt(0, bytes.size + 1)
                bytes.copyOfRange(0, at) + random.nextBytes(random.nextInt(1, 16)) + bytes.copyOfRange(at, bytes.size)
            }
            else -> bytes.also { repeat(random.nextInt(1, 8)) { _ -> if (it.isNotEmpty()) it[random.nextInt(it.size)] = (it[random.nextInt(it.size)].toInt() xor (1 shl random.nextInt(8))).toByte() } }
        }
    }

    private fun json(text: String) = text.toByteArray(Charsets.UTF_8)

    private val jsonSeeds = listOf(
        json("""{"a":[1,2,{"b":"c"}],"d":true,"e":null}"""),
        json("""{"body":{"config":{"delay_tier":"medium"}},"device_id":"00112233445566778899aabbccddeeff","expires":1,"seq":2,"type":"config","v":1}"""),
        json("[".repeat(40) + "]".repeat(40)),
        json("""{"s":"é😀"}"""),
    )

    @Test
    fun canonicalJsonOnlyRefuses() {
        for (input in inputs(jsonSeeds)) CanonicalJson.parse(input)
    }

    @Test
    fun payloadsOnlyRefuse() {
        for (input in inputs(jsonSeeds)) Payload.parse(input)
    }

    @Test
    fun envelopesOnlyRefuse() {
        val payload = jsonSeeds[1]
        val length = byteArrayOf((payload.size ushr 24).toByte(), (payload.size ushr 16).toByte(), (payload.size ushr 8).toByte(), payload.size.toByte())
        val seed = byteArrayOf(0x51, 0x4c, 0x42, 0x31) + length + payload + byteArrayOf(1) + ByteArray(32) + ByteArray(64)
        for (input in inputs(listOf(seed))) {
            val envelope = Envelope.decode(input) ?: continue
            Payload.parse(envelope.payload)
        }
    }

    @Test
    fun framesOnlyEndTheSession() {
        val out = ByteArrayOutputStream()
        Frame.write(out, FrameType.REQUEST, json("""{"op":"status"}"""))
        Frame.write(out, FrameType.BYE)
        for (input in inputs(listOf(out.toByteArray()))) {
            val stream = ByteArrayInputStream(input)
            try {
                while (true) Frame.read(stream) ?: break
            } catch (e: Frame.Companion.ProtocolError) {
                // Refused: the session ends.
            }
        }
    }

    @Test
    fun theSyncScannerOnlyLooks() {
        val record = AccessoryLink.Sync.MAGIC + ByteArray(AccessoryLink.Sync.NONCE_SIZE) { it.toByte() }
        for (input in inputs(listOf(record, ByteArray(40) + record + ByteArray(10)))) {
            val scanner = AccessoryLink.Sync.Scanner()
            var at = 0
            while (at < input.size) {
                val n = random.nextInt(1, 64).coerceAtMost(input.size - at)
                scanner.feed(input.copyOfRange(at, at + n), n)
                at += n
            }
        }
    }

    /** A whole session over garbage ends with one of its declared endings, never a throw. */
    @Test
    fun aSessionOverGarbageEndsCleanly() {
        val backend = object : SessionBackend {
            override fun hello() = Json.Obj(mapOf("protocol" to Json.Num(2)))
            override fun refusal(): String? = null
            override fun request(op: String, request: Json.Obj): Json.Obj? = Json.Obj(mapOf("op" to Json.Str(op)))
            override fun bundle(bytes: ByteArray, apk: ByteArray?) = BundleResult(ResultCode.MALFORMED)
        }
        val out = ByteArrayOutputStream()
        Frame.write(out, FrameType.REQUEST, json("""{"op":"status"}"""))
        Frame.write(out, FrameType.BUNDLE, ByteArray(20))
        var ended = 0
        for (input in inputs(listOf(out.toByteArray()), count = 2000)) {
            SessionServer(backend).serve(ByteArrayInputStream(input), ByteArrayOutputStream())
            ended++
        }
        assertTrue(ended > 0)
    }
}
