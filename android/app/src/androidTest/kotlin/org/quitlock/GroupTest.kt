package org.quitlock

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.circle.protocol.Accepted
import org.quitlock.circle.protocol.Ask
import org.quitlock.circle.protocol.Item
import org.quitlock.circle.protocol.LinkState
import org.quitlock.circle.protocol.ServerReply
import org.quitlock.core.BundleProcessor.Proof
import org.quitlock.core.Bytes
import org.quitlock.core.CanonicalJson
import org.quitlock.core.Config
import org.quitlock.core.Enrolment
import org.quitlock.core.Json
import org.quitlock.core.SecretHasher
import org.quitlock.core.SecretKind
import java.io.IOException
import kotlin.concurrent.thread

/**
 * A group's own server (docs/src/protocol/group-server.md), with one on the
 * device that behaves as each test needs: nothing is sent in no group, a bad
 * server cannot hold the phone up, and nothing it sends changes anything
 * before the owner's PIN. What the phone's side does with each answer is
 * tested in `android/circle`.
 */
@RunWith(AndroidJUnit4::class)
class GroupTest {
    private val deviceId = Bytes(ByteArray(16) { 5 })
    private val owner = TestSigner("group test owner")
    private val server = GroupServer()
    private val circle = Circle(Device.context, CircleTransport(limitMs = 3_000))
    private val store = StateStore(Device.context)

    @Before
    fun setUp() {
        Device.resetToUnarmed()
        CircleStore(Device.context) {}.save(null)
        store.save(
            Enrolment(
                deviceId = deviceId, ownerKeys = listOf(owner.publicKey), config = config(safeSearch = false),
                ownerSecret = SecretHasher().create(SecretKind.PIN, PIN),
            )
        )
    }

    @After
    fun tearDown() {
        CircleStore(Device.context) {}.save(null)
        server.close()
        if (Device.isOwner) Device.resetToUnarmed()
    }

    private fun config(safeSearch: Boolean): Json.Obj {
        val text = """{"apps":{"allowlist":[],"blocklist":[],"browser_allowlist":[],"install_policy":"trusted_installers",""" +
            """"trusted_installers":[]},"chrome":{"disable_incognito":true,"force_safesearch":$safeSearch,""" +
            """"url_allowlist":[],"url_blocklist":[]},"delay":{"tier":"short"},""" +
            """"dns":{"provider_host":"family.cloudflare-dns.com"},"schema":1}"""
        return CanonicalJson.parse(text.toByteArray()) as Json.Obj
    }

    private val safeSearch get() = Config.parse(store.load().config!!)!!.forceSafeSearch

    private fun join() {
        assertTrue(circle.join(server.address, "Sam") is ServerReply.Asked)
        assertTrue(circle.sync("test") is ServerReply.Synced)
        assertTrue(circle.state!!.joined)
        server.asks.clear()
    }

    private fun <T> within(ms: Long, what: String, action: () -> T): T {
        val start = System.nanoTime()
        val result = action()
        val took = (System.nanoTime() - start) / 1_000_000
        assertTrue("$what took $took ms", took < ms)
        return result
    }

    @Test
    fun nothingIsSentUntilThePhoneIsInAGroup() {
        assertNull(circle.sync("test"))
        circle.syncSoon("test")
        Core.get(Device.context).upkeep("group test")
        Thread.sleep(3_000)
        assertEquals(emptyList<String>(), server.lines.toList())

        // Joining says what kind of phone it is, and waiting for a leader says nothing more.
        assertTrue(circle.join(server.address, "Sam") is ServerReply.Asked)
        server.reply = { ServerReply.Asked("Tuesday group") }
        circle.sync("test")
        val asking = server.asks.last() as Ask.Sync
        assertNull(asking.overview.config)
        assertTrue(asking.history.isEmpty())

        // Accepted: the status, the config and the history, and the phone's details but no more of them.
        server.reply = { server.synced(it) }
        circle.sync("test")
        val told = server.asks.last() as Ask.Sync
        assertEquals("unarmed", (told.overview.status["state"] as Json.Str).value)
        assertEquals(store.load().config, told.overview.config)
        assertEquals(Events.lines(Device.context).take(told.history.size), told.history)
        val known = setOf("security patch", "build", "free storage", "free memory", "battery", "power saver")
        assertTrue(told.overview.device.details.toString(), known.containsAll(told.overview.device.details.map { it.first }))
        assertTrue(told.overview.device.system.startsWith("Android "))
    }

