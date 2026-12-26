package org.quitlock

import org.bouncycastle.math.ec.rfc8032.Ed25519
import org.quitlock.core.Bytes
import org.quitlock.core.CanonicalJson
import org.quitlock.core.Json
import org.quitlock.core.keyId
import java.io.ByteArrayOutputStream

/**
 * Makes signed bundles on the device, as the CLI would (docs/src/protocol/bundles.md). The key is derived from a public label: test use only.
 */
class TestSigner(label: String) {
    private val seed = org.quitlock.core.sha256("quitlock device test key: $label".toByteArray()).toByteArray()
    val publicKey: Bytes = Bytes(ByteArray(32).also { Ed25519.generatePublicKey(seed, 0, it, 0) })

    /** A link certificate for a computer with [linkKey] (docs/src/protocol/wifi.md), good for a day from [now]. */
    fun linkCert(deviceId: Bytes, linkKey: Bytes, now: Long): ByteArray {
        val payload = CanonicalJson.encode(
            Json.Obj(
                mapOf(
                    "device_id" to Json.Str(deviceId.toHex()),
                    "expires" to Json.Num(now + 24L * 60 * 60 * 1000),
                    "issued" to Json.Num(now),
                    "link_key" to Json.Str(linkKey.toHex()),
                    "type" to Json.Str("wifi_link"),
                    "v" to Json.Num(1),
                )
            )
        )
        val message = "QuitLock wifi link v1".toByteArray(Charsets.US_ASCII) + byteArrayOf(0) + payload
        val signature = ByteArray(64).also { Ed25519.sign(seed, 0, message, 0, message.size, it, 0) }
        return "QLL1".toByteArray(Charsets.US_ASCII) + byteArrayOf((payload.size ushr 8).toByte(), payload.size.toByte()) +
            payload + keyId(publicKey).toByteArray() + signature
    }

    fun bundle(type: String, deviceId: Bytes, seq: Long, body: Json.Obj = Json.Obj(emptyMap())): ByteArray {
        val payload = CanonicalJson.encode(
            Json.Obj(
                mapOf(
                    "v" to Json.Num(1),
                    "type" to Json.Str(type),
                    "device_id" to Json.Str(deviceId.toHex()),
                    "seq" to Json.Num(seq),
                    "expires" to Json.Num(seq + 24L * 60 * 60 * 1000),
                    "body" to body,
                )
            )
        )
        val message = "QuitLock bundle v1".toByteArray(Charsets.US_ASCII) + byteArrayOf(0) + payload
        val signature = ByteArray(64).also { Ed25519.sign(seed, 0, message, 0, message.size, it, 0) }
        return ByteArrayOutputStream().apply {
            write("QLB1".toByteArray(Charsets.US_ASCII))
            write(byteArrayOf((payload.size ushr 24).toByte(), (payload.size ushr 16).toByte(), (payload.size ushr 8).toByte(), payload.size.toByte()))
            write(payload)
            write(1)
            write(keyId(publicKey).toByteArray())
            write(signature)
        }.toByteArray()
    }
}
