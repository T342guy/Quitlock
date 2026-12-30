/*
 * Keys for a simulated phone's owner, and for playing a leader's browser in
 * tests. Made from a public label, so they protect nothing and must never be
 * enrolled on a real phone.
 */
package org.quitlock.circle.simphone

import org.bouncycastle.math.ec.rfc8032.Ed25519
import org.quitlock.core.Bytes
import org.quitlock.core.Envelope
import org.quitlock.core.SignatureEntry
import org.quitlock.core.keyId
import org.quitlock.core.sha256

class SimKey(label: String) {
    private val seed = sha256("quitlock circle simulated key: $label".toByteArray()).toByteArray()
    val publicKey: Bytes = ByteArray(Ed25519.PUBLIC_KEY_SIZE).let {
        Ed25519.generatePublicKey(seed, 0, it, 0)
        Bytes(it)
    }

    /** A signature over a bundle [payload], as QuitLock's desktop programs make it. */
    fun sign(payload: ByteArray): ByteArray = signRaw(PREFIX + payload)

    /** A signature over [message] as it is. */
    fun signRaw(message: ByteArray): ByteArray =
        ByteArray(Ed25519.SIGNATURE_SIZE).also { Ed25519.sign(seed, 0, message, 0, message.size, it, 0) }

    /** [payload] as a bundle signed by this key alone. */
    fun bundle(payload: ByteArray): ByteArray =
        Envelope.encode(payload, listOf(SignatureEntry(keyId(publicKey), sign(payload))))

    private companion object {
        val PREFIX = "QuitLock bundle v1".toByteArray(Charsets.US_ASCII) + byteArrayOf(0)
    }
}
