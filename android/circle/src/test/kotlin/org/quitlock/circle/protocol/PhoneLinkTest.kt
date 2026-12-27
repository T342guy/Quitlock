package org.quitlock.circle.protocol

import org.quitlock.core.BundleProcessor.Proof
import org.quitlock.core.Bytes
import org.quitlock.core.Envelope
import org.quitlock.core.SecretCheck
import java.io.IOException
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The link's own rules, against a server that answers as each test needs, honest or not. */
class PhoneLinkTest {
    private val address = checkNotNull(ServerAddress.parse("quitting.group.com"))
    private val danaKey = TestKey("Dana")
    private val dana = Leader("p1", "Dana", "Youth pastor", GroupRole.LEADER, danaKey.publicKey)
    private val phone = FakePhone()
    private val store = MemoryStore()
    private var now = 1_800_000_000_000L
    private var elapsed = 0L
    private val asks = mutableListOf<PhoneRequest>()

    /** What the server says to anything but joining. */
    private var reply: (Ask) -> ServerReply = { synced() }

    private val link = PhoneLink(phone, { _, message ->
        val request = checkNotNull(PhoneRequest.parse(checkNotNull(SignedMessage.decode(message)).payload))
        synchronized(asks) { asks += request }
        (if (request.ask is Ask.Join) ServerReply.Asked("Tuesday group") else reply(request.ask)).encode()
    }, store, { now }, { elapsed })

    private fun synced(
        items: List<Item> = emptyList(), signatures: Bytes? = null, historyFrom: Long = phone.lines.size.toLong(),
    ) = ServerReply.Synced("Tuesday group", "Sam", listOf(dana), items, signatures, historyFrom)

    private fun joined() {
        assertIs<ServerReply.Asked>(link.join(address, "Sam"))
        assertIs<ServerReply.Synced>(link.sync())
        asks.clear()
    }

    private val syncs get() = asks.map { it.ask }.filterIsInstance<Ask.Sync>()

    private fun within(seconds: Long = 5, what: String, latch: CountDownLatch) =
        assertTrue(latch.await(seconds, TimeUnit.SECONDS), "$what took too long")

    @Test
    fun leavingDoesNotWaitForASyncThatHangs() {
        joined()
        val asked = CountDownLatch(1)
        val answer = CountDownLatch(1)
        phone.waitingChange = Envelope.encode("{}".toByteArray(), emptyList())
        phone.partnerKeys = listOf(danaKey.publicKey)
        reply = {
            asked.countDown()
            answer.await()
            synced(signatures = Bytes(danaKey.bundle("{}".toByteArray())))
        }
        val sync = thread { link.sync() }
        within(what = "the sync", latch = asked)
        val left = CountDownLatch(1)
        thread {
            link.forget()
            left.countDown()
        }
        within(what = "leaving", latch = left)
        assertNull(link.state)
        answer.countDown()
        sync.join(5000)
        assertNull(link.state, "the late answer brought the group back")
        assertTrue(phone.offered.isEmpty(), "signatures from a group the phone left")
    }

    @Test
    fun theRemovalCanForgetTheGroupWhileASyncWaitsForThePhone() {
        joined()
        // The removal holds QuitLock's own lock, which the sync needs to read the overview.
        val quitlock = Any()
        val waiting = CountDownLatch(1)
        phone.onOverview = {
            waiting.countDown()
            synchronized(quitlock) {}
        }
        val forgotten = CountDownLatch(1)
        synchronized(quitlock) {
            thread { link.sync() }
            within(what = "the sync", latch = waiting)
            thread {
                link.forget()
                forgotten.countDown()
            }
            within(what = "forgetting the group", latch = forgotten)
        }
        assertNull(link.state)
    }

    @Test
    fun aLateAnswerDoesNotReachTheNextGroup() {
        joined()
        val next = LinkState(checkNotNull(ServerAddress.parse("other.example")), "Sam", Bytes(LinkKey.generate().seed()), group = "Other")
        reply = {
            link.forget()
            store.save(next)
            synced()
        }
        link.sync()
        assertEquals(next, link.state)
    }

