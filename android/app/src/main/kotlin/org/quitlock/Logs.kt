package org.quitlock

import android.content.Context
import dev.t342.tracemark.Preset
import dev.t342.tracemark.Tracemark
import dev.t342.tracemark.dump
import dev.t342.tracemark.dumpText
import dev.t342.tracemark.dumps
import dev.t342.tracemark.install
import dev.t342.tracemark.logger
import org.quitlock.core.Meters
import java.util.Date

/**
 * Logging, through Tracemark (docs/src/dev/debugging.md). Set up once when
 * the process starts. A dump (the phone, QuitLock's state, metrics and recent
 * records in one text file) is written on a crash, on a contained failure,
 * and when the user saves one from Settings.
 *
 * Log lines say what QuitLock did: codes, counts, durations, key IDs. They
 * never name a site the user visits or an app they use
 * (docs/src/design/invariants.md, "No monitoring"), and never hold a secret,
 * a signature or key bytes.
 *
 * Nothing here may throw: logging is a help, and the app must start and
 * keep running without it.
 */
object Logs {
    private val log = logger("Logs")

    /** At most one dump for contained failures in this long, so a failing reconnect loop cannot fill storage. */
    private const val CONTAINED_GAP_MS = 60_000L

    /** Dumps kept on the phone: writing one deletes the oldest beyond this. */
    private const val KEEP_DUMPS = 5

    /**
     * Field names whose value is never written, in Logcat, a dump or the live
     * stream. Nothing logs these; this is for the line that one day does by
     * mistake. It checks names only, so a secret inside a message would still show.
     */
    private val REDACTED = arrayOf("token", "pin", "password", "secret", "phrase", "signature", "payload")

    /** The dump's "state" section, kept ready as text ([noteState]). */
    @Volatile
    private var state = "not known yet"

    @Volatile
    private var lastContainedDumpMs = 0L

    /** Start logging. Called right after [Crashes.install], so a crash is dumped first and then recorded. */
    fun install(context: Context) {
        try {
            val dev = BuildConfig.DEBUG
            Tracemark.install(context, if (dev) Preset.Development else Preset.Release) {
                appName = "QuitLock"
                rootPackage("org.quitlock")
                ringBuffer(if (dev) 2000 else 1000)
                logDeviceInfo = true
                redact(*REDACTED)
                // Tracemark dumps, then passes the crash on to Crashes' handler.
                dumpOnCrash = true
                keepDumps = KEEP_DUMPS
                // What every thread was doing: a stuck upkeep or connection shows as a stack.
                dumpThreads = true
                dumpSection("state") { state }
            }
        } catch (ignored: Throwable) {
            // Tracemark keeps its default (Logcat at Info).
        }
    }

    /**
     * What a dump says of QuitLock's state, as it was when this was called.
     * Kept as finished text because a dump may be written by a crashing
     * thread: reading the state then could wait for a lock another thread
     * holds, and the crash would hang the app instead of ending it.
     */
    fun noteState(vararg facts: Pair<String, Any?>) {
        state = buildString {
            appendLine("as of: ${Date()}")
            facts.forEach { (name, value) -> appendLine("$name: ${value ?: "none"}") }
        }
    }

    /** A connection or task failed and only it ended ([Crashes.contained]): log it and dump, at most once a minute. */
    fun contained(thread: String, error: Throwable) {
        try {
            Meters.failuresContained.inc()
            log.error("contained failure", "thread" to thread, cause = error)
            val now = System.currentTimeMillis()
            if (now - lastContainedDumpMs < CONTAINED_GAP_MS) return
            lastContainedDumpMs = now
            Tracemark.dump(reason = "contained failure on $thread: ${error.javaClass.name}", cause = error)
        } catch (ignored: Throwable) {
        }
    }

    /**
     * What Settings saves: a dump made now, then the dumps already on the
     * phone (crashes and contained failures), newest first.
     */
    fun report(): String = buildString {
        append(Tracemark.dumpText(reason = "saved from Settings"))
        for (file in Tracemark.dumps()) {
            appendLine()
            appendLine("==== ${file.name} ====")
            append(runCatching { file.readText() }.getOrDefault("(could not be read)\n"))
        }
    }
}
