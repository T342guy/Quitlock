package org.quitlock.circle.protocol

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.quitlock.core.Bytes
import org.quitlock.core.CanonicalJson
import org.quitlock.core.Json
import org.quitlock.core.fingerprint
import org.quitlock.core.sha256
import java.io.File
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json as KxJson

/**
 * The phone's half of the group messages against `protocol/vectors/circle.json`,
 * which the server's half generates (docs/src/protocol/vectors.md, "Group server").
 */
class CircleVectorsTest {
    private val root = File(checkNotNull(System.getProperty("quitlock.vectors")) { "quitlock.vectors not set" }, "circle.json")
        .let { KxJson.parseToJsonElement(it.readText()).jsonObject }

    private fun JsonElement.at(key: String) = jsonObject.getValue(key)
    private fun JsonElement.text(key: String) = at(key).jsonPrimitive.content
    private fun JsonElement.textOrNull(key: String) = at(key).jsonPrimitive.contentOrNull
    private fun JsonElement.items(key: String): JsonArray = at(key).jsonArray.also { assertTrue(it.isNotEmpty(), key) }
    private fun unhex(text: String) = ByteArray(text.length / 2) { text.substring(it * 2, it * 2 + 2).toInt(16).toByte() }

    private val key = checkNotNull(LinkKey.fromSeed(sha256(root.text("link_seed_label").toByteArray()).toByteArray()))

    @Test
    fun theLinkKeyAndItsJoinCode() {
        assertEquals(1, root.at("vector_format").jsonPrimitive.long)
        assertEquals(root.text("link_key"), key.publicKey.toHex())
        assertEquals(root.text("join_code"), fingerprint(key.publicKey))
    }

    /** What a phone writes is what the server's tests read, byte for byte. */
    @Test
    fun everyRequestIsWrittenAsTheServerReadsIt() {
        for (vector in root.items("requests")) {
            val payload = vector.text("payload").toByteArray()
            val request = assertNotNull(PhoneRequest.parse(payload), vector.text("op"))
            assertEquals(vector.text("op"), request.ask.op)
            assertContentEquals(payload, request.encode(), request.ask.op)
            assertContentEquals(unhex(vector.text("message_hex")), key.sign(request.encode()).encode(), request.ask.op)
        }
    }

    @Test
    fun whatTheServerRefusesIsRefusedHereToo() {
        for (vector in root.items("refused")) {
            val message = SignedMessage.decode(unhex(vector.text("message_hex")))?.takeIf { it.verifies() }
            assertNull(message?.let { PhoneRequest.parse(it.payload) }, vector.text("name"))
        }
    }

    /** Nothing the server writes is lost on the phone: read and written again, it is the same. */
    @Test
    fun everyReplyIsReadAsTheServerWroteIt() {
        for (vector in root.items("replies")) {
            val written = vector.jsonPrimitive.content
            assertEquals(written, assertNotNull(ServerReply.parse(written.toByteArray()), written).encode().decodeToString())
        }
    }

    @Test
    fun namesComeOutTheSame() {
        val names = root.at("names")
        for (case in names.items("nicknames")) assertEquals(case.textOrNull("becomes"), Names.nickname(case.text("typed")), case.text("typed"))
        for (case in names.items("titles")) assertEquals(case.textOrNull("becomes"), Names.title(case.text("typed")), case.text("typed"))
        for (case in names.items("keys")) assertEquals(case.text("key"), Names.key(case.text("name")))
        for (case in names.items("full")) {
            val role = assertNotNull(GroupRole.of(case.text("role")))
            assertEquals(case.text("full"), Names.full(case.text("nickname"), case.text("title"), role))
        }
    }

    @Test
    fun addressesComeOutTheSame() {
        for (case in root.items("addresses")) {
            val expected = case.textOrNull("url")?.let { ServerAddress(it, case.text("name")) }
            assertEquals(expected, ServerAddress.parse(case.text("typed")), case.text("typed"))
        }
    }

    @Test
    fun theServersBundlesAreThePhonesOwn() {
        val bundles: JsonObject = root.at("bundles").jsonObject
        fun config(name: String) = CanonicalJson.parse(bundles.text(name).toByteArray()) as Json.Obj
        val device = Bytes(unhex(bundles.text("device_id")))
        val now = bundles.at("now_ms").jsonPrimitive.long
        val leader = Bytes(unhex(bundles.text("leader_key")))
        assertEquals(bundles.text("add_partner"), Payloads.addPartner(device, leader, now).decodeToString())
        assertEquals(bundles.text("change_config"), Payloads.config(device, config("current"), config("proposed"), now).decodeToString())
    }
}
