package org.quitlock

import android.content.Context
import dev.t342.tracemark.Tracemark
import dev.t342.tracemark.logger
import dev.t342.tracemark.otlp.otlp
import dev.t342.tracemark.otlp.otlpSink
import kotlin.time.Duration.Companion.seconds

/** The developer log (docs/src/dev/debugging.md). */
private val trace = logger("LogStream")

/**
 * Dev builds only: send the log live to a developer's computer, over the
 * local network, with tracemark-otlp (docs/src/dev/debugging.md). This is
 * the one network connection QuitLock's code makes, and only in a dev
 * build: the debug source set and `debugImplementation` keep it out of
 * release builds, and scripts/check-invariants.sh checks both
 * (an owner decision of 2026-12-14, docs/src/dev/decisions.md).
 *
 * Started from the developer tools screen. The address is kept, so the
 * stream comes back after a crash or a restart until it is stopped. While
 * it runs, [LinkService] keeps the process in the foreground: Android
 * freezes a cached process, and a frozen one sent nothing until the app was
 * opened again (seen on a Galaxy S20 FE, 2026-12-14).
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
            LinkService.update(context)
            trace.info("live log stream resumed at process start", "endpoint" to endpoint)
        } catch (e: Throwable) {
            trace.warn("could not resume the live log stream", cause = e)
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
        LinkService.update(context)
        trace.info("live log stream started", "endpoint" to url, "has_token" to (secret != null))
        return "Sending the log to $url. A notification keeps the app running while it does."
    }

    /** Stop sending, and forget the address. */
    fun stop(context: Context): String {
        trace.info("live log stream stopping")
        Tracemark.update { removeSink("otlp") }
        prefs(context).edit().clear().apply()
        LinkService.update(context)
        return "Stopped."
    }

    /** Whether the stream is on. */
    val on: Boolean get() = Tracemark.otlpSink != null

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
                // tracemark-server shows the phone as lost after three missed
                // heartbeats, so a frozen or killed process is noticed.
                heartbeat = 5.seconds
            }
        }
    }

    /** Device-protected, like the app's state, so it can be read at boot before the first unlock. */
    private fun prefs(context: Context) =
        context.applicationContext.createDeviceProtectedStorageContext().getSharedPreferences(FILE, Context.MODE_PRIVATE)
}
