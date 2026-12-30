/* Reaching a server over HTTP, as the Android app will. */
package org.quitlock.circle.simphone

import org.quitlock.circle.protocol.ServerAddress
import org.quitlock.circle.protocol.Transport
import java.io.IOException
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.time.Duration

class HttpTransport : Transport {
    private val client = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10)).build()

    override fun send(address: ServerAddress, message: ByteArray): ByteArray {
        val request = HttpRequest.newBuilder(URI("${address.url}/phone"))
            .timeout(Duration.ofSeconds(30))
            .header("Content-Type", "application/octet-stream")
            .POST(HttpRequest.BodyPublishers.ofByteArray(message))
            .build()
        val answer = try {
            client.send(request, HttpResponse.BodyHandlers.ofByteArray())
        } catch (e: InterruptedException) {
            Thread.currentThread().interrupt()
            throw IOException("interrupted", e)
        }
        if (answer.statusCode() != 200) throw IOException("the server answered ${answer.statusCode()}")
        return answer.body()
    }
}
