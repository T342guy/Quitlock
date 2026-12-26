package org.quitlock.core

import dev.t342.tracemark.logger
import org.bouncycastle.crypto.digests.SHA256Digest
import org.bouncycastle.crypto.macs.HMac
import org.bouncycastle.crypto.params.KeyParameter
import java.io.DataInputStream
import java.io.InputStream
import java.io.OutputStream
import java.security.MessageDigest

// The phone's side of the Wi-Fi link (docs/src/protocol/wifi.md), apart from
// any socket: answering probes, checking a computer's link certificate, and
// one connection from handshake to session. Over Wi-Fi more than the device
// in hand can reach the phone, so it identifies the computer before it
// answers anything (docs/src/design/invariants.md, "No third-party services").
// The sockets are the app's (WifiListener).

/** The developer log (docs/src/dev/debugging.md): probes answered, certificates refused, connections. */
private val trace = logger("core.WifiLink")

/** The port probes go to, and the TCP port the phone listens on when it is free. */
const val WIFI_PORT = 45617

/** Probes and their replies (docs/src/protocol/wifi.md, "Finding the phone"). */
object WifiProbe {
    const val NONCE_SIZE = 16
    private const val TAG_SIZE = 16
    const val PROBE_SIZE = 4 + NONCE_SIZE + TAG_SIZE
    private val PROBE_MAGIC = "QLP1".toByteArray(Charsets.US_ASCII)
    private val REPLY_MAGIC = "QLR1".toByteArray(Charsets.US_ASCII)

    /** The nonce of [probe] if it is a probe for the phone with [deviceId], else null. */
    fun nonceFor(deviceId: Bytes, probe: ByteArray): Bytes? {
        if (probe.size != PROBE_SIZE || !probe.copyOfRange(0, 4).contentEquals(PROBE_MAGIC)) return null
        val nonce = probe.copyOfRange(4, 4 + NONCE_SIZE)
        val expected = tag(deviceId, "probe".toByteArray(Charsets.US_ASCII) + nonce)
        return if (MessageDigest.isEqual(probe.copyOfRange(4 + NONCE_SIZE, PROBE_SIZE), expected)) Bytes(nonce) else null
    }

    /** The reply to the probe with [nonce], naming TCP [port]. */
    fun reply(deviceId: Bytes, nonce: Bytes, port: Int): ByteArray {
        val portBytes = byteArrayOf((port ushr 8).toByte(), port.toByte())
        return REPLY_MAGIC + tag(deviceId, "reply".toByteArray(Charsets.US_ASCII) + nonce.toByteArray() + portBytes) + portBytes
    }

    private fun tag(deviceId: Bytes, message: ByteArray): ByteArray {
        val mac = HMac(SHA256Digest())
        mac.init(KeyParameter(deviceId.toByteArray()))
        mac.update(message, 0, message.size)
        val out = ByteArray(32)
        mac.doFinal(out, 0)
        return out.copyOf(TAG_SIZE)
    }
}

/**
 * Which probes get a reply: none with a nonce seen in the last ten minutes,
 * and at most [PER_SECOND] a second, so a flood of copied probes cannot make
 * the phone a source of traffic.
 */
class ProbeGate(private val elapsedMs: () -> Long) {
    private val seen = LinkedHashMap<Bytes, Long>()
    private var second = Long.MIN_VALUE
    private var inSecond = 0

    @Synchronized
    fun allow(nonce: Bytes): Boolean {
        val now = elapsedMs()
        seen.entries.removeIf { now - it.value > REMEMBER_MS }
        if (seen.containsKey(nonce)) return false
        if (now / 1000 != second) {
            second = now / 1000
            inSecond = 0
        }
        if (inSecond >= PER_SECOND) return false
        inSecond++
        if (seen.size >= MAX_REMEMBERED) seen.remove(seen.keys.first())
        seen[nonce] = now
        return true
    }