    @Test
    fun leavingTellsTheServerUnderANewNumber() {
        joined()
        now -= 60_000 // The clock was set back.
        val last = assertNotNull(link.state).seq
        reply = { ServerReply.Done }
        val goodbye = assertNotNull(link.startLeaving())
        assertNull(link.state, "left before the server is told")
        assertTrue(asks.isEmpty())
        assertTrue(goodbye.send())
        assertEquals(Ask.Leave, asks.single().ask)
        assertTrue(asks.single().seq > last)
        assertEquals(LinkEvent.LEFT, phone.events.last())
    }

    @Test
    fun aPhoneWithNoIdLeftStillForgetsTheGroup() {
        joined()
        phone.deviceId = null
        assertNull(link.forget())
        assertNull(link.state)
    }

    @Test
    fun aLongSyncStopsAndGoesOnNextTime() {
        joined()
        phone.lines = List(100) { "$it" }
        reply = { ask ->
            elapsed += 50_000
            synced(historyFrom = (link.state?.historyFrom ?: 0) + (ask as Ask.Sync).history.size)
        }
        link.sync()
        assertEquals(30, link.state?.historyFrom, "three rounds pass two minutes")
        link.sync()
        assertEquals(60, link.state?.historyFrom)
    }

    @Test
    fun aServerCannotHaveTheHistorySentOverAndOver() {
        joined()
        phone.lines = List(20) { "$it" }
        reply = { synced(historyFrom = 0) }
        link.sync()
        assertEquals(1, syncs.size)
    }

    @Test
    fun signaturesAreOfferedOnceASyncAndOnlyWhenTheyAddSomething() {
        joined()
        val payload = "{}".toByteArray()
        phone.waitingChange = Envelope.encode(payload, emptyList())
        reply = { synced(signatures = Bytes(danaKey.bundle(payload))) }
        link.sync()
        assertTrue(phone.offered.isEmpty(), "Dana is no partner of this phone")

        phone.partnerKeys = listOf(danaKey.publicKey)
        phone.countingDown = true
        link.sync()
        assertTrue(phone.offered.isEmpty(), "nothing can complete while another change counts down")

        phone.countingDown = false
        asks.clear()
        link.sync()
        assertEquals(1, phone.offered.size)
        assertEquals(2, syncs.size, "the group hears at once what they led to")

        phone.waitingChange = danaKey.bundle(payload)
        link.sync()
        assertEquals(1, phone.offered.size, "that signature is there already")

        phone.waitingChange = Envelope.encode("[]".toByteArray(), emptyList())
        link.sync()
        assertEquals(1, phone.offered.size, "they are for another change")
    }

    @Test
    fun aLogThatWasNotSentCanBeAcceptedAgain() {
        joined()
        val request = Item("i1", Item.Kind.LOG_REQUEST, dana.id)
        reply = { synced(items = listOf(request)) }
        link.sync()
        reply = { throw IOException("down") }
        assertEquals(Accepted.NotSent, link.accept(request, FakePhone.PIN))
        assertEquals(1, link.state?.inbox?.size)
        reply = { ServerReply.Done }
        assertIs<Accepted.Done>(link.accept(request, FakePhone.PIN))
        assertEquals(listOf(Answer("i1", Answer.Step.ACCEPTED)), link.state?.answers)
        assertEquals(Accepted.Gone, link.accept(request, FakePhone.PIN))
    }

    @Test
    fun theScreenLockAcceptsOnlyWhereTheOwnerLetIt() {
        joined()
        val request = Item("i1", Item.Kind.LOG_REQUEST, dana.id)
        reply = { synced(items = listOf(request)) }
        link.sync()
        reply = { ServerReply.Done }
        assertEquals(Accepted.NotApproved(SecretCheck.NotSet), link.accept(request, Proof.ScreenLock))
        assertTrue(asks.none { it.ask is Ask.SendLog })
        phone.screenLock = true
        assertIs<Accepted.Done>(link.accept(request, Proof.ScreenLock))
    }

