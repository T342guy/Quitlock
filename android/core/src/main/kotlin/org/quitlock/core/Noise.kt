package org.quitlock.core

import org.bouncycastle.crypto.InvalidCipherTextException
import org.bouncycastle.crypto.digests.SHA256Digest
import org.bouncycastle.crypto.macs.HMac
import org.bouncycastle.crypto.modes.ChaCha20Poly1305
import org.bouncycastle.crypto.params.AEADParameters
import org.bouncycastle.crypto.params.KeyParameter
import org.bouncycastle.math.ec.rfc7748.X25519
import java.security.SecureRandom

// The phone's side of the Wi-Fi link's handshake (docs/src/protocol/wifi.md,
// "Handshake"): Noise_XX_25519_ChaChaPoly_SHA256, revision 34 of the Noise
// specification, as the responder. Built from Bouncy Castle's primitives,
// already in the app for Ed25519. The desktop programs use a separate
// implementation (the `snow` crate), and both must reproduce
// protocol/vectors/wifi.json byte for byte.

/** A handshake or transport message that cannot be used: the connection ends. */
class NoiseException(message: String) : java.io.IOException(message)

/** X25519 keys: the phone's static key, and the handshake's ephemeral keys. */
object X25519Keys {
    const val SIZE = X25519.POINT_SIZE

    fun newPrivate(): ByteArray = ByteArray(SIZE).also { SecureRandom().nextBytes(it) }

    fun publicOf(private: ByteArray): ByteArray = ByteArray(SIZE).also { X25519.generatePublicKey(private, 0, it, 0) }

    /** The shared secret. An all-zero result, from a low-order point a peer sent, ends the handshake. */
    fun agree(private: ByteArray, public: ByteArray): ByteArray {
        val out = ByteArray(SIZE)
        if (public.size != SIZE || !X25519.calculateAgreement(private, 0, public, 0, out, 0)) {
            throw NoiseException("unusable public key")
        }
        return out
    }
}

/** One direction's key and nonce: ChaCha20-Poly1305, nonces counting up from zero. */
class CipherState(private val key: ByteArray) {
    private var nonce = 0L

    fun encrypt(ad: ByteArray, plaintext: ByteArray): ByteArray = crypt(true, ad, plaintext)

    /** Throws [NoiseException] if [ciphertext] is not authentic. */
    fun decrypt(ad: ByteArray, ciphertext: ByteArray): ByteArray = crypt(false, ad, ciphertext)

    private fun crypt(encrypting: Boolean, ad: ByteArray, input: ByteArray): ByteArray {
        // The last nonce is reserved by the specification; no connection gets near it.
        if (nonce == -1L) throw NoiseException("nonces used up")
        // Four zero bytes, then the counter, little-endian.
        val iv = ByteArray(12)
        for (i in 0 until 8) iv[4 + i] = (nonce ushr (8 * i)).toByte()
        val aead = ChaCha20Poly1305()
        aead.init(encrypting, AEADParameters(KeyParameter(key), TAG_SIZE * 8, iv, ad))
        val out = ByteArray(aead.getOutputSize(input.size))
        val n = aead.processBytes(input, 0, input.size, out, 0)
        try {
            aead.doFinal(out, n)
        } catch (e: InvalidCipherTextException) {
            throw NoiseException("message did not decrypt")
        }
        nonce++
        return out
    }

    companion object {
        const val TAG_SIZE = 16
    }
}

/** The chaining key, the handshake hash and the key in use, as the specification's SymmetricState. */
private class SymmetricState(protocolName: ByteArray) {
    var h: ByteArray = if (protocolName.size <= HASH_SIZE) protocolName.copyOf(HASH_SIZE) else sha256(protocolName).toByteArray()
    private var ck = h.copyOf()
    private var cipher: CipherState? = null

    fun mixHash(data: ByteArray) {
        h = sha256(h + data).toByteArray()
    }

    fun mixKey(ikm: ByteArray) {
        val (nextCk, key) = hkdf(ck, ikm)
        ck = nextCk
        cipher = CipherState(key)
    }

