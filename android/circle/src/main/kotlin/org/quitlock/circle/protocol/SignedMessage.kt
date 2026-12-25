/*
 * How a phone signs what it sends (docs/src/protocol/group-server.md, "Signed messages"). A
 * phone makes one link key for each server it joins. It signs reports only:
 * it is no QuitLock key, so nothing it signs can change a phone.
 */
package org.quitlock.circle.protocol

import org.bouncycastle.math.ec.rfc8032.Ed25519
import org.quitlock.core.Bytes
import org.quitlock.core.fingerprint
import java.security.SecureRandom

/** The key a phone signs its messages to one server with. */
class LinkKey private constructor(private val seed: ByteArray) {
    val publicKey: Bytes = ByteArray(Ed25519.PUBLIC_KEY_SIZE).let {
        Ed25519.generatePublicKey(seed, 0, it, 0)
        Bytes(it)
    }

    /** What the phone stores. Never sent, never logged. */
    fun seed(): ByteArray = seed.copyOf()

    fun sign(payload: ByteArray): SignedMessage {
        val message = SignedMessage.PREFIX + payload
        val signature = ByteArray(Ed25519.SIGNATURE_SIZE)
        Ed25519.sign(seed, 0, message, 0, message.size, signature, 0)
        return SignedMessage(publicKey, signature, payload)
    }

    companion object {
        const val SEED_BYTES = Ed25519.SECRET_KEY_SIZE

        fun generate(random: SecureRandom = SecureRandom()): LinkKey =
            LinkKey(ByteArray(Ed25519.SECRET_KEY_SIZE).also(random::nextBytes))

        /** The key kept as [seed], or null if that is not one. */
        fun fromSeed(seed: ByteArray): LinkKey? =
            if (seed.size == Ed25519.SECRET_KEY_SIZE) LinkKey(seed.copyOf()) else null
    }
}

/**
 * One message from a phone: its link key, the signature and the payload, whose
 * bytes are verified as they arrived. The key is trusted for nothing until the
 * server finds the phone it belongs to.
 */
class SignedMessage(val publicKey: Bytes, private val signature: ByteArray, val payload: ByteArray) {
    fun encode(): ByteArray = MAGIC + publicKey.toByteArray() + signature + payload

    fun verifies(): Boolean {
        val message = PREFIX + payload
        return try {
            Ed25519.verify(signature, 0, publicKey.toByteArray(), 0, message, 0, message.size)
        } catch (e: RuntimeException) {
            false // Bytes that are no public key.
        }
    }

    companion object {
        /** Keeps a link signature from ever counting as one over a bundle, whose prefix differs. */
        internal val PREFIX = "QuitLock circle v1".toByteArray(Charsets.US_ASCII) + byteArrayOf(0)
        private val MAGIC = "QLC1".toByteArray(Charsets.US_ASCII)
        private val HEADER = MAGIC.size + Ed25519.PUBLIC_KEY_SIZE + Ed25519.SIGNATURE_SIZE

        /** The largest message a server reads: a full page of history, or an app log. */
        const val MAX_BYTES = 2 * 1024 * 1024

        /** The parts of [bytes], unverified, or null if they are no message. */
        fun decode(bytes: ByteArray): SignedMessage? {
            if (bytes.size <= HEADER || bytes.size > MAX_BYTES) return null
            if (!bytes.copyOf(MAGIC.size).contentEquals(MAGIC)) return null
            val keyEnd = MAGIC.size + Ed25519.PUBLIC_KEY_SIZE
            return SignedMessage(
                Bytes(bytes.copyOfRange(MAGIC.size, keyEnd)),
                bytes.copyOfRange(keyEnd, HEADER),
                bytes.copyOfRange(HEADER, bytes.size),
            )
        }
    }
}

/**
 * What a member reads out and a leader compares before accepting a phone: the
 * link key's fingerprint, in the form QuitLock's users already compare.
 */
fun joinCode(linkKey: Bytes): String = fingerprint(linkKey)
