package org.quitlock.core

import org.bouncycastle.math.ec.rfc8032.Ed25519
import java.io.InputStream
import java.io.OutputStream
import java.io.PipedInputStream
import java.io.PipedOutputStream
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull

/** One Wi-Fi connection on the phone, driven end to end by a computer in the test. */
class WifiConnectionTest {
    private val now = 1_800_000_000_000L
    private val deviceId = Bytes(ByteArray(16) { 0x51 })
    private val phoneStatic = X25519Keys.newPrivate()
    private val owner = ByteArray(32) { 3 }
    private val ownerPublic = ByteArray(32).also { Ed25519.generatePublicKey(owner, 0, it, 0) }
    private val pool = Executors.newSingleThreadExecutor()

    @AfterTest
    fun stop() {
        pool.shutdownNow()
    }

    private val identity = object : WifiIdentity {
        override fun deviceId() = deviceId
        override fun staticPrivate() = phoneStatic
        override fun linkContext(deviceId: Bytes) = LinkContext(deviceId, enrolled, now, forgetMs)
        override fun admitted(issuedMs: Long) {
            admitted = issuedMs
        }
    }

    @Volatile private var enrolled = listOf(Bytes(ownerPublic))
    @Volatile private var forgetMs: Long? = null
    @Volatile private var admitted: Long? = null

    private val backend = object : SessionBackend {
        override fun hello() = Json.Obj(mapOf("protocol" to Json.Num(2)))
        override fun request(op: String, request: Json.Obj) = Json.Obj(mapOf("op" to Json.Str(op)))
        override fun bundle(bytes: ByteArray, apk: ByteArray?) = BundleResult(ResultCode.MALFORMED)
    }

    private fun cert(signer: ByteArray, linkKey: ByteArray, forDevice: Bytes = deviceId): ByteArray {
        val payload = CanonicalJson.encode(
            Json.Obj(
                mapOf(
                    "device_id" to Json.Str(forDevice.toHex()),
                    "expires" to Json.Num(now + 86_400_000),
                    "issued" to Json.Num(now),
                    "link_key" to Json.Str(Bytes(linkKey).toHex()),
                    "type" to Json.Str("wifi_link"),
                    "v" to Json.Num(1),
                )
            )
        )
        val message = "QuitLock wifi link v1".toByteArray(Charsets.US_ASCII) + byteArrayOf(0) + payload
        val signature = ByteArray(64).also { Ed25519.sign(signer, 0, message, 0, message.size, it, 0) }
        val public = ByteArray(32).also { Ed25519.generatePublicKey(signer, 0, it, 0) }
        return "QLL1".toByteArray(Charsets.US_ASCII) +
            byteArrayOf((payload.size ushr 8).toByte(), payload.size.toByte()) + payload + keyId(Bytes(public)).toByteArray() + signature
    }

    /** The phone serving on one pipe pair, while the computer uses the other ends. */
    private class Wire {
        val toPhone = PipedOutputStream()
        val phoneIn = PipedInputStream(toPhone, 1 shl 20)
        val toComputer = PipedOutputStream()
        val computerIn = PipedInputStream(toComputer, 1 shl 20)
    }

    private fun serve(wire: Wire) = pool.submit<WifiEnd> {
        WifiConnection(identity, backend).serve(wire.phoneIn, wire.toComputer).also { wire.toComputer.close() }
    }

    private fun handshake(wire: Wire, computerStatic: ByteArray, cert: (ByteArray) -> ByteArray, prologueDevice: Bytes = deviceId): Pair<CipherState, CipherState> {
        val computer = NoiseInitiator(computerStatic, WifiConnection.WIFI_PROLOGUE_PREFIX + prologueDevice.toByteArray())
        NoiseFraming.write(wire.toPhone, computer.writeMessage1())
        computer.readMessage2(NoiseFraming.read(wire.computerIn)!!)
        NoiseFraming.write(wire.toPhone, computer.writeMessage3(cert(computer.staticPublic)))
        return computer.split()
    }

    private fun frames(input: InputStream): List<Frame> = generateSequence { Frame.read(input) }.toList()

    @Test
    fun aLinkedComputerIsServedAsOverUsb() {
        val wire = Wire()
        val result = serve(wire)
        val (send, receive) = handshake(wire, X25519Keys.newPrivate(), { cert(owner, it) })
        val output: OutputStream = NoiseOutput(wire.toPhone, send)
        val input = NoiseInput(wire.computerIn, receive)
        Frame.write(output, FrameType.REQUEST, CanonicalJson.encode(Json.Obj(mapOf("op" to Json.Str("status")))))
        Frame.write(output, FrameType.BYE)
        val sent = frames(input)
        assertEquals(listOf(FrameType.HELLO, FrameType.RESPONSE), sent.map { it.type })
        assertEquals(WifiEnd.Served(SessionEnd.BYE), result.get(10, TimeUnit.SECONDS))
    }

    @Test
    fun aComputerWithoutAGoodCertificateGetsOnlyNotLinked() {
        val wire = Wire()
        val result = serve(wire)
        val stranger = ByteArray(32) { 9 }
        val (_, receive) = handshake(wire, X25519Keys.newPrivate(), { cert(stranger, it) })
        val sent = frames(NoiseInput(wire.computerIn, receive))
        assertEquals(1, sent.size)
        assertEquals(FrameType.BYE, sent[0].type)
        assertEquals(Json.Str("not_linked"), (CanonicalJson.parse(sent[0].body) as Json.Obj)["reason"])
        assertEquals(WifiEnd.NotLinked(LinkProblem.UNKNOWN_KEY), result.get(10, TimeUnit.SECONDS))
    }

