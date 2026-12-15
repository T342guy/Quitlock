package org.quitlock

import android.content.Context
import dev.t342.tracemark.Tracemark
import dev.t342.tracemark.otlp.otlp
import dev.t342.tracemark.otlp.otlpSink

/**
 * Dev builds only: send the log live to a developer's computer, over the
 * local network, with tracemark-otlp (docs/src/dev/debugging.md). This is
 * the one network connection QuitLock's code makes, and only in a dev
 * build: the debug source set and `debugImplementation` keep it out of
 * release builds, and scripts/check-invariants.sh checks both
 * (an owner decision of 2026-12-14, docs/src/dev/decisions.md).
 *
 * Started from the developer tools screen. The address is kept, so the
 * stream comes back after a crash or a restart until it is stopped.
 */
object LogStream {
    private const val FILE = "log_stream"
    private const val KEY_ENDPOINT = "endpoint"
    private const val KEY_TOKEN = "token"

    /** At process start: resume the stream if one was running. Never throws. */
    fun restore(context: Context) {
        try {
            val prefs = prefs(context)
            val endpoint = prefs.getString(KEY_ENDPOINT, null) ?: return
            send(endpoint, prefs.getString(KEY_TOKEN, null))
        } catch (ignored: Throwable) {
        }
    }

    /**
     * Start sending to [endpoint], such as `http://192.168.1.20:4318`
     * (tracemark-server's address). Returns what to tell the developer.
     */
    fun start(context: Context, endpoint: String, token: String?): String {
        val url = endpoint.trim().trimEnd('/')
        if (!url.startsWith("http://") && !url.startsWith("https://")) {
            return "The address must start with http:// or https://, for example http://192.168.1.20:4318."
        }
        val secret = token?.trim()?.ifEmpty { null }
        send(url, secret)
        prefs(context).edit().putString(KEY_ENDPOINT, url).putString(KEY_TOKEN, secret).apply()
        return "Sending the log to $url."
    }

    /** Stop sending, and forget the address. */
    fun stop(context: Context): String {
        Tracemark.update { removeSink("otlp") }
        prefs(context).edit().clear().apply()
        return "Stopped."
    }

    /** One line for the developer tools screen. */
    fun status(context: Context): String {
        val sink = Tracemark.otlpSink ?: return "Off."
        val endpoint = prefs(context).getString(KEY_ENDPOINT, null)
        return "Sending to $endpoint: ${sink.sentBatches.get()} batches sent, " +
            "${sink.failedSends.get()} failed, ${sink.dropped.get()} records dropped."
    }

    private fun send(endpoint: String, token: String?) {
        Tracemark.update {
            otlp {
                this.endpoint = endpoint
                this.token = token
                serviceName = "quitlock"
            }
        }
    }

    /** Device-protected, like the app's state, so it can be read at boot before the first unlock. */
    private fun prefs(context: Context) =
        context.applicationContext.createDeviceProtectedStorageContext().getSharedPreferences(FILE, Context.MODE_PRIVATE)
}
