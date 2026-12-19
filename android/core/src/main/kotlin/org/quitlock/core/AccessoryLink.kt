package org.quitlock.core

import java.io.IOException
import java.io.InputStream
import java.io.InterruptedIOException
import java.io.OutputStream
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/**
 * The USB accessory transport (docs/src/protocol/sessions.md, "Transport"): one link per
 * time the computer's CLI put the phone into accessory mode, carrying one
 * session after another.
 *
 * Why a link outlives sessions: closing an accessory's file descriptor does
 * not wake a thread blocked reading it, and the accessory cannot be opened
 * again until that read returns. So the link opens it once, reads it on one
 * thread until the cable goes, and hands what it reads to the session of the
 * moment. Between sessions, everything read is thrown away.
 *
 * Why a sync record: a CLI that died, or a session the phone ended, can leave
 * stale bytes in either direction. Each session therefore starts when the
 * computer sends [Sync.MAGIC] and a fresh nonce; the link answers with the
 * same 32 bytes, then the connection protocol begins
 * (docs/src/protocol/sessions.md, "Frames"). The computer discards
 * everything it reads before that answer.
 *
 * Nothing read here is trusted: this class only moves bytes.
 */
class AccessoryLink(
    private val input: InputStream,
    private val output: OutputStream,
    /** Called once, on the reading thread, when the link has ended (cable gone, read error). */
    private val onEnd: () -> Unit = {},
    /**
     * A fault in this link's threads: the thread's name and what it threw.
     * The link or session ends, and the app goes on; this only reports it.
     */
    private val onFault: (String, Throwable) -> Unit = { _, _ -> },
) {
    /** What a session hands the link when it starts listening. */
    interface Listener {
        /** The computer's sync arrived. Return false to ignore it (this link was replaced by a newer one). */
        fun claim(): Boolean

        /** Serve the session on [channel]. Called on a new thread, after the sync has been answered. */
        fun serve(channel: Channel)

        /**
         * [claim] returned true but the session could not start: it closed in
         * between, or the answer could not be written. The claim is given back;
         * listen again to take the computer's next sync.
         */
        fun abandoned() {}
    }

    /** One session's view of the link. */
    inner class Channel internal constructor(answered: ByteArray) {
        internal val queue = ByteQueue(MAX_BUFFERED)

        /**
         * The record this session's sync was answered with. If the computer
         * sent it twice (it resends when an answer is slow), the copy that
         * reaches the session is dropped here rather than ending the session.
         */
        private var duplicate: ByteArray? = answered
        private var matched = 0
        private val answeredRecord = answered

        /** Looks for another computer's sync in what this session receives. */
        private var watch = Sync.Scanner()

        /**
         * Whether [n] bytes of [buffer] hold a sync record other than the one
         * this session was answered with: a new computer took over the cable,
         * so the old one is gone. Its session may be stuck reading the rest of
         * a frame that will never come; ending it lets the next sync through.
         */
        internal fun foreignSync(buffer: ByteArray, n: Int): Boolean {
            val found = watch.feed(buffer, n) ?: return false
            watch = Sync.Scanner()
            return !found.record.contentEquals(answeredRecord)
        }

        /** What of [bytes] belongs to the session, once a leading duplicate sync is dropped. */
        internal fun afterDuplicate(bytes: ByteArray): ByteArray {
            val record = duplicate ?: return bytes
            var i = 0
            while (i < bytes.size && matched < record.size && bytes[i] == record[matched]) {
                i++
                matched++
            }
            if (matched == record.size || i < bytes.size) duplicate = null
            return if (i == 0) bytes else bytes.copyOfRange(i, bytes.size)
        }

        @Volatile
        internal var ended = false

        val input: InputStream = object : InputStream() {
            override fun read(): Int {
                val one = ByteArray(1)
                return if (read(one, 0, 1) < 0) -1 else one[0].toInt() and 0xff
            }

            override fun read(b: ByteArray, off: Int, len: Int): Int = queue.read(b, off, len)
        }

        val output: OutputStream = object : OutputStream() {
            override fun write(b: Int) = write(byteArrayOf(b.toByte()), 0, 1)

            override fun write(b: ByteArray, off: Int, len: Int) = send(this@Channel, b, off, len)
        }

        /** Whether the link itself has ended (the cable went), rather than only this session. */
        val linkEnded: Boolean get() = !isOpen

        /** End this session's use of the link. The link stays open for the next one. */
        fun end() = synchronized(lock) { if (channel === this) endChannelLocked() else markEnded() }

        internal fun markEnded() {
            ended = true
            queue.close()
        }
    }

    private val lock = Any()
    private val writeLock = Any()
    private var listener: Listener? = null
    private var scanner: Sync.Scanner? = null
    private var channel: Channel? = null

    /** Changes with every [listen] and [stopListening], so a sync answered late cannot reach a later session. */
    private var epoch = 0L

    @Volatile
    var isOpen = true
        private set

    /** Start reading. Call once. */
    fun start() {
        Thread(::pump, "quitlock-accessory").apply { isDaemon = true }.start()
    }

    /** A session opened: the next sync from the computer goes to [listener]. */
    fun listen(listener: Listener) = synchronized(lock) {
        endChannelLocked()
        epoch++
        this.listener = listener
        scanner = Sync.Scanner()
    }

    /** Stop listening and end the channel. Bytes are discarded until the next [listen]. Used by tests. */
    fun stopListening() = synchronized(lock) {
        epoch++
        listener = null
        scanner = null
        endChannelLocked()
    }

    private fun endChannelLocked() {
        channel?.markEnded()
        channel = null
    }

    private fun pump() {
        val buffer = ByteArray(READ_SIZE)
        try {
            while (true) {
                // Always the full size: a read shorter than a USB packet loses data.
                val n = input.read(buffer, 0, READ_SIZE)
                if (n < 0) break
                if (n > 0) deliver(buffer, n)
            }
        } catch (e: IOException) {
            // The cable went, or the accessory was closed.
        } catch (t: Throwable) {
            // A fault here must end the link, never the app.
            onFault("quitlock-accessory", t)
        } finally {
            end()
        }
    }

    private class Synced(val listener: Listener, val epoch: Long, val found: Sync.Found)

    private fun deliver(buffer: ByteArray, n: Int) {
        var forSession: ByteQueue? = null
        var bytes = buffer.copyOf(n)
        val synced: Synced? = synchronized(lock) {
            val current = channel
            if (current != null && current.foreignSync(buffer, n)) {
                // Dropped with the session: the computer resends its sync
                // until answered, and the next listen takes it.
                endChannelLocked()
                null
            } else if (current != null) {
                forSession = current.queue
                bytes = current.afterDuplicate(bytes)
                null
            } else {
                val found = scanner?.feed(buffer, n)
                val waiting = listener
                if (found == null || waiting == null) {
                    null
                } else {
                    scanner = null
                    listener = null
                    Synced(waiting, epoch, found)
                }
            }
        }
        // Blocks while the session is not reading: backpressure goes to the computer over USB.
        if (bytes.isNotEmpty()) forSession?.put(bytes)
        if (synced != null) start(synced)
    }

    /**
     * Answer a sync and start its session. [Listener.claim] takes the
     * session's own lock, so it runs outside this link's lock; the epoch
     * check afterwards catches a session that closed in between.
     */
    private fun start(synced: Synced) {
        // Not claimed: this link was replaced. No answer, so the computer gives up on it.
        if (!synced.listener.claim()) return
        val fresh = synchronized(lock) {
            if (epoch != synced.epoch || channel != null) null else Channel(synced.found.record).also { channel = it }
        }
        if (fresh == null) {
            synced.listener.abandoned()
            return
        }
        try {
            sendRaw(synced.found.record)
        } catch (e: IOException) {
            fresh.end()
            synced.listener.abandoned()
            return
        }
        val rest = synchronized(lock) { fresh.afterDuplicate(synced.found.rest) }
        if (rest.isNotEmpty()) fresh.queue.put(rest)
        Thread({
            try {
                synced.listener.serve(fresh)
            } catch (t: Throwable) {
                // The session ends; the link stays for the computer's next sync.
                onFault("quitlock-session-usb", t)
                fresh.end()
            }
        }, "quitlock-session-usb").start()
    }

    private fun send(from: Channel, b: ByteArray, off: Int, len: Int) {
        synchronized(writeLock) {
            if (from.ended || !isOpen) throw IOException("session over")
            writeSplit(b, off, len)
        }
    }

    private fun sendRaw(bytes: ByteArray) = synchronized(writeLock) { writeSplit(bytes, 0, bytes.size) }

    /**
     * A write whose length is a multiple of the USB packet size ends without
     * a short packet, and some kernels add no zero-length packet after it; the
     * computer's read would then wait for more. Sending the last byte
     * separately always ends each write with a short packet. 64 divides every
     * bulk packet size (64, 512, 1024).
     */
    private fun writeSplit(b: ByteArray, off: Int, len: Int) {
        if (len == 0) return
        if (len % 64 == 0) {
            output.write(b, off, len - 1)
            output.flush()
            output.write(b, off + len - 1, 1)
        } else {
            output.write(b, off, len)
        }
        output.flush()
    }

    private fun end() {
        isOpen = false
        synchronized(lock) {
            epoch++
            listener = null
            scanner = null
            endChannelLocked()
        }
        try {
            input.close()
        } catch (e: IOException) {
            // Already gone.
        }
        try {
            output.close()
        } catch (e: IOException) {
            // Already gone.
        }
        onEnd()
    }

    /** The sync record (docs/src/protocol/sessions.md, "Transport"). */
    object Sync {
        /** 16 bytes. Starts with 0x00, which is no frame type. */
        val MAGIC: ByteArray = byteArrayOf(0) + "QuitLock-sync".toByteArray(Charsets.US_ASCII) + byteArrayOf(0, 1)
        const val NONCE_SIZE = 16
        const val RECORD_SIZE = 32

        class Found(val record: ByteArray, val rest: ByteArray)

        /** Finds the first sync record in a stream fed in pieces; everything before it is discarded. */
        class Scanner {
            private var carry = ByteArray(0)

            fun feed(bytes: ByteArray, n: Int): Found? {
                val data = carry + bytes.copyOf(n)
                var i = 0
                while (i + RECORD_SIZE <= data.size) {
                    if (matchesMagic(data, i)) {
                        return Found(data.copyOfRange(i, i + RECORD_SIZE), data.copyOfRange(i + RECORD_SIZE, data.size))
                    }
                    i++
                }
                // Keep what could still be the start of a record.
                carry = data.copyOfRange(maxOf(0, data.size - (RECORD_SIZE - 1)), data.size)
                return null
            }

            private fun matchesMagic(data: ByteArray, at: Int): Boolean {
                for (k in MAGIC.indices) if (data[at + k] != MAGIC[k]) return false
                return true
            }
        }
    }

    companion object {
        /** Reads are this size: the accessory driver's own buffer, a multiple of every USB packet size. */
        const val READ_SIZE = 16384

        /** How much the link holds for a session that is not reading yet. */
        const val MAX_BUFFERED = 1 shl 20
    }
}

