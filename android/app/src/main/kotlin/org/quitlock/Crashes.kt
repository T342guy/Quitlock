package org.quitlock

import android.content.Context
import java.io.File

/**
 * What went wrong in the app, kept so the main screen cannot trap anyone by
 * crashing (docs/src/design/enforcement.md, "When the app fails").
 *
 * Two kinds of record: a crash (the process died) and a contained failure (a
 * connection thread failed and only that connection ended). Each record is
 * the time, the thread's name and the exception's class: never a message,
 * which could hold data. The file stays on the phone, as the history does.
 */
object Crashes {
    private const val FILE = "crashes"
    private const val KEEP = 20

    /** How many crashes of the main screen within [WINDOW_MS] send it to recovery. */
    const val LOOP_COUNT = 2
    const val WINDOW_MS = 10 * 60 * 1000L

    data class Record(val timeMs: Long, val thread: String, val what: String, val contained: Boolean)

    @Volatile
    private var dir: File? = null

    /**
     * Record every crash, then let Android end the process as it would have.
     * Called first thing when the process starts.
     */
    fun install(context: Context) {
        dir = context.applicationContext.noBackupFilesDir
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, error ->
            try {
                note(thread.name, error, contained = false)
            } catch (ignored: Throwable) {
                // Recording must never stand in the way of the crash itself.
            }
            previous?.uncaughtException(thread, error)
        }
    }

    /** Record a failure that only ended one connection or task. */
    fun contained(thread: String, error: Throwable) {
        try {
            note(thread, error, contained = true)
        } catch (ignored: Throwable) {
        }
        Logs.contained(thread, error)
    }

    @Synchronized
    private fun note(thread: String, error: Throwable, contained: Boolean) {
        val file = File(dir ?: return, FILE)
        val line = listOf(System.currentTimeMillis().toString(), clean(thread), clean(error.javaClass.name), if (contained) "contained" else "crash")
            .joinToString("|")
        val lines = (read(file) + line).takeLast(KEEP)
        val temp = File(file.path + ".tmp")
        temp.writeText(lines.joinToString("\n", postfix = "\n"))
        temp.renameTo(file)
    }

    private fun clean(text: String) = text.replace('|', '/').replace('\n', ' ').take(120)

    private fun read(file: File): List<String> = try {
        if (file.exists()) file.readLines().filter { it.isNotBlank() } else emptyList()
    } catch (e: Exception) {
        emptyList()
    }

    /** Every record kept, oldest first. A damaged file reads as empty. */
    @Synchronized
    fun records(context: Context): List<Record> =
        read(File(context.applicationContext.noBackupFilesDir, FILE)).mapNotNull { line ->
            val parts = line.split('|')
            val time = parts.getOrNull(0)?.toLongOrNull() ?: return@mapNotNull null
            if (parts.size < 4) return@mapNotNull null
            Record(time, parts[1], parts[2], parts[3] == "contained")
        }

    /**
     * Whether the main screen has crashed [LOOP_COUNT] times within
     * [WINDOW_MS]: it then opens recovery instead of trying again.
     */
    fun mainScreenLooping(context: Context, nowMs: Long = System.currentTimeMillis()): Boolean =
        records(context).count { !it.contained && it.thread == "main" && nowMs - it.timeMs in 0..WINDOW_MS } >= LOOP_COUNT

    /** The user asked to try the main screen again: forget the main thread's crashes. */
    @Synchronized
    fun forgetMainScreen(context: Context) {
        val file = File(context.applicationContext.noBackupFilesDir, FILE)
        val kept = read(file).filterNot { it.split('|').getOrNull(1) == "main" && it.endsWith("|crash") }
        try {
            file.writeText(kept.joinToString("\n", postfix = if (kept.isEmpty()) "" else "\n"))
        } catch (e: Exception) {
        }
    }

    /**
     * Run [body] on a new thread named [name]. Anything it throws ends that
     * thread's work only: it is recorded, and the app keeps running. For
     * connection and wake-up threads, where a fault must never take the whole
     * app (and with it every way out) down.
     */
    fun thread(name: String, body: () -> Unit): Thread = Thread({
        try {
            body()
        } catch (t: Throwable) {
            contained(name, t)
        }
    }, name)
}
