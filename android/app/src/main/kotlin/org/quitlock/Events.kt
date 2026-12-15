package org.quitlock

import android.content.Context
import dev.t342.tracemark.atMostEvery
import dev.t342.tracemark.logger
import org.quitlock.core.EventLog
import org.quitlock.core.LogStore
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import kotlin.time.Duration.Companion.minutes

/**
 * The developer log (docs/src/dev/debugging.md): failures to read or write
 * the history file. Never an entry's contents, which may name an app.
 */
private val trace = logger("Events")

/**
 * The phone's one event log (docs/src/protocol/event-log.md), shared by every part of the
 * app. The computer reads it with `quitlock log pull`.
 */
object Events {
    @Volatile
    private var instance: EventLog? = null
    private var store: FileLogStore? = null

    fun get(context: Context): EventLog =
        instance ?: synchronized(this) {
            instance ?: FileLogStore(context.applicationContext).let { fresh ->
                store = fresh
                EventLog(fresh, System::currentTimeMillis).also { instance = it }
            }
        }

    /** Every entry, oldest first, exactly as stored: what `quitlock log verify` checks. */
    fun lines(context: Context): List<String> {
        get(context)
        return synchronized(this) { store!! }.lines()
    }
}

/**
 * One line per entry in a file in device-protected storage, so the log can
 * be written at boot before the first unlock. Each append is synced to disk
 * before it returns. A failure to write never stops what was being logged.
 */
private class FileLogStore(context: Context) : LogStore {
    private val file = File(context.createDeviceProtectedStorageContext().noBackupFilesDir, "events.log")

    /** This process is the only writer, so the file is read once. */
    private var cache: MutableList<String>? = null

    @Synchronized
    override fun lines(): List<String> = loaded().toList()

    private fun loaded(): MutableList<String> = cache ?: try {
        if (file.exists()) file.readLines(Charsets.UTF_8).filter { it.isNotEmpty() }.toMutableList() else mutableListOf()
    } catch (e: IOException) {
        trace.error("could not read the history file", "then" to "this process starts from an empty history, so the chain breaks", cause = e)
        mutableListOf()
    }.also { cache = it }

    @Synchronized
    override fun append(line: String) {
        loaded() += line
        try {
            FileOutputStream(file, true).use { out ->
                out.write((line + "\n").toByteArray(Charsets.UTF_8))
                out.fd.sync()
            }
        } catch (e: IOException) {
            // Logging must not break enforcement.
            trace.atMostEvery(1.minutes, "append-failed")
                ?.error("could not write a history entry", "then" to "kept in memory only, until the process ends", cause = e)
        }
    }

    @Synchronized
    override fun keepLast(count: Int) {
        val kept = loaded().takeLast(count)
        cache = kept.toMutableList()
        try {
            val partial = File(file.parentFile, "events.log.part")
            FileOutputStream(partial).use { out ->
                out.write(kept.joinToString("") { it + "\n" }.toByteArray(Charsets.UTF_8))
                out.fd.sync()
            }
            partial.renameTo(file)
        } catch (e: IOException) {
            trace.warn("could not trim the history file", "then" to "tried again at the next trim", cause = e)
        }
    }
}