    fun encryptAndHash(plaintext: ByteArray): ByteArray {
        val out = cipher?.encrypt(h, plaintext) ?: plaintext
        mixHash(out)
        return out
    }

    fun decryptAndHash(ciphertext: ByteArray): ByteArray {
        val out = cipher?.decrypt(h, ciphertext) ?: ciphertext
        mixHash(ciphertext)
        return out
    }

    /** The two transport keys: the initiator's sending key first. */
    fun split(): Pair<CipherState, CipherState> {
        val (k1, k2) = hkdf(ck, ByteArray(0))
        return CipherState(k1) to CipherState(k2)
    }

    private fun hmac(key: ByteArray, data: ByteArray): ByteArray {
        val mac = HMac(SHA256Digest())
        mac.init(KeyParameter(key))
        mac.update(data, 0, data.size)
        return ByteArray(HASH_SIZE).also { mac.doFinal(it, 0) }
    }

    /** HKDF with two outputs, as the specification defines it. */
    private fun hkdf(chainingKey: ByteArray, ikm: ByteArray): Pair<ByteArray, ByteArray> {
        val temp = hmac(chainingKey, ikm)
        val first = hmac(temp, byteArrayOf(1))
        val second = hmac(temp, first + byteArrayOf(2))
        return first to second
    }

    companion object {
        const val HASH_SIZE = 32
    }
}

/**
 * The responder of Noise XX:
 * ```
 * -> e
 * <- e, ee, s, es
 * -> s, se
 * ```
 * Messages 1 and 2 carry no payload; message 3 carries the link certificate.
 * [ephemeralPrivate] is fixed only by the shared vectors' test.
 */
class NoiseResponder(
    private val staticPrivate: ByteArray,
    prologue: ByteArray,
    private val ephemeralPrivate: ByteArray = X25519Keys.newPrivate(),
) {
    private val state = SymmetricState(PROTOCOL_NAME.toByteArray(Charsets.US_ASCII)).also { it.mixHash(prologue) }
    private var remoteEphemeral: ByteArray? = null
    private var step = 1

    /** The computer's static key, once message 3 has proven it. */
    var remoteStatic: ByteArray? = null
        private set

    /** The handshake hash, for the vectors. */
    val handshakeHash: ByteArray get() = state.h.copyOf()

    fun readMessage1(message: ByteArray) {
        check(step == 1)
        if (message.size != X25519Keys.SIZE) throw NoiseException("message 1 has the wrong length")
        remoteEphemeral = message.copyOf()
        state.mixHash(message)
        state.decryptAndHash(ByteArray(0))
        step = 2
    }

    fun writeMessage2(): ByteArray {
        check(step == 2)
        val re = checkNotNull(remoteEphemeral)
        val ephemeralPublic = X25519Keys.publicOf(ephemeralPrivate)
        state.mixHash(ephemeralPublic)
        state.mixKey(X25519Keys.agree(ephemeralPrivate, re))
        val encryptedStatic = state.encryptAndHash(X25519Keys.publicOf(staticPrivate))
        state.mixKey(X25519Keys.agree(staticPrivate, re))
        val payload = state.encryptAndHash(ByteArray(0))
        step = 3
        return ephemeralPublic + encryptedStatic + payload
    }

    /** The payload of message 3: the link certificate. */
    fun readMessage3(message: ByteArray): ByteArray {
        check(step == 3)
        val staticLength = X25519Keys.SIZE + CipherState.TAG_SIZE
        if (message.size < staticLength + CipherState.TAG_SIZE) throw NoiseException("message 3 is too short")
        val rs = state.decryptAndHash(message.copyOfRange(0, staticLength))
        state.mixKey(X25519Keys.agree(ephemeralPrivate, rs))
        val payload = state.decryptAndHash(message.copyOfRange(staticLength, message.size))
        remoteStatic = rs
        step = 4
        return payload
    }

    /** The transport keys once the handshake is done: what the phone receives with, then sends with. */
    fun split(): Pair<CipherState, CipherState> {
        check(step == 4)
        return state.split()
    }

    companion object {
        const val PROTOCOL_NAME = "Noise_XX_25519_ChaChaPoly_SHA256"
    }
}
