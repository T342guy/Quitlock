package org.quitlock.circle.simphone

import org.quitlock.circle.protocol.Accepted
import org.quitlock.circle.protocol.Answer
import org.quitlock.circle.protocol.Ask
import org.quitlock.circle.protocol.GroupRole
import org.quitlock.circle.protocol.Item
import org.quitlock.circle.protocol.Leader
import org.quitlock.circle.protocol.Payloads
import org.quitlock.circle.protocol.PhoneRequest
import org.quitlock.circle.protocol.Refusal
import org.quitlock.circle.protocol.ServerAddress
import org.quitlock.circle.protocol.ServerReply
import org.quitlock.circle.protocol.SignedMessage
import org.quitlock.circle.protocol.Transport
import org.quitlock.circle.protocol.jsonOf
import org.quitlock.core.Bytes
import org.quitlock.core.Config
import org.quitlock.core.DelayTier
import org.quitlock.core.Envelope
import org.quitlock.core.PendingKind
import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The phone's side against a server that sends whatever a test tells it to, honest or not. */
class PhoneLinkTest {
    private val address = checkNotNull(ServerAddress.parse("quitting.group.com"))
    private val danaKey = SimKey("Dana")
    private val dana = Leader("p1", "Dana", "Youth pastor", GroupRole.LEADER, danaKey.publicKey)

    private inner class FakeServer : Transport {
        val asks = mutableListOf<Ask>()
        val seqs = mutableListOf<Long>()
        var leaders = listOf(dana)
        var items = listOf<Item>()
        var signatures: Bytes? = null
        var refuse: Refusal? = null
        var down = false
        private var history = 0L

        override fun send(address: ServerAddress, message: ByteArray): ByteArray {
            if (down) throw IOException("down")
            val signed = checkNotNull(SignedMessage.decode(message))
            assertTrue(signed.verifies())
            val request = checkNotNull(PhoneRequest.parse(signed.payload))
            assertEquals("quitting.group.com", request.server)
            asks += request.ask
            seqs += request.seq
            refuse?.let { return ServerReply.Refused(it).encode() }
            return when (val ask = request.ask) {
                is Ask.Join -> ServerReply.Asked("Tuesday group")
                is Ask.Sync -> {
                    history += ask.history.size
                    val answered = ask.answers.map { it.item }
                    items = items.filter { it.id !in answered }
                    ServerReply.Synced("Tuesday group", "Sam", leaders, items, signatures, history)
                }
                else -> ServerReply.Done
            }.encode()
        }

        val lastSync get() = asks.filterIsInstance<Ask.Sync>().last()
    }

    private val server = FakeServer()
    private val phone = SimPhone("Sam", server).apply { setUp() }
    private val deviceId = checkNotNull(Bytes(org.quitlock.core.sha256("simulated phone Sam".toByteArray()).toByteArray().copyOf(16)))

    private fun joined() {
        assertIs<ServerReply.Asked>(phone.link.join(address, "Sam"))
        assertIs<ServerReply.Synced>(phone.link.sync())
    }

    /** Accept what the inbox shows as [id]. */
    private fun accept(id: String, pin: String): Accepted =
        phone.link.accept(assertNotNull(phone.link.state).inbox.first { it.id == id }, pin)

    private fun addDana(id: String = "a1", key: SimKey = danaKey) =
        Item(id, Item.Kind.ADD_LEADER, dana.id, Bytes(key.bundle(Payloads.addPartner(deviceId, key.publicKey, phone.clock.wallMs()))))

    private fun suggest(id: String, change: Config, signed: Boolean = true): Item {
        val payload = Payloads.config(deviceId, phone.config.toJson(), change.toJson(), phone.clock.wallMs())
        return Item(id, Item.Kind.SUGGESTION, dana.id, Bytes(if (signed) danaKey.bundle(payload) else Envelope.encode(payload, emptyList())))
    }

    private fun withDanaAsPartner() {
        joined()
        server.items = listOf(addDana())
        phone.link.sync()
        assertIs<Accepted.Done>(accept("a1", "123456"))
        phone.link.sync()
        phone.clock.skip(1000)
    }

    @Test
    fun acceptingALeaderMakesThemAPartner() {
        withDanaAsPartner()
        assertEquals(listOf(danaKey.publicKey), phone.partnerKeys)
        assertEquals(listOf(Answer("a1", Answer.Step.ACCEPTED, "immediate")), server.lastSync.answers)
        assertTrue(assertNotNull(phone.link.state).inbox.isEmpty())
    }

    @Test
    fun nothingHappensUntilTheMemberAccepts() {
        joined()
        server.items = listOf(addDana(), suggest("s1", phone.config.copy(delayTier = DelayTier.VERY_LONG)))
        phone.link.sync()
        assertEquals(2, phone.link.state?.inbox?.size)
        assertTrue(phone.partnerKeys.isEmpty())
        assertNull(phone.waitingType)
        assertEquals(DelayTier.LONG, phone.config.delayTier)
    }

    @Test
    fun aWrongPinChangesNothing() {
        joined()
        server.items = listOf(addDana())
        phone.link.sync()
        assertIs<Accepted.NotApproved>(accept("a1", "000000"))
        assertNull(phone.waitingType)
        assertEquals(1, phone.link.state?.inbox?.size)
    }

    @Test
    fun aKeyThatIsNotTheLeadersIsNeverShown() {
        joined()
        // Another key, sent in Dana's name.
        server.items = listOf(addDana(key = SimKey("someone else")))
        phone.link.sync()
        assertTrue(assertNotNull(phone.link.state).inbox.isEmpty())
        assertEquals(Answer.Step.FAILED, phone.link.state?.answers?.single()?.step)
    }