    companion object {
        const val REMEMBER_MS = 10 * 60 * 1000L
        const val PER_SECOND = 20
        private const val MAX_REMEMBERED = 1024
    }
}

/** Why a link certificate is refused (docs/src/protocol/wifi.md, "Link certificate"). */
enum class LinkProblem(val code: String) {
    MALFORMED("malformed"),
    WRONG_DEVICE("wrong_device"),
    KEY_MISMATCH("key_mismatch"),
    UNKNOWN_KEY("unknown_key"),
    BAD_SIGNATURE("bad_signature"),
    NOT_YET("not_yet"),
    EXPIRED("expired"),
    TOO_LONG("too_long"),
    FORGOTTEN("forgotten"),
}

/** What the phone knows when it checks a certificate. */
class LinkContext(
    val deviceId: Bytes,
    /** The owner and partner public keys enrolled on the phone. */
    val enrolled: List<Bytes>,
    val nowMs: Long,
    /** Certificates issued before this are forgotten (**Forget computers on Wi-Fi**), if it was ever used. */
    val forgetMs: Long?,
)

object LinkCert {
    private val MAGIC = "QLL1".toByteArray(Charsets.US_ASCII)
    private val SIGN_PREFIX = "QuitLock wifi link v1".toByteArray(Charsets.US_ASCII) + byteArrayOf(0)
    private const val MAX_PAYLOAD = 512
    private const val KEY_ID_SIZE = 32
    private const val SIGNATURE_SIZE = 64
    private const val DAY_MS = 24L * 60 * 60 * 1000
    const val MAX_LIFETIME_MS = 400 * DAY_MS
    const val CLOCK_SKEW_MS = 5 * 60 * 1000L
    private val KEYS = listOf("device_id", "expires", "issued", "link_key", "type", "v")

    /**
     * The checks, in the protocol's order: null if the certificate admits the
     * computer whose static key the handshake proved is [remoteStatic].
     */
    fun check(bytes: ByteArray, remoteStatic: Bytes, context: LinkContext): LinkProblem? {
        if (bytes.size < 6 || !bytes.copyOfRange(0, 4).contentEquals(MAGIC)) return LinkProblem.MALFORMED
        val length = ((bytes[4].toInt() and 0xff) shl 8) or (bytes[5].toInt() and 0xff)
        if (length > MAX_PAYLOAD || bytes.size != 6 + length + KEY_ID_SIZE + SIGNATURE_SIZE) return LinkProblem.MALFORMED
        val payload = bytes.copyOfRange(6, 6 + length)
        val fields = (CanonicalJson.parse(payload) as? Json.Obj)?.fields ?: return LinkProblem.MALFORMED
        if (fields.keys.sorted() != KEYS) return LinkProblem.MALFORMED
        if ((fields["type"] as? Json.Str)?.value != "wifi_link" || (fields["v"] as? Json.Num)?.value != 1L) return LinkProblem.MALFORMED
        val deviceId = (fields["device_id"] as? Json.Str)?.let { Bytes.fromHex(it.value, 16) } ?: return LinkProblem.MALFORMED
        val linkKey = (fields["link_key"] as? Json.Str)?.let { Bytes.fromHex(it.value, 32) } ?: return LinkProblem.MALFORMED
        val issued = (fields["issued"] as? Json.Num)?.value ?: return LinkProblem.MALFORMED
        val expires = (fields["expires"] as? Json.Num)?.value ?: return LinkProblem.MALFORMED
        val keyId = Bytes(bytes.copyOfRange(6 + length, 6 + length + KEY_ID_SIZE))
        val signature = bytes.copyOfRange(6 + length + KEY_ID_SIZE, bytes.size)

        if (deviceId != context.deviceId) return LinkProblem.WRONG_DEVICE
        if (linkKey != remoteStatic) return LinkProblem.KEY_MISMATCH
        val signer = context.enrolled.firstOrNull { keyId(it) == keyId } ?: return LinkProblem.UNKNOWN_KEY
        if (!Signatures.verify(payload, signer, signature, SIGN_PREFIX)) return LinkProblem.BAD_SIGNATURE
        if (issued > context.nowMs + CLOCK_SKEW_MS) return LinkProblem.NOT_YET
        if (expires <= context.nowMs) return LinkProblem.EXPIRED
        if (expires - issued > MAX_LIFETIME_MS) return LinkProblem.TOO_LONG
        if (context.forgetMs != null && issued < context.forgetMs) return LinkProblem.FORGOTTEN
        return null
    }

