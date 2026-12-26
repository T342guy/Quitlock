package org.quitlock

import org.quitlock.core.Bytes
import org.quitlock.core.CanonicalJson
import org.quitlock.core.CipherState
import org.quitlock.core.Frame
import org.quitlock.core.FrameType
import org.quitlock.core.Json
import org.quitlock.core.NoiseInitiator
import org.quitlock.core.NoiseInput
import org.quitlock.core.NoiseOutput
import org.quitlock.core.WifiConnection
import org.quitlock.core.X25519Keys
import java.io.DataInputStream
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Socket

/**
 * A computer on the phone's network, for tests: it does what the desktop
 * programs do (docs/src/protocol/wifi.md) over real sockets, from the phone
 * itself. Test code only: the app never opens a connection of its own.
 */
class WifiComputer(address: InetAddress, port: Int, private val signer: TestSigner, private val deviceId: Bytes) : AutoCloseable {
    private val socket = Socket().apply {
        connect(InetSocketAddress(address, port), 5_000)
        soTimeout = 10_000
    }
    private val input = DataInputStream(socket.inputStream)
    private lateinit var secureInput: NoiseInput
    private lateinit var secureOutput: NoiseOutput

    /** Handshake with a certificate made now. Returns the phone's static key, as message 2 proved it. */
    fun link(): Bytes {
        val computer = NoiseInitiator(X25519Keys.newPrivate(), WifiConnection.WIFI_PROLOGUE_PREFIX + deviceId.toByteArray())
        send(computer.writeMessage1())
        val phone = computer.readMessage2(receive())
        send(computer.writeMessage3(signer.linkCert(deviceId, Bytes(computer.staticPublic), System.currentTimeMillis())))
        val (sending, receiving) = computer.split() as Pair<CipherState, CipherState>
        secureInput = NoiseInput(input, receiving)
        secureOutput = NoiseOutput(socket.outputStream, sending)
        return Bytes(phone)
    }

    /** The phone's next frame, or null once it has closed the connection. */
    fun next(): Pair<FrameType, Json.Obj>? = Frame.read(secureInput)?.let { it.type to CanonicalJson.parse(it.body) as Json.Obj }

    fun ask(op: String): Pair<FrameType, Json.Obj>? {
        Frame.write(secureOutput, FrameType.REQUEST, CanonicalJson.encode(Json.Obj(mapOf("op" to Json.Str(op)))))
        return next()
    }

    private fun send(message: ByteArray) {
        socket.outputStream.write(byteArrayOf((message.size ushr 8).toByte(), message.size.toByte()) + message)
    }

    private fun receive() = ByteArray(input.readUnsignedShort()).also(input::readFully)

    override fun close() = socket.close()
}