    @Test
    fun onlyWhatTheHolderWasShownCanBeAccepted() {
        joined()
        val shown = Item("i1", Item.Kind.LOG_REQUEST, dana.id, note = "Please")
        reply = { synced(items = listOf(shown)) }
        link.sync()
        // Another thing under the same ID, while the holder types their PIN.
        reply = { synced(items = listOf(shown.copy(note = "Something else"))) }
        link.sync()
        assertEquals(Accepted.Gone, link.accept(shown, FakePhone.PIN))
        assertTrue(asks.none { it.ask is Ask.SendLog })
        assertEquals(1, link.state?.inbox?.size)
    }

    @Test
    fun aLeaderWhoIsAPartnerAlreadyIsNotAskedAbout() {
        joined()
        val add = danaKey.bundle(Payloads.addPartner(phone.deviceId!!, danaKey.publicKey, now))
        reply = { synced(items = listOf(Item("i1", Item.Kind.ADD_LEADER, dana.id, Bytes(add)))) }
        link.sync()
        assertEquals("i1", link.state?.inbox?.single()?.id)

        // The same offer after joining again, with the partner kept from the last time.
        link.forget()
        phone.partnerKeys = listOf(danaKey.publicKey)
        joined()
        link.sync()
        assertTrue(assertNotNull(link.state).inbox.isEmpty())
        assertEquals(listOf(Answer("i1", Answer.Step.ACCEPTED)), link.state?.answers)
        assertTrue(phone.offered.isEmpty(), "nothing was changed for it")
    }

    @Test
    fun decliningDuringASyncIsKept() {
        joined()
        val request = Item("i1", Item.Kind.LOG_REQUEST, dana.id)
        reply = { synced(items = listOf(request)) }
        link.sync()
        reply = {
            link.decline("i1")
            synced(items = listOf(request)) // It has not heard yet.
        }
        link.sync()
        assertTrue(assertNotNull(link.state).inbox.isEmpty())
        assertEquals(Answer.Step.DECLINED, link.state?.answers?.single()?.step)
    }

    @Test
    fun theHistoryHearsOfEachStepOnce() {
        joined()
        link.sync()
        reply = { ServerReply.Refused(Refusal.TOO_MANY) }
        link.sync()
        assertEquals("too_many", link.state?.lastError)
        reply = { ServerReply.Refused(Refusal.UNKNOWN_PHONE) }
        link.sync()
        link.sync()
        assertNull(link.state)
        assertEquals(listOf(LinkEvent.ASKED, LinkEvent.JOINED, LinkEvent.ENDED), phone.events)
    }

    @Test
    fun aPhoneNotYetAcceptedSaysNothingOfItself() {
        phone.lines = listOf("one", "two")
        phone.waitingChange = Envelope.encode("{}".toByteArray(), emptyList())
        assertIs<ServerReply.Asked>(link.join(address, "Sam"))
        assertTrue(phone.overview().device.details.isNotEmpty())
        assertEquals(phone.overview().device.copy(details = emptyList()), assertIs<Ask.Join>(asks.single().ask).device)
        reply = { ServerReply.Asked("Tuesday group") }
        link.sync()
        val asking = syncs.single()
        assertEquals(Overview("1.0.0", "dev", Device(), jsonOf()), asking.overview)
        assertTrue(asking.history.isEmpty())
        assertNull(asking.waiting)

        // Accepted since: that sync brings the news, and one more follows with everything.
        asks.clear()
        reply = { synced(historyFrom = if ((it as Ask.Sync).history.isEmpty()) 0 else phone.lines.size.toLong()) }
        link.sync()
        assertEquals(listOf(false, true), syncs.map { it.waiting != null })
        assertEquals(phone.lines.toList(), syncs.last().history)
        assertEquals(phone.overview(), syncs.last().overview)
    }

    @Test
    fun aPhoneNotYetAcceptedSaysWhenItLastAsked() {
        link.join(address, "Sam")
        reply = { ServerReply.Asked("Tuesday group") }
        link.sync()
        assertEquals(now, link.state?.lastSync)
        assertFalse(assertNotNull(link.state).joined)
        assertTrue(syncs.single().history.isEmpty(), "no history before a leader accepts")
    }
}