    /** Forgetting, and removing the key that signed, also end a connection that is already open. */
    @Test
    fun aComputerForgottenWhileConnectedIsCutOff() {
        val ways = listOf<() -> Unit>({ forgetMs = LinkCert.forgetTime(now, admitted) }, { enrolled = emptyList() })
        for (forget in ways) {
            enrolled = listOf(Bytes(ownerPublic))
            forgetMs = null
            val wire = Wire()
            val result = serve(wire)
            val (send, receive) = handshake(wire, X25519Keys.newPrivate(), { cert(owner, it) })
            val output = NoiseOutput(wire.toPhone, send)
            val input = NoiseInput(wire.computerIn, receive)
            val status = CanonicalJson.encode(Json.Obj(mapOf("op" to Json.Str("status"))))
            Frame.write(output, FrameType.REQUEST, status)
            assertEquals(listOf(FrameType.HELLO, FrameType.RESPONSE), List(2) { Frame.read(input)!!.type })
            forget()
            Frame.write(output, FrameType.REQUEST, status)
            val last = Frame.read(input)!!
            assertEquals(FrameType.BYE, last.type)
            assertEquals(Json.Str("not_linked"), (CanonicalJson.parse(last.body) as Json.Obj)["reason"])
            assertEquals(WifiEnd.Served(SessionEnd.REFUSED), result.get(10, TimeUnit.SECONDS))
        }
    }

    /** A computer whose clock is ahead has a certificate from the future: Forget must cover it too. */
    @Test
    fun forgettingCoversACertificateFromAFastClock() {
        assertEquals(now, LinkCert.forgetTime(now, null))
        assertEquals(now, LinkCert.forgetTime(now, now - 1000))
        assertEquals(now + 60_001, LinkCert.forgetTime(now, now + 60_000))
    }

    /** Only a computer that was admitted has a session: a stranger must not show as a connected computer. */
    @Test
    fun aStrangerNeverCountsAsConnected() {
        val wire = Wire()
        val sessions = java.util.concurrent.atomic.AtomicInteger()
        val result = pool.submit<WifiEnd> {
            WifiConnection(identity, backend) { sessions.incrementAndGet(); it() }.serve(wire.phoneIn, wire.toComputer).also { wire.toComputer.close() }
        }
        handshake(wire, X25519Keys.newPrivate(), { cert(ByteArray(32) { 9 }, it) })
        assertIs<WifiEnd.NotLinked>(result.get(10, TimeUnit.SECONDS))
        assertEquals(0, sessions.get())
        assertNull(admitted)
    }

    @Test
    fun aHandshakeForAnotherPhoneFails() {
        val wire = Wire()
        val result = serve(wire)
        val computer = NoiseInitiator(X25519Keys.newPrivate(), WifiConnection.WIFI_PROLOGUE_PREFIX + ByteArray(16) { 7 })
        NoiseFraming.write(wire.toPhone, computer.writeMessage1())
        NoiseFraming.read(wire.computerIn)
        // Message 2 decrypts on neither side: the computer cannot read the
        // phone's key, and whatever it sends next is refused.
        NoiseFraming.write(wire.toPhone, ByteArray(80))
        assertIs<WifiEnd.HandshakeFailed>(result.get(10, TimeUnit.SECONDS))
    }

    @Test
    fun aMessageChangedOnTheWayEndsTheConnection() {
        val wire = Wire()
        val result = serve(wire)
        val (send, receive) = handshake(wire, X25519Keys.newPrivate(), { cert(owner, it) })
        assertEquals(FrameType.HELLO, Frame.read(NoiseInput(wire.computerIn, receive))?.type)
        val message = send.encrypt(ByteArray(0), byteArrayOf(FrameType.BYE.code.toByte(), 0, 0, 0, 0))
        message[0] = (message[0].toInt() xor 1).toByte()
        NoiseFraming.write(wire.toPhone, message)
        assertEquals(WifiEnd.Served(SessionEnd.CLOSED), result.get(10, TimeUnit.SECONDS))
    }

    @Test
    fun probesAreAnsweredOnceAndNotTooOften() {
        var clock = 0L
        val gate = ProbeGate { clock }
        val nonce = Bytes(ByteArray(16) { 1 })
        assertEquals(true, gate.allow(nonce))
        assertEquals(false, gate.allow(nonce))
        repeat(ProbeGate.PER_SECOND - 1) { assertEquals(true, gate.allow(Bytes(ByteArray(16) { i -> (it + 2).toByte() }))) }
        assertEquals(false, gate.allow(Bytes(ByteArray(16) { 99 })))
        clock += 1000
        assertEquals(true, gate.allow(Bytes(ByteArray(16) { 99 })))
        clock += ProbeGate.REMEMBER_MS + 1
        assertEquals(true, gate.allow(nonce))
        assertNull(WifiProbe.nonceFor(deviceId, ByteArray(WifiProbe.PROBE_SIZE)))
    }
}