    /** When a certificate that [check] has admitted says it was made. */
    fun issuedMs(bytes: ByteArray): Long {
        val length = ((bytes[4].toInt() and 0xff) shl 8) or (bytes[5].toInt() and 0xff)
        val fields = CanonicalJson.parse(bytes.copyOfRange(6, 6 + length)) as Json.Obj
        return (fields["issued"] as Json.Num).value
    }

    /**
     * The time to forget from so that nothing made before now is admitted
     * again. [lastIssuedMs], the newest certificate the phone has admitted,
     * may be later than the phone's own [nowMs]: a computer's clock can be
     * ahead by up to [CLOCK_SKEW_MS].
     */
    fun forgetTime(nowMs: Long, lastIssuedMs: Long?): Long = maxOf(nowMs, (lastIssuedMs ?: 0) + 1)
}

/** Noise messages on a stream: a two-byte big-endian length, then the message. */
internal object NoiseFraming {
    const val MAX_MESSAGE = 65535

    fun write(output: OutputStream, message: ByteArray) {
        require(message.size <= MAX_MESSAGE)
        output.write(byteArrayOf((message.size ushr 8).toByte(), message.size.toByte()) + message)
        output.flush()
    }

    /** One message, or null at a clean end of stream. */
    fun read(input: InputStream): ByteArray? {
        val first = input.read()
        if (first < 0) return null
        val second = input.read()
        if (second < 0) throw java.io.EOFException("truncated message")
        val message = ByteArray((first shl 8) or second)
        DataInputStream(input).readFully(message)
        return message
    }
}

/** Plaintext from the computer, decrypted message by message. */
class NoiseInput(private val raw: InputStream, private val cipher: CipherState) : InputStream() {
    private var buffer = ByteArray(0)
    private var at = 0

    /** False at a clean end of stream. */
    private fun fill(): Boolean {
        while (at == buffer.size) {
            val message = NoiseFraming.read(raw) ?: return false
            buffer = cipher.decrypt(ByteArray(0), message)
            at = 0
        }
        return true
    }

    override fun read(): Int = if (fill()) buffer[at++].toInt() and 0xff else -1

    override fun read(b: ByteArray, off: Int, len: Int): Int {
        if (len == 0) return 0
        if (!fill()) return -1
        val n = minOf(len, buffer.size - at)
        System.arraycopy(buffer, at, b, off, n)
        at += n
        return n
    }
}

/** Plaintext to the computer, gathered until [flush], which each frame ends with. */
class NoiseOutput(private val raw: OutputStream, private val cipher: CipherState) : OutputStream() {
    private val pending = java.io.ByteArrayOutputStream()

    override fun write(b: Int) {
        pending.write(b)
        if (pending.size() >= MAX_PLAINTEXT) send()
    }

    override fun write(b: ByteArray, off: Int, len: Int) {
        pending.write(b, off, len)
        if (pending.size() >= MAX_PLAINTEXT) send()
    }

    override fun flush() {
        send()
        raw.flush()
    }

    private fun send() {
        val data = pending.toByteArray()
        pending.reset()
        var at = 0
        while (at < data.size) {
            val end = minOf(data.size, at + MAX_PLAINTEXT)
            NoiseFraming.write(raw, cipher.encrypt(ByteArray(0), data.copyOfRange(at, end)))
            at = end
        }
    }