/** A bounded byte queue between the link's reading thread and one session. */
internal class ByteQueue(private val capacity: Int) {
    private val chunks = ArrayDeque<ByteArray>()
    private var head = 0
    private var size = 0
    private var closed = false
    private val lock = ReentrantLock()
    private val changed = lock.newCondition()

    /** Add [bytes], waiting while full. False if the queue was closed. */
    fun put(bytes: ByteArray): Boolean = lock.withLock {
        while (!closed && size > 0 && size + bytes.size > capacity) await()
        if (closed) return false
        chunks.addLast(bytes)
        size += bytes.size
        changed.signalAll()
        true
    }

    /** Read up to [len] bytes, waiting for some. -1 once closed. */
    fun read(b: ByteArray, off: Int, len: Int): Int = lock.withLock {
        if (len == 0) return 0
        while (!closed && size == 0) await()
        if (closed) return -1
        var copied = 0
        while (copied < len && chunks.isNotEmpty()) {
            val first = chunks.first()
            val take = minOf(len - copied, first.size - head)
            System.arraycopy(first, head, b, off + copied, take)
            copied += take
            head += take
            if (head == first.size) {
                chunks.removeFirst()
                head = 0
            }
        }
        size -= copied
        changed.signalAll()
        copied
    }

    fun isEmpty(): Boolean = lock.withLock { size == 0 }

    /** Discard what is held and wake both sides. */
    fun close() = lock.withLock {
        closed = true
        chunks.clear()
        head = 0
        size = 0
        changed.signalAll()
    }

    private fun await() {
        try {
            changed.await()
        } catch (e: InterruptedException) {
            Thread.currentThread().interrupt()
            throw InterruptedIOException()
        }
    }
}
