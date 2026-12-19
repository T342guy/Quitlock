package org.quitlock.core

import org.bouncycastle.crypto.digests.SHA256Digest
import org.bouncycastle.crypto.macs.HMac
import org.bouncycastle.crypto.params.KeyParameter

/**
 * The computer's side of Noise XX, for tests only: the phone never starts a
 * handshake. Written from the specification like [NoiseResponder], so a
 * connection test can drive the phone's side end to end.
 */
class NoiseInitiator(private val staticPrivate: ByteArray, prologue: ByteArray) {
    private var h = NoiseResponder.PROTOCOL_NAME.toByteArray(Charsets.US_ASCII).copyOf(32)
    private var ck = h.copyOf()
    private var cipher: CipherState? = null
    private val ephemeralPrivate = X25519Keys.newPrivate()
    private var remoteEphemeral = ByteArray(0)

    init {
        mixHash(prologue)
    }

    val staticPublic: ByteArray get() = X25519Keys.publicOf(staticPrivate)

    fun writeMessage1(): ByteArray {
        val e = X25519Keys.publicOf(ephemeralPrivate)
        mixHash(e)
        mixHash(ByteArray(0))
        return e
    }

    /** Returns the phone's static key. */
    fun readMessage2(message: ByteArray): ByteArray {
        remoteEphemeral = message.copyOfRange(0, 32)
        mixHash(remoteEphemeral)
        mixKey(X25519Keys.agree(ephemeralPrivate, remoteEphemeral))
        val rs = decryptAndHash(message.copyOfRange(32, 80))
        mixKey(X25519Keys.agree(ephemeralPrivate, rs))
        decryptAndHash(message.copyOfRange(80, message.size))
        return rs
    }

    fun writeMessage3(payload: ByteArray): ByteArray {
        val s = encryptAndHash(staticPublic)
        mixKey(X25519Keys.agree(staticPrivate, remoteEphemeral))
        return s + encryptAndHash(payload)
    }

    /** What the computer sends with, then receives with. */
    fun split(): Pair<CipherState, CipherState> {
        val temp = hmac(ck, ByteArray(0))
        val k1 = hmac(temp, byteArrayOf(1))
        return CipherState(k1) to CipherState(hmac(temp, k1 + byteArrayOf(2)))
    }

    private fun mixHash(data: ByteArray) {
        h = sha256(h + data).toByteArray()
    }

    private fun mixKey(ikm: ByteArray) {
        val temp = hmac(ck, ikm)
        ck = hmac(temp, byteArrayOf(1))
        cipher = CipherState(hmac(temp, ck + byteArrayOf(2)))
    }

    private fun encryptAndHash(p: ByteArray): ByteArray = (cipher?.encrypt(h, p) ?: p).also { mixHash(it) }

    private fun decryptAndHash(c: ByteArray): ByteArray = (cipher?.decrypt(h, c) ?: c).also { mixHash(c) }

    private fun hmac(key: ByteArray, data: ByteArray): ByteArray {
        val mac = HMac(SHA256Digest())
        mac.init(KeyParameter(key))
        mac.update(data, 0, data.size)
        return ByteArray(32).also { mac.doFinal(it, 0) }
    }
}