    companion object {
        const val MAX_PLAINTEXT = NoiseFraming.MAX_MESSAGE - CipherState.TAG_SIZE
    }
}

/** What one Wi-Fi connection needs to know about the phone, read when it is needed. */
interface WifiIdentity {
    /** Null before enrolment: then nobody can hold a certificate, and nothing is served. */
    fun deviceId(): Bytes?

    /** The phone's Noise static private key. */
    fun staticPrivate(): ByteArray

    fun linkContext(deviceId: Bytes): LinkContext

    /** A certificate made at [issuedMs] was admitted ([LinkCert.forgetTime] needs the newest). */
    fun admitted(issuedMs: Long) {}
}

/** How a Wi-Fi connection ended, for the developer log. */
sealed interface WifiEnd {
    data object HandshakeFailed : WifiEnd
    data class NotLinked(val problem: LinkProblem) : WifiEnd
    data class Served(val end: SessionEnd) : WifiEnd
}

/**
 * One Wi-Fi connection: the handshake, the computer's link certificate, then
 * the session, exactly as over USB. A computer without a good certificate
 * gets a BYE saying `not_linked`, encrypted, and nothing else.
 *
 * [session] runs the session of a computer that was admitted. Until then the
 * other side is a stranger, which must not count as a connected computer.
 */
class WifiConnection(
    private val identity: WifiIdentity,
    private val backend: SessionBackend,
    private val session: (() -> SessionEnd) -> SessionEnd = { it() },
) {
    /** Runs until the connection ends. Never throws. */
    fun serve(input: InputStream, output: OutputStream): WifiEnd {
        val deviceId = identity.deviceId() ?: return WifiEnd.HandshakeFailed
        val responder = NoiseResponder(identity.staticPrivate(), WIFI_PROLOGUE_PREFIX + deviceId.toByteArray())
        val cert: ByteArray
        val ciphers: Pair<CipherState, CipherState>
        try {
            responder.readMessage1(NoiseFraming.read(input) ?: return WifiEnd.HandshakeFailed)
            NoiseFraming.write(output, responder.writeMessage2())
            cert = responder.readMessage3(NoiseFraming.read(input) ?: return WifiEnd.HandshakeFailed)
            ciphers = responder.split()
        } catch (e: java.io.IOException) {
            trace.info("handshake failed", "error" to e.javaClass.simpleName)
            return WifiEnd.HandshakeFailed
        }
        val (receive, send) = ciphers
        val secureInput = NoiseInput(input, receive)
        val secureOutput = NoiseOutput(output, send)
        val remoteStatic = Bytes(checkNotNull(responder.remoteStatic))
        fun check(): LinkProblem? =
            if (identity.deviceId() != deviceId) LinkProblem.WRONG_DEVICE else LinkCert.check(cert, remoteStatic, identity.linkContext(deviceId))
        val problem = check()
        if (problem != null) {
            trace.info("computer refused: its link certificate does not admit it", "problem" to problem.code)
            try {
                Frame.write(secureOutput, FrameType.BYE, CanonicalJson.encode(Json.Obj(mapOf("reason" to Json.Str(NOT_LINKED)))))
            } catch (e: java.io.IOException) {
                // The computer is gone already.
            }
            return WifiEnd.NotLinked(problem)
        }
        identity.admitted(LinkCert.issuedMs(cert))
        // Asked again before each answer, so a computer that is forgotten, or
        // whose key is removed, is cut off in the middle of a connection too.
        val watched = object : SessionBackend by backend {
            override fun refusal(): String? = check()?.let {
                trace.info("computer no longer admitted", "problem" to it.code)
                NOT_LINKED
            } ?: backend.refusal()
        }
        return WifiEnd.Served(session { SessionServer(watched).serve(secureInput, secureOutput) })
    }

    companion object {
        val WIFI_PROLOGUE_PREFIX = "QuitLock wifi 1".toByteArray(Charsets.US_ASCII)
        private const val NOT_LINKED = "not_linked"
    }
}
