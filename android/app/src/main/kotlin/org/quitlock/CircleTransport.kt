package org.quitlock

import org.quitlock.circle.protocol.ServerAddress
import org.quitlock.circle.protocol.Transport
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URI
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/**
 * The only file in QuitLock that opens a network connection
 * (docs/src/design/invariants.md, "No third-party services"): one signed
 * message to the server of a group the holder joined, and its answer. Only
 * [Circle] uses it, and it sends nothing while the phone is in no group.
 * scripts/check-invariants.sh fails the build if either stops being true of
 * the code.
 *
 * What comes back is not trusted: `android/circle` checks it. This only keeps
 * a wrong or hostile server from holding the phone up or filling its memory.
 */
internal class CircleTransport(private val limitMs: Long = LIMIT_MS) : Transport {

    override fun send(address: ServerAddress, message: ByteArray): ByteArray {
        // ServerAddress also lets plain HTTP to this same device through, for trying a server out.
        if (!address.url.startsWith("https://") && !BuildConfig.DEBUG) throw IOException("only HTTPS")
        val connection = try {
            URI(address.url + "/phone").toURL().openConnection() as HttpURLConnection
        } catch (e: RuntimeException) {
            throw IOException("the address cannot be used", e)
        }
        // A read's time limit starts again with every byte, so a server could
        // keep one going for ever: this ends the whole exchange.
        val cutOff = timer.schedule({ connection.disconnect() }, limitMs, TimeUnit.MILLISECONDS)
        try {
            return exchange(connection, message)
        } catch (e: RuntimeException) {
            // Android reports some network failures this way, such as SecurityException.
            throw IOException("the connection failed", e)
        } finally {
            cutOff.cancel(false)
            connection.disconnect()
        }
    }

    private fun exchange(connection: HttpURLConnection, message: ByteArray): ByteArray {
        connection.requestMethod = "POST"
        connection.connectTimeout = CONNECT_MS
        connection.readTimeout = READ_MS
        connection.useCaches = false
        // The message is for this server alone, and it is signed for it by name.
        connection.instanceFollowRedirects = false
        connection.doOutput = true
        // A length given ahead also keeps Android from sending the message twice by itself.
        connection.setFixedLengthStreamingMode(message.size)
        connection.setRequestProperty("Content-Type", "application/octet-stream")
        connection.setRequestProperty("Accept-Encoding", "identity")
        // Android would keep it open for the next message, usually many minutes away.
        connection.setRequestProperty("Connection", "close")
        // Otherwise Android names the phone's model and version here.
        connection.setRequestProperty("User-Agent", "QuitLock")
        connection.outputStream.use { it.write(message) }
        val code = connection.responseCode
        if (code != HttpURLConnection.HTTP_OK) throw IOException("the server answered $code")
        val answer = ByteArrayOutputStream()
        connection.inputStream.use { input ->
            val buffer = ByteArray(16 * 1024)
            while (true) {
                val read = input.read(buffer)
                if (read < 0) break
                if (answer.size() + read > MAX_ANSWER) throw IOException("the server's answer is too long")
                answer.write(buffer, 0, read)
            }
        }
        return answer.toByteArray()
    }

    private companion object {
        const val CONNECT_MS = 10_000
        const val READ_MS = 20_000

        /** One message and its answer, from start to end. */
        const val LIMIT_MS = 60_000L

        /** As docs/src/protocol/group-server.md, "Signed messages". */
        const val MAX_ANSWER = 2 * 1024 * 1024

        val timer = Executors.newSingleThreadScheduledExecutor { Thread(it, "quitlock-group-limit").apply { isDaemon = true } }
    }
}
