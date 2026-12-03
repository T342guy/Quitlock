package org.quitlock.core

import java.io.DataInputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.util.Collections
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class AccessoryLinkTest {
    private val sync = AccessoryLink.Sync

    /** A one-way pipe made of the same queue the link uses, so it blocks like a cable. */
    private class Wire {
        val queue = ByteQueue(1 shl 24)
        val writes: MutableList<Int> = Collections.synchronizedList(mutableListOf())

        val input = object : InputStream() {
            override fun read(): Int {
                val one = ByteArray(1)
                return if (queue.read(one, 0, 1) < 0) -1 else one[0].toInt() and 0xff
            }

            override fun read(b: ByteArray, off: Int, len: Int) = queue.read(b, off, len)
        }

        val output = object : OutputStream() {
            override fun write(b: Int) = write(byteArrayOf(b.toByte()), 0, 1)

            override fun write(b: ByteArray, off: Int, len: Int) {
                writes += len
                queue.put(b.copyOfRange(off, off + len))
            }
        }

        fun readExactly(n: Int): ByteArray = ByteArray(n).also { DataInputStream(input).readFully(it) }
    }

    private class Rig {
        val toPhone = Wire()
        val toComputer = Wire()
        val ended = CountDownLatch(1)
        val link = AccessoryLink(toPhone.input, toComputer.output, onEnd = { ended.countDown() }).also { it.start() }

        fun send(bytes: ByteArray) = toPhone.output.write(bytes)
    }

    private fun record(nonce: Int): ByteArray = sync.MAGIC + ByteArray(sync.NONCE_SIZE) { (nonce + it).toByte() }

    /** A listener that records what happened and serves with [body]. */
    private class Session(
        val allow: Boolean = true,
        val beforeClaim: () -> Unit = {},
        val body: (AccessoryLink.Channel) -> Unit = {},
    ) : AccessoryLink.Listener {
        val served = CountDownLatch(1)
        val abandoned = CountDownLatch(1)
        @Volatile
        var claims = 0

        @Volatile
        var channel: AccessoryLink.Channel? = null

        override fun claim(): Boolean {
            claims++
            beforeClaim()
            return allow
        }

        override fun abandoned() = abandoned.countDown()

        override fun serve(channel: AccessoryLink.Channel) {
            this.channel = channel
            served.countDown()
            body(channel)
        }
    }

    @Test
    fun theScannerFindsARecordSplitAcrossReadsAndKeepsWhatFollows() {
        val stream = "stale bytes".toByteArray() + record(1) + byteArrayOf(9, 8, 7)
        for (cut in 1 until stream.size) {
            val scanner = AccessoryLink.Sync.Scanner()
            val first = scanner.feed(stream, cut)
            val found = first ?: scanner.feed(stream.copyOfRange(cut, stream.size), stream.size - cut)
            assertNotNull(found, "cut at $cut")
            assertContentEquals(record(1), found.record)
            val rest = if (first != null) found.rest + stream.copyOfRange(cut, stream.size) else found.rest
            assertContentEquals(byteArrayOf(9, 8, 7), rest, "cut at $cut")
        }
        assertNull(AccessoryLink.Sync.Scanner().feed(sync.MAGIC, sync.MAGIC.size), "magic without a nonce is not a record")
    }

    @Test
    fun aSessionStartsOnlyAfterTheSyncIsAnsweredAndRunsTheSessionProtocol() {
        val rig = Rig()
        val backend = object : SessionBackend {
            override fun hello() = Json.Obj(mapOf("protocol" to Json.Num(1)))
            override fun request(op: String, request: Json.Obj) = Json.Obj(mapOf("op" to Json.Str(op)))
            override fun bundle(bytes: ByteArray, apk: ByteArray?) = BundleResult(ResultCode.OK)
        }
        val session = Session(body = { SessionServer(backend).serve(it.input, it.output) })
        rig.link.listen(session)

        // Stale bytes from an earlier computer, then the sync and a request right behind it.
        val request = frame(FrameType.REQUEST, """{"op":"status"}""")
        rig.send(byteArrayOf(4, 0, 0, 0, 9, 1, 2) + record(7) + request)

        assertContentEquals(record(7), rig.toComputer.readExactly(sync.RECORD_SIZE), "the answer comes first")
        assertEquals(FrameType.HELLO, Frame.read(rig.toComputer.input)?.type)
        val response = Frame.read(rig.toComputer.input)
        assertEquals(FrameType.RESPONSE, response?.type)
        assertEquals("""{"op":"status"}""", String(response!!.body))
        assertEquals(1, session.claims)
    }

    @Test
    fun bytesBeforeASessionListensAreDiscarded() {
        val rig = Rig()
        rig.send(record(1))
        // Let the link read and drop it.
        waitUntil { rig.toPhone.queue.isEmpty() }
        Thread.sleep(100)
        val session = Session()
        rig.link.listen(session)
        assertFalse(session.served.await(200, TimeUnit.MILLISECONDS), "an old sync must not start a session")

        rig.send(record(2))
        assertTrue(session.served.await(5, TimeUnit.SECONDS))
        assertContentEquals(record(2), rig.toComputer.readExactly(sync.RECORD_SIZE))
    }

    @Test
    fun aSessionServedOverAdbGetsNoAnswerOverUsb() {
        val rig = Rig()
        val session = Session(allow = false)
        rig.link.listen(session)
        rig.send(record(3))
        waitUntil { session.claims == 1 }
        assertFalse(session.served.await(200, TimeUnit.MILLISECONDS))
        assertTrue(rig.toComputer.queue.isEmpty(), "nothing was sent back")
    }

    @Test
    fun endingASessionEndsItsChannelButNotTheLink() {
        val rig = Rig()
        val first = Session()
        rig.link.listen(first)
        rig.send(record(4))
        assertTrue(first.served.await(5, TimeUnit.SECONDS))
        rig.toComputer.readExactly(sync.RECORD_SIZE)
        val old = first.channel!!

        rig.link.stopListening()
        assertEquals(-1, old.input.read(), "the session's input ends")
        assertFailsWith<IOException> { old.output.write(byteArrayOf(1, 2, 3)) }
        assertFalse(old.linkEnded)

        // A later session works, and the old channel still cannot write into it.
        val second = Session()
        rig.link.listen(second)
        rig.send(record(5))
        assertTrue(second.served.await(5, TimeUnit.SECONDS))
        assertContentEquals(record(5), rig.toComputer.readExactly(sync.RECORD_SIZE))
        assertFailsWith<IOException> { old.output.write(byteArrayOf(1)) }
        second.channel!!.output.write(byteArrayOf(6))
        assertContentEquals(byteArrayOf(6), rig.toComputer.readExactly(1))
    }

    @Test
    fun writesThatFillWholePacketsEndWithAShortOne() {
        val rig = Rig()
        val session = Session()
        rig.link.listen(session)
        rig.send(record(6))
        assertTrue(session.served.await(5, TimeUnit.SECONDS))
        rig.toComputer.readExactly(sync.RECORD_SIZE)
        rig.toComputer.writes.clear()

        session.channel!!.output.write(ByteArray(512) { it.toByte() })
        session.channel!!.output.write(ByteArray(100))
        assertEquals(listOf(511, 1, 100), rig.toComputer.writes.toList())
        assertContentEquals(ByteArray(512) { it.toByte() }, rig.toComputer.readExactly(512))
    }

    @Test
    fun theCableGoingEndsTheLinkAndItsSession() {
        val rig = Rig()
        val session = Session()
        rig.link.listen(session)
        rig.send(record(8))
        assertTrue(session.served.await(5, TimeUnit.SECONDS))

        rig.toPhone.queue.close()
        assertTrue(rig.ended.await(5, TimeUnit.SECONDS))
        assertFalse(rig.link.isOpen)
        assertTrue(session.channel!!.linkEnded)
        assertEquals(-1, session.channel!!.input.read())
    }

    @Test
    fun aSyncSentTwiceStartsOneSessionAndTheCopyIsDropped() {
        val rig = Rig()
        val ends = Collections.synchronizedList(mutableListOf<SessionEnd>())
        val session = Session(body = { ends += SessionServer(echo).serve(it.input, it.output) })
        rig.link.listen(session)

        // The computer resent its sync before reading the answer: the copy must not reach the session.
        rig.send(record(9) + record(9) + frame(FrameType.REQUEST, """{"op":"status"}"""))
        assertContentEquals(record(9), rig.toComputer.readExactly(sync.RECORD_SIZE))
        assertEquals(FrameType.HELLO, Frame.read(rig.toComputer.input)?.type)
        assertEquals(FrameType.RESPONSE, Frame.read(rig.toComputer.input)?.type)
        assertTrue(ends.isEmpty(), "the session is still running")
    }

    @Test
    fun aNewComputersSyncInsideASessionEndsItAsAProtocolError() {
        val rig = Rig()
        val ended = CountDownLatch(1)
        var end: SessionEnd? = null
        val session = Session(body = {
            end = SessionServer(echo).serve(it.input, it.output)
            ended.countDown()
        })
        rig.link.listen(session)
        rig.send(record(10))
        rig.toComputer.readExactly(sync.RECORD_SIZE)
        assertEquals(FrameType.HELLO, Frame.read(rig.toComputer.input)?.type)

        // The first computer died without BYE; a second one syncs.
        rig.send(frame(FrameType.REQUEST, """{"op":"status"}"""))
        assertEquals(FrameType.RESPONSE, Frame.read(rig.toComputer.input)?.type)
        rig.send(record(11))
        assertTrue(ended.await(5, TimeUnit.SECONDS))
        assertTrue(end != SessionEnd.BYE, "not BYE, so the phone listens again")
        session.channel!!.end()
        assertFalse(session.channel!!.linkEnded)

        // Listening again, the second computer's resent sync is answered.
        val next = Session()
        rig.link.listen(next)
        rig.send(record(11))
        assertTrue(next.served.await(5, TimeUnit.SECONDS))
        assertContentEquals(record(11), rig.toComputer.readExactly(sync.RECORD_SIZE))
    }

    @Test
    fun aNewComputersSyncFreesASessionStuckInsideAFrame() {
        val rig = Rig()
        val ended = CountDownLatch(1)
        var end: SessionEnd? = null
        val session = Session(body = {
            end = SessionServer(echo).serve(it.input, it.output)
            ended.countDown()
        })
        rig.link.listen(session)
        rig.send(record(20))
        rig.toComputer.readExactly(sync.RECORD_SIZE)
        assertEquals(FrameType.HELLO, Frame.read(rig.toComputer.input)?.type)

        // The first computer was killed after announcing a 1000-byte frame.
        rig.send(byteArrayOf(FrameType.REQUEST.code.toByte(), 0, 0, 0x03, 0xe8.toByte()) + ByteArray(10))
        Thread.sleep(100)
        // A second one syncs; without the check this would be read as frame body.
        rig.send(record(21))
        assertTrue(ended.await(5, TimeUnit.SECONDS), "the stuck session ends")
        assertTrue(end != SessionEnd.BYE)
        assertFalse(session.channel!!.linkEnded)

        val next = Session()
        rig.link.listen(next)
        rig.send(record(21))
        assertTrue(next.served.await(5, TimeUnit.SECONDS))
        assertContentEquals(record(21), rig.toComputer.readExactly(sync.RECORD_SIZE))
    }

    @Test
    fun aClaimForASessionThatClosedMeanwhileIsGivenBack() {
        val rig = Rig()
        lateinit var session: Session
        session = Session(beforeClaim = { rig.link.stopListening() })
        rig.link.listen(session)
        rig.send(record(12))
        assertTrue(session.abandoned.await(5, TimeUnit.SECONDS), "the listener hears that its claim came to nothing")
        assertFalse(session.served.await(200, TimeUnit.MILLISECONDS))
        assertTrue(rig.toComputer.queue.isEmpty(), "no answer was sent")
    }

    private val echo = object : SessionBackend {
        override fun hello() = Json.Obj(mapOf("protocol" to Json.Num(1)))
        override fun request(op: String, request: Json.Obj) = Json.Obj(mapOf("op" to Json.Str(op)))
        override fun bundle(bytes: ByteArray, apk: ByteArray?) = BundleResult(ResultCode.OK)
    }

    private fun frame(type: FrameType, body: String): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        Frame.write(out, type, body.toByteArray())
        return out.toByteArray()
    }

    private fun waitUntil(condition: () -> Boolean) {
        val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5)
        while (!condition()) {
            check(System.nanoTime() < deadline) { "timed out" }
            Thread.sleep(10)
        }
    }
}
