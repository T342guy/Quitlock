package org.quitlock.core

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import java.io.File
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.serialization.json.Json as KxJson

/**
 * The phone's side of the Wi-Fi link against protocol/vectors/wifi.json,
 * which the desktop library generates with a separate implementation of
 * Noise (docs/src/protocol/vectors.md, "Wi-Fi link"). Passing here means the
 * two agree byte for byte.
 */
class WifiVectorsTest {
    private val vectors: JsonObject = KxJson.parseToJsonElement(
        File(checkNotNull(System.getProperty("quitlock.vectors")), "wifi.json").readText()
    ).jsonObject

    private fun JsonObject.hex(name: String) = unhex(getValue(name).jsonPrimitive.content)

    private fun unhex(text: String) = ByteArray(text.length / 2) { text.substring(it * 2, it * 2 + 2).toInt(16).toByte() }

    @Test
    fun theProbeIsAnsweredOnlyForThisPhone() {
        val v = vectors.getValue("probe").jsonObject
        val deviceId = Bytes(v.hex("device_id"))
        val nonce = WifiProbe.nonceFor(deviceId, v.hex("probe_hex"))
        assertEquals(Bytes(v.hex("nonce")), nonce)
        assertContentEquals(v.hex("reply_hex"), WifiProbe.reply(deviceId, nonce!!, v.getValue("port").jsonPrimitive.int))
        assertNull(WifiProbe.nonceFor(deviceId, v.hex("other_probe_hex")))
    }

    @Test
    fun theHandshakeAndTransportMatchByteForByte() {
        val v = vectors.getValue("handshake").jsonObject
        assertContentEquals(v.hex("phone_static_public"), X25519Keys.publicOf(v.hex("phone_static_private")))
        val prologue = WifiConnection.WIFI_PROLOGUE_PREFIX + v.hex("device_id")
        assertContentEquals(v.hex("prologue_hex"), prologue)
        val messages = v.getValue("messages_hex").jsonArray.map { unhex(it.jsonPrimitive.content) }
        val phone = NoiseResponder(v.hex("phone_static_private"), prologue, v.hex("phone_ephemeral_private"))
        phone.readMessage1(messages[0])
        assertContentEquals(messages[1], phone.writeMessage2())
        assertContentEquals(v.hex("payload_3_hex"), phone.readMessage3(messages[2]))
        assertContentEquals(v.hex("computer_static_public"), phone.remoteStatic)
        assertContentEquals(v.hex("handshake_hash"), phone.handshakeHash)

        val (receive, send) = phone.split()
        for (element in v.getValue("transport").jsonArray) {
            val m = element.jsonObject
            val plaintext = m.hex("plaintext_hex")
            val message = m.hex("message_hex")
            when (m.getValue("from").jsonPrimitive.content) {
                "computer" -> assertContentEquals(plaintext, receive.decrypt(ByteArray(0), message))
                else -> assertContentEquals(message, send.encrypt(ByteArray(0), plaintext))
            }
        }
    }

    @Test
    fun everyLinkCertificateGetsItsVerdict() {
        val v = vectors.getValue("link").jsonObject
        val keys = (v.getValue("owner_keys").jsonArray + v.getValue("partner_keys").jsonArray).map { Bytes(unhex(it.jsonPrimitive.content)) }
        val context = LinkContext(Bytes(v.hex("device_id")), keys, v.getValue("now_ms").jsonPrimitive.long, v.getValue("forget_ms").jsonPrimitive.long)
        val cases = v.getValue("cases").jsonArray.map { it.jsonObject }
        for (case in cases) {
            val problem = LinkCert.check(case.hex("cert_hex"), Bytes(case.hex("remote_static")), context)
            assertEquals(case.getValue("expect").jsonPrimitive.content, problem?.code ?: "ok", case.getValue("name").jsonPrimitive.content)
        }
        assertEquals(LinkProblem.entries.size + 1, cases.map { it.getValue("expect").jsonPrimitive.content }.toSet().size)
    }
}