    @Test
    fun bundlesThatAreNotSuggestionsAreNeverShown() {
        withDanaAsPartner()
        val exit = danaKey.bundle(Payloads.payload("exit", deviceId, phone.clock.wallMs(), jsonOf()))
        val otherPhone = danaKey.bundle(Payloads.addPartner(Bytes(ByteArray(16)), danaKey.publicKey, phone.clock.wallMs()))
        server.items = listOf(
            Item("x1", Item.Kind.SUGGESTION, dana.id, Bytes(exit)),
            Item("x2", Item.Kind.ADD_LEADER, dana.id, Bytes(otherPhone)),
            Item("x3", Item.Kind.SUGGESTION, dana.id, Bytes(byteArrayOf(1, 2, 3))),
        )
        phone.link.sync()
        assertTrue(assertNotNull(phone.link.state).inbox.isEmpty())
        assertEquals(setOf("not_permitted", "wrong_device", "malformed"), phone.link.state?.answers?.map { it.code }?.toSet())
    }

    @Test
    fun aTighteningSuggestionAppliesAtOnceAndALooseningOneWaits() {
        withDanaAsPartner()
        phone.arm()
        server.items = listOf(suggest("s1", phone.config.copy(delayTier = DelayTier.VERY_LONG)))
        phone.link.sync()
        accept("s1", "123456")
        assertEquals(DelayTier.VERY_LONG, phone.config.delayTier)

        phone.clock.skip(1000)
        server.items = listOf(suggest("s2", phone.config.copy(delayTier = DelayTier.SHORT)))
        phone.link.sync()
        val done = assertIs<Accepted.Done>(accept("s2", "123456"))
        assertEquals("delayed", done.result.effect)
        phone.skip(DelayTier.VERY_LONG.millis - 1)
        assertEquals(DelayTier.VERY_LONG, phone.config.delayTier)
        phone.skip(1)
        assertEquals(DelayTier.SHORT, phone.config.delayTier)
    }

    @Test
    fun leadersSignaturesCompleteOnlyTheChangeThatIsWaiting() {
        withDanaAsPartner()
        phone.arm()
        phone.clock.skip(1000)
        // A server cannot slip in a change of its own this way.
        val own = Payloads.config(deviceId, phone.config.toJson(), phone.config.copy(delayTier = DelayTier.VERY_LONG).toJson(), phone.clock.wallMs())
        server.signatures = Bytes(danaKey.bundle(own))
        phone.link.sync()
        assertNull(phone.waitingType)
        assertEquals(DelayTier.LONG, phone.config.delayTier)

        assertTrue(phone.propose(phone.config.copy(delayTier = DelayTier.SHORT)).waiting)
        phone.link.sync()
        assertEquals("config", phone.waitingType)
        assertNull(phone.countdown)

        val waiting = assertNotNull(Envelope.decode(assertNotNull(server.lastSync.waiting).toByteArray()))
        server.signatures = Bytes(danaKey.bundle(waiting.payload))
        phone.link.sync()
        assertEquals(PendingKind.CONFIG, phone.countdown?.kind)
        assertNull(phone.waitingType)
    }

    @Test
    fun aRenameIsShownAsOne() {
        joined()
        server.leaders = listOf(dana.copy(nickname = "Danielle"))
        phone.link.sync()
        val known = assertNotNull(phone.link.state?.leader("p1"))
        assertEquals("Danielle", known.leader.nickname)
        assertEquals("Dana", known.formerly)
        phone.link.sync()
        assertEquals("Dana", phone.link.state?.leader("p1")?.formerly, "it stays until the next rename")
    }

    @Test
    fun leavingWorksWithNoServerAndKeepsProtection() {
        withDanaAsPartner()
        phone.arm()
        server.down = true
        assertFalse(phone.link.leave())
        assertNull(phone.link.state)
        assertEquals(1, phone.partnerKeys.size)
        assertEquals(org.quitlock.core.Lifecycle.ARMED, phone.lifecycle)
    }

    @Test
    fun aFailedSyncKeepsEverythingAndSaysWhy() {
        joined()
        server.items = listOf(addDana())
        phone.link.sync()
        phone.link.decline("a1")
        server.down = true
        assertNull(phone.link.sync())
        assertEquals("the server could not be reached", phone.link.state?.lastError)
        server.down = false
        phone.link.sync()
        assertEquals(Answer.Step.DECLINED, server.lastSync.answers.single().step)
        assertNull(phone.link.state?.lastError)
    }

    @Test
    fun beingRemovedEndsTheLink() {
        joined()
        server.refuse = Refusal.UNKNOWN_PHONE
        phone.link.sync()
        assertNull(phone.link.state)
    }

    @Test
    fun aJoinThatFailsLeavesNothingBehind() {
        server.refuse = Refusal.ALIAS_TAKEN
        assertEquals(ServerReply.Refused(Refusal.ALIAS_TAKEN), phone.link.join(address, "Sam"))
        assertNull(phone.link.state)
    }

    @Test
    fun sequenceNumbersOnlyRise() {
        joined()
        repeat(5) { phone.link.sync() } // The clock stands still.
        assertEquals(server.seqs.sorted().distinct(), server.seqs)
    }

    @Test
    fun theWholeHistoryIsSentAndItsChainHolds() {
        joined()
        phone.arm()
        phone.link.sync()
        val sent = server.asks.filterIsInstance<Ask.Sync>().flatMap { it.history }
        assertEquals(phone.history, sent)
        assertNull(org.quitlock.core.EventLog.verify(sent))
    }
}
