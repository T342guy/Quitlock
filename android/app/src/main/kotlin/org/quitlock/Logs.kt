package org.quitlock

import android.content.Context
import android.os.Environment
import dev.t342.tracemark.DumpTarget
import dev.t342.tracemark.Preset
import dev.t342.tracemark.Tracemark
import dev.t342.tracemark.dump
import dev.t342.tracemark.install
import dev.t342.tracemark.logger
import java.io.ByteArrayOutputStream
import java.io.File

/**
 * Logging, through Tracemark (docs/src/dev/debugging.md). Set up once when
 * the process starts. A dump (recent records, settings and metrics in one
 * text file) is written on a crash, on a contained failure, and when the
 * user saves one from Settings.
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

    /** Dumps kept on the phone; older ones are deleted at start. */
    private const val KEEP_DUMPS = 5

    @Volatile
    private var lastContainedDumpMs = 0L

    /** Start logging. Called right after [Crashes.install], so a crash is dumped first and then recorded. */
    fun install(context: Context) {
        try {
            val dev = BuildConfig.DEBUG
            Tracemark.install(context, if (dev) Preset.Development else Preset.Release) {
                appName = "QuitLock"
                rootPackage("org.quitlock")
                ringBuffer(if (dev) 2000 else 500)
                // Tracemark dumps, then passes the crash on to Crashes' handler.
                dumpOnCrash = true
            }
        } catch (ignored: Throwable) {
            // Tracemark keeps its default (Logcat at Info).
        }
        try {
            dumps(context).drop(KEEP_DUMPS).forEach { it.delete() }
        } catch (ignored: Throwable) {
            // Storage not ready (before the first unlock): try again next start.
        }
    }

    /** A connection or task failed and only it ended ([Crashes.contained]): log it and dump, at most once a minute. */
    fun contained(thread: String, error: Throwable) {
        try {
            log.error("contained failure", "thread" to thread, cause = error)
            val now = System.currentTimeMillis()
            if (now - lastContainedDumpMs < CONTAINED_GAP_MS) return
            lastContainedDumpMs = now
            Tracemark.dump(reason = "contained failure on $thread: ${error.javaClass.name}")
        } catch (ignored: Throwable) {
        }
    }

    /**
     * What Settings saves: a dump made now, then the dumps already on the
     * phone (crashes and contained failures), newest first. Null if not even
     * the new dump could be made.
     */
    fun report(context: Context): String? {
        val now = ByteArrayOutputStream()
        if (Tracemark.dump(DumpTarget.Stream(now), reason = "saved from Settings") == null) return null
        return buildString {
            append(now.toString(Charsets.UTF_8.name()))
            for (file in runCatching { dumps(context) }.getOrDefault(emptyList())) {
                appendLine()
                appendLine("==== ${file.name} ====")
                append(runCatching { file.readText() }.getOrDefault("(could not be read)\n"))
            }
        }
    }

    /**
     * The dumps on the phone, newest first. They are where Tracemark's
     * `DumpTarget.Documents` puts them (its `resolveDirectory` on Android):
     * the app's own external Documents folder, removed with the app.
     */
    private fun dumps(context: Context): List<File> {
        val base = context.getExternalFilesDir(Environment.DIRECTORY_DOCUMENTS) ?: context.filesDir
        val files = File(base, "tracemark").listFiles { f -> f.isFile && f.name.contains("-dump-") } ?: return emptyList()
        return files.sortedByDescending { it.lastModified() }
    }
}