    @Test
    fun leavingWorksAtOnceWhileTheServerHangs() {
        join()
        server.raw = { Thread.sleep(60_000) }
        val sync = thread { circle.sync("test") }
        while (server.asks.isEmpty()) Thread.sleep(20)
        val goodbye = within(1_000, "leaving") { circle.startLeaving() }
        assertNull(circle.state)
        assertNotNull(goodbye)
        // The server never confirms, and that is said rather than waited for.
        assertFalse(within(6_000, "saying goodbye") { goodbye!!.send() })
        sync.join(10_000)
        assertNull("the late answer brought the group back", circle.state)
        // The history says that it happened, and never which group it was.
        val lines = Events.lines(Device.context).filter { "\"kind\":\"group\"" in it }
        assertTrue(lines.last(), "\"left\"" in lines.last())
        assertTrue(lines.none { "Tuesday" in it || "Sam" in it || "127.0.0.1" in it })
    }

    @Test
    fun aBadServerCannotHoldThePhoneUp() {
        join()
        fun fails(what: String, answer: (java.net.Socket) -> Unit) {
            server.raw = answer
            assertNull(what, within(8_000, what) { circle.sync("test") })
            assertEquals(what, LinkState.NOT_REACHED, circle.state!!.lastError)
        }
        fails("an error page") { GroupServer.send(it, "500 Internal Server Error", ByteArray(0)) }
        fails("an answer that is too long") { GroupServer.send(it, "200 OK", ByteArray(3 * 1024 * 1024)) }
        fails("an answer that never ends") { socket ->
            val out = socket.getOutputStream()
            out.write("HTTP/1.1 200 OK\r\n\r\n".toByteArray())
            while (true) {
                out.write('x'.code)
                out.flush()
                Thread.sleep(200)
            }
        }
        fails("headers that never end") { socket ->
            val out = socket.getOutputStream()
            out.write("HTTP/1.1 200 OK\r\n".toByteArray())
            while (true) {
                out.write("X-Slow: 1\r\n".toByteArray())
                out.flush()
                Thread.sleep(200)
            }
        }
        // A redirect is not followed: the message is for the server the holder typed.
        server.lines.clear()
        fails("a redirect") { GroupServer.send(it, "307 Temporary Redirect", ByteArray(0), "Location: ${server.address.url}/elsewhere") }
        assertEquals(listOf("POST /phone HTTP/1.1"), server.lines.toList())

        // None of that ended anything: the next good answer is taken.
        server.raw = null
        assertTrue(circle.sync("test") is ServerReply.Synced)
        assertNull(circle.state!!.lastError)
    }

    @Test
    fun theTransportSaysWhyOnlyAsAnIoException() {
        server.close()
        try {
            CircleTransport().send(server.address, ByteArray(1))
            fail("a server that is gone answered")
        } catch (_: IOException) {
        }
    }

    @Test
    fun aSuggestionChangesNothingBeforeTheOwnersPin() {
        join()
        val seq = System.currentTimeMillis()
        val body = Json.Obj(mapOf("config" to config(safeSearch = true), "replaces" to config(safeSearch = false)))
        val item = Item("s1", Item.Kind.SUGGESTION, from = null, bundle = Bytes(unsigned(owner.bundle("config", deviceId, seq, body))))
        server.reply = { server.synced(it).copy(items = listOf(item)) }
        circle.sync("test")
        assertEquals(listOf(item), circle.state!!.inbox)
        assertNull("it must not wait for approval yet", store.load().waiting)
        assertFalse(safeSearch)

        assertTrue(circle.accept(item, Proof.Secret("000000")) is Accepted.NotApproved)
        assertNull(store.load().waiting)
        assertFalse(safeSearch)

        val done = circle.accept(item, Proof.Secret(PIN))
        assertEquals("immediate", (done as Accepted.Done).result.effect)
        assertTrue(safeSearch)
        assertTrue(circle.state!!.inbox.isEmpty())
        val lines = Events.lines(Device.context).takeLast(8)
        assertTrue(lines.toString(), lines.any { "\"via\":\"group\"" in it })
        assertTrue(lines.toString(), lines.any { "\"accepted\"" in it && "\"suggestion\"" in it })
    }

    /** The same change with no signature on it, as the holder's own suggestion from the website comes. */
    private fun unsigned(bundle: ByteArray): ByteArray {
        val payload = org.quitlock.core.Envelope.decode(bundle)!!.payload
        return org.quitlock.core.Envelope.encode(payload, emptyList())
    }

    @Test
    fun damagedStorageLeavesTheGroupAndNothingElse() {
        join()
        Device.context.createDeviceProtectedStorageContext()
            .getSharedPreferences(CircleStore.FILE, android.content.Context.MODE_PRIVATE)
            .edit().putString(CircleStore.KEY, "{").commit()
        assertNull(circle.state)
        assertTrue("\"lost\"" in Events.lines(Device.context).last())
        assertEquals(deviceId, store.load().deviceId)
        assertNull(circle.sync("test"))
    }

    private companion object {
        const val PIN = "123456"
    }
}
