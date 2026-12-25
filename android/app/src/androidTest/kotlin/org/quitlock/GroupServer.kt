package org.quitlock

import org.quitlock.circle.protocol.Ask
import org.quitlock.circle.protocol.PhoneRequest
import org.quitlock.circle.protocol.ServerAddress
import org.quitlock.circle.protocol.ServerReply
import org.quitlock.circle.protocol.SignedMessage
import java.io.ByteArrayOutputStream
import java.io.Closeable
import java.io.InputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.concurrent.thread

/**
 * A group's server on the device itself, for tests: it takes phones in at
 * once and answers a sync with [reply]. [raw], if set, gets the connection
 * after a request was read, and does with it what a bad server might.
 */
class GroupServer : Closeable {
    private val listening = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
    private val open = CopyOnWriteArrayList<Socket>()

    /** Everything a phone asked, in order, each one signed as it should be. */
    val asks = CopyOnWriteArrayList<Ask>()

    /** Requests of any kind, by their first line. */
    val lines = CopyOnWriteArrayList<String>()

    @Volatile
    var reply: (Ask.Sync) -> ServerReply = { synced() }

    @Volatile
    var raw: ((Socket) -> Unit)? = null

    val address: ServerAddress = checkNotNull(ServerAddress.parse("http://127.0.0.1:${listening.localPort}"))

    init {
        thread(name = "test-group-server", isDaemon = true) {
            while (!listening.isClosed) {
                val socket = try { listening.accept() } catch (_: java.io.IOException) { break }
                open += socket
                thread(isDaemon = true) { runCatching { serve(socket) } }
            }
        }
    }

    fun synced(ask: Ask.Sync? = null) =
        ServerReply.Synced("Tuesday group", "Sam", emptyList(), emptyList(), null, historyFrom = (ask?.history?.size ?: 0).toLong())

    private fun serve(socket: Socket) {
        val input = socket.getInputStream()
        val head = readHead(input)
        lines += head.lineSequence().first()
        val length = Regex("(?i)content-length: (\\d+)").find(head)?.groupValues?.get(1)?.toInt() ?: 0
        val message = ByteArray(length)
        var at = 0
        while (at < length) at += input.read(message, at, length - at).also { check(it > 0) }
        val signed = SignedMessage.decode(message)
        check(signed != null && signed.verifies()) { "not a signed message" }
        val request = checkNotNull(PhoneRequest.parse(signed.payload))
        check(request.server == address.name)
        asks += request.ask
        raw?.let { return it(socket) }
        val answer = when (val ask = request.ask) {
            is Ask.Join -> ServerReply.Asked("Tuesday group")
            is Ask.Sync -> reply(ask)
            else -> ServerReply.Done
        }
        send(socket, "200 OK", answer.encode())
    }

    private fun readHead(input: InputStream): String {
        val head = ByteArrayOutputStream()
        while (!head.toString("US-ASCII").endsWith("\r\n\r\n")) head.write(input.read().also { check(it >= 0) })
        return head.toString("US-ASCII")
    }

    override fun close() {
        listening.close()
        open.forEach { runCatching { it.close() } }
    }

    companion object {
        fun send(socket: Socket, status: String, body: ByteArray, vararg headers: String) {
            val head = (listOf("HTTP/1.1 $status", "Content-Length: ${body.size}", "Connection: close") + headers).joinToString("\r\n")
            socket.getOutputStream().apply {
                write("$head\r\n\r\n".toByteArray(Charsets.US_ASCII))
                write(body)
                flush()
            }
            socket.close()
        }
    }
}
