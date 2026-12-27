/*
 * The phone's side of a group's own server: joining, reporting, and holding
 * what the group sends until the holder decides. The Android app and Circle's
 * simulated phone both use it.
 *
 * The rule it keeps: nothing a server sends reaches QuitLock's acceptance path
 * until the holder accepts it on the phone. The one exception adds partners'
 * signatures to the very change already waiting there, which is checked byte
 * for byte first (docs/src/protocol/group-server.md, "On the phone").
 */
package org.quitlock.circle.protocol

import dev.t342.tracemark.logger
import org.quitlock.core.Approval
import org.quitlock.core.Body
import org.quitlock.core.BundleProcessor.Proof
import org.quitlock.core.BundleResult
import org.quitlock.core.Bytes
import org.quitlock.core.Envelope
import org.quitlock.core.Payload
import org.quitlock.core.ResultCode
import org.quitlock.core.Role
import org.quitlock.core.SecretCheck
import org.quitlock.core.Signatures
import org.quitlock.core.keyId
import java.io.IOException
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/** Codes, counts and IDs only: never a name, a key, a join code or what is reported. */
private val trace = logger("circle.PhoneLink")

/**
 * One phone's link with one server. Safe to use from several threads:
 *
 * - [saving] guards the stored state. It is held only to read and save it,
 *   never while calling the phone, which has locks of its own, or the server.
 *   So [forget] works at once, even in the middle of QuitLock's own removal
 *   or of a sync that hangs.
 * - [sending] lets one message out at a time, since the server refuses one
 *   that arrives after a later one. Leaving does not wait for it.
 * - What an answer changes is saved only if the link that asked is still the
 *   stored one ([change]). A late answer cannot bring back a group the phone
 *   left, nor reach the one it joined since.
 */
class PhoneLink(
    private val phone: PhoneSide,
    private val transport: Transport,
    private val store: LinkStore,
    /** The wall clock, Unix milliseconds. */
    private val nowMs: () -> Long,
    /** A clock that only goes forward, to end a sync that takes too long. */
    private val elapsedMs: () -> Long = { System.nanoTime() / 1_000_000 },
) {
    private val saving = Any()
    private val sending = ReentrantLock()
    private val accepting = Any()

    val state: LinkState? get() = synchronized(saving) { store.load() }

    /**
     * Save what [with] makes of the state of the link whose key is [seed];
     * null ends the link. Returns what is stored after, which is null too when
     * the phone has left that group meanwhile.
     */
    private fun change(seed: Bytes, with: (LinkState) -> LinkState?): LinkState? = synchronized(saving) {
        val before = store.load()?.takeIf { it.seed == seed } ?: return null
        with(before).also(store::save)
    }

    /** Ask to join the group at [server] as [alias]. Null if the server could not be reached or understood. */
    fun join(server: ServerAddress, alias: String): ServerReply? = sending.withLock {
        checkNotNull(phone.deviceId) { "the phone is not set up" }
        val seed = Bytes(LinkKey.generate().seed())
        synchronized(saving) {
            check(store.load() == null) { "leave the current group first" }
            store.save(LinkState(server, alias, seed))
        }
        // Who is asking, for the leader who decides. The details come once one has accepted.
        val reply = send(seed, Ask.Join(alias, phone.overview().device.copy(details = emptyList())))
        // Kept only when the server took the request: a failed try leaves nothing behind.
        change(seed) { if (reply is ServerReply.Asked) it.copy(group = reply.group, lastError = null) else null }
        trace.info("asked to join", "reply" to (reply?.wire ?: "none"))
        if (reply is ServerReply.Asked) phone.happened(LinkEvent.ASKED)
        reply
    }

    /** Report how the phone is and collect what is new. Null if that failed; [LinkState.lastError] says why. */
    fun sync(): ServerReply? = sending.withLock {
        val seed = state?.seed ?: return null
        val started = elapsedMs()
        val reply = report(seed, started)
        val signatures = (reply as? ServerReply.Synced)?.signatures ?: return reply
        // Once a sync, however many rounds it took: each offer is a line in the
        // history, and a server must not be able to fill that up. Then once
        // more, so the group sees what they led to.
        if (state?.seed == seed && addSignatures(signatures.toByteArray())) report(seed, started) ?: reply else reply
    }

    /** One message, and more while there is more history than one holds. */
    private fun report(seed: Bytes, started: Long): ServerReply? {
        var last: ServerReply? = null
        for (round in 1..MAX_ROUNDS) {
            val before = state?.takeIf { it.seed == seed } ?: return last
            val reply = send(seed, if (before.joined) fullReport(before) else stillAsking(before))
            last = reply
            when (reply) {
                is ServerReply.Synced -> take(seed, reply, before.answers)
                is ServerReply.Asked -> change(seed) { it.copy(group = reply.group, lastSync = nowMs(), lastError = null) }
                is ServerReply.Refused -> refused(seed, reply.why)
                else -> {}
            }
            val after = state?.takeIf { it.seed == seed } ?: return reply
            if (reply !is ServerReply.Synced) return reply
            // Just accepted: the server has nothing of this phone yet.
            if (!before.joined) continue
            if (phone.history(after.historyFrom).isEmpty()) return reply
            // The server took none of them: sending them again now would change nothing.
            if (after.historyFrom <= before.historyFrom) return reply
            if (elapsedMs() - started > MAX_SYNC_MS) break
        }
        trace.info("sync stopped with history left to send", "then" to "the rest goes with the next one")
        return last
    }

    private fun fullReport(state: LinkState) = Ask.Sync(
        phone.overview().copy(lastError = state.lastError), phone.history(state.historyFrom),
        phone.waiting()?.let(::Bytes), state.answers, nowMs(),
    )

    /** Until a leader accepts the phone, whoever runs the server learns no more than the request to join said. */
    private fun stillAsking(state: LinkState): Ask.Sync {
        val overview = phone.overview()
        return Ask.Sync(Overview(overview.appVersion, overview.build, Device(), jsonOf(), lastError = state.lastError), now = nowMs())
    }

    private fun take(seed: Bytes, reply: ServerReply.Synced, sent: List<Answer>) {
        val deviceId = phone.deviceId
        // Read and checked before the state is locked: verifying signatures takes a while.
        val problems = reply.items.associate { it.id to problemWith(it, reply.leaders, deviceId) }
        val partners = phone.partnerKeys
        // Partners stay when a phone leaves a group, so one that joins again may have this leader already.
        val done = reply.items.filter { problems[it.id] == null && (it.body() as? Body.KeyAdd)?.publicKey in partners }.map { it.id }.toSet()
        var newlyJoined = false
        val after = change(seed) { before ->
            newlyJoined = !before.joined
            val known = before.leaders.associateBy { it.leader.id }
            val leaders = reply.leaders.map { leader ->
                val old = known[leader.id]
                KnownLeader(leader, if (old != null && old.leader.nickname != leader.nickname) old.leader.nickname else old?.formerly)
            }
            val answers = before.answers - sent.toSet()
            val answered = (answers + sent).map { it.item }.toSet()
            val new = reply.items.filter { it.id !in answered }
            val settled = new.mapNotNull { item ->
                problems[item.id]?.let { Answer(item.id, Answer.Step.FAILED, it) } ?: Answer(item.id, Answer.Step.ACCEPTED).takeIf { item.id in done }
            }
            val inbox = new.filter { item -> settled.none { it.item == item.id } }
            before.copy(
                joined = true, group = reply.group, alias = reply.alias, leaders = leaders, inbox = inbox,
                answers = answers + settled, historyFrom = reply.historyFrom, lastSync = nowMs(), lastError = null,
            )
        } ?: return
        trace.info(
            "synced", "leaders" to after.leaders.size, "inbox" to after.inbox.size,
            "unusable" to problems.count { it.value != null }, "partners_already" to done.size, "history_from" to reply.historyFrom,
        )
        if (newlyJoined) phone.happened(LinkEvent.JOINED)
    }

    /**
     * Partners' signatures for the change waiting on the phone. Dropped unless
     * they are for that very change, each one is a partner's, and one is new:
     * QuitLock would refuse anything else, and write a line about it each
     * time. True if QuitLock took them.
     */
    private fun addSignatures(bundle: ByteArray): Boolean {
        val waiting = phone.waiting()?.let(Envelope::decode)
        val offered = Envelope.decode(bundle)
        if (waiting == null || offered == null || offered.trailingBytes != 0 || !waiting.payload.contentEquals(offered.payload)) {
            trace.warn("signatures ignored: not for the waiting change", "waiting" to (waiting != null))
            return false
        }
        val partners = phone.partnerKeys.associateBy(::keyId)
        val genuine = offered.signatures.all { entry ->
            partners[entry.keyId]?.let { Signatures.verify(offered.payload, it, entry.signature) } == true
        }
        val had = waiting.signatures.map { it.keyId }.toSet()
        if (!genuine || offered.signatures.all { it.keyId in had }) {
            trace.warn("signatures ignored: not a partner's, or already there", "count" to offered.signatures.size, "genuine" to genuine)
            return false
        }
        if (phone.countingDown) {
            trace.info("signatures left for later: another change is counting down", "count" to offered.signatures.size)
            return false
        }
        val result = phone.offer(bundle)
        trace.info("partners' signatures added", "count" to offered.signatures.size, "code" to result.code.wire, "effect" to result.effect)
        return result.code == ResultCode.OK
    }

    private fun refused(seed: Bytes, why: Refusal) {
        trace.warn("sync refused", "why" to why.wire)
        if (why != Refusal.UNKNOWN_PHONE) {
            change(seed) { it.copy(lastError = why.wire) }
            return
        }
        // Declined or removed: the group has nothing of this phone any more, so the link ends too.
        var ended = false
        change(seed) {
            ended = true
            null
        }
        if (ended) phone.happened(LinkEvent.ENDED)
    }

    /**
     * Why [item] cannot be shown, or null if it can. What it changes on the
     * phone is still decided by QuitLock; this keeps out anything that is not
     * what it says, before a person is asked about it.
     */
    private fun problemWith(item: Item, leaders: List<Leader>, deviceId: Bytes?): String? {
        if (item.kind == Item.Kind.LOG_REQUEST) return null
        val envelope = item.bundle?.let { Envelope.decode(it.toByteArray()) } ?: return ResultCode.MALFORMED.wire
        val payload = (Payload.parse(envelope.payload) as? Payload.Companion.Parsed.Ok)?.payload ?: return ResultCode.MALFORMED.wire
        if (payload.deviceId != deviceId) return ResultCode.WRONG_DEVICE.wire
        if (payload.expires <= nowMs()) return ResultCode.EXPIRED.wire
        val keys = leaders.mapNotNull { it.publicKey }.associateBy(::keyId)
        val signers = envelope.signatures.map { entry ->
            keys[entry.keyId]?.takeIf { Signatures.verify(envelope.payload, it, entry.signature) } ?: return ResultCode.BAD_SIGNATURE.wire
        }
        val body = payload.body
        val fits = when (item.kind) {
            // The key added must be that of the leader it says it is from, and signed by it.
            Item.Kind.ADD_LEADER -> body is Body.KeyAdd && body.role == Role.PARTNER && body.publicKey in signers &&
                body.publicKey == leaders.firstOrNull { it.id == item.from }?.publicKey
            Item.Kind.SUGGESTION -> body is Body.Config && body.replaces != null
            Item.Kind.LOG_REQUEST -> true
        }
        return if (fits) null else ResultCode.NOT_PERMITTED.wire
    }

    /**
     * Accept [item] as the owner, who proves it with their phone PIN or
     * password, or the phone's screen lock if they turned that on. It must
     * be the very item the holder was shown: a sync since may have brought
     * another one under the same ID. Slow on purpose: call it off the main thread.
     */
    fun accept(item: Item, proof: Proof): Accepted = synchronized(accepting) {
        val before = state
        if (before == null || item !in before.inbox) return Accepted.Gone
        // Checked first, so a wrong PIN leaves nothing waiting on the phone.
        val check = phone.checkOwner(proof)
        if (check != SecretCheck.Right) return Accepted.NotApproved(check)
        if (item.kind == Item.Kind.LOG_REQUEST) {
            if (!sendLog()) return Accepted.NotSent
            answer(before.seed, item, Answer(item.id, Answer.Step.ACCEPTED))
            phone.happened(LinkEvent.ACCEPTED, item.kind)
            return Accepted.Done(BundleResult(ResultCode.OK))
        }
        if (phone.waiting() != null) return Accepted.Busy
        val offered = phone.offer(checkNotNull(item.bundle).toByteArray())
        val result = if (offered.code == ResultCode.OK && offered.waiting && Role.OWNER in offered.needs) {
            (phone.approveAsOwner(proof) as? Approval.Done)?.result ?: offered
        } else offered
        val step = if (result.code == ResultCode.OK) Answer.Step.ACCEPTED else Answer.Step.FAILED
        answer(before.seed, item, Answer(item.id, step, if (step == Answer.Step.ACCEPTED) result.effect else result.code.wire))
        trace.info("item accepted", "kind" to item.kind.wire, "code" to result.code.wire, "effect" to result.effect)
        phone.happened(LinkEvent.ACCEPTED, item.kind)
        Accepted.Done(result)
    }

    /** [accept] with the owner's phone PIN or password. */
    fun accept(item: Item, secret: String): Accepted = accept(item, Proof.Secret(secret))

    /** Decline [id]. Needs no PIN: it changes nothing. */
    fun decline(id: String) {
        val before = state
        val item = before?.inbox?.firstOrNull { it.id == id } ?: return
        answer(before.seed, item, Answer(id, Answer.Step.DECLINED))
        trace.info("item declined", "kind" to item.kind.wire)
        phone.happened(LinkEvent.DECLINED, item.kind)
    }

    /** Take [item] out of the inbox, and keep [answer] for the next sync. */
    private fun answer(seed: Bytes, item: Item, answer: Answer) {
        change(seed) { state -> state.copy(inbox = state.inbox.filter { it.id != item.id }, answers = state.answers + answer) }
    }

    /** Send the app log. Only ever because the holder asked for it or accepted a request. */
    fun sendLog(): Boolean {
        // The newest lines, when it is longer than a message.
        val lines = ArrayDeque<String>()
        var size = 0
        for (line in phone.appLog().asReversed()) {
            val clean = plain(line, MAX_LINE)
            size += clean.length + 8
            if (size > MAX_LOG) break
            lines.addFirst(clean)
        }
        return sending.withLock { send(state?.seed ?: return false, Ask.SendLog(lines.toList())) == ServerReply.Done }
    }

    /** A one-time code for setting a web password, or null if the server did not give one. */
    fun signInCode(): ServerReply.SignInCode? =
        sending.withLock { send(state?.seed ?: return null, Ask.SignInCode) as? ServerReply.SignInCode }

    /**
     * Leave the group, at once: the link is gone whether or not the server can
     * be reached. Protection and partners stay as they are. What is returned
     * tells the server; null if the phone was in no group.
     */
    fun startLeaving(): Goodbye? = forget()?.also { phone.happened(LinkEvent.LEFT) }

    /** [startLeaving], and tell the server. True if it confirmed that it deleted the phone's data. */
    fun leave(): Boolean = startLeaving()?.send() ?: false

    /**
     * The same without a line in the history, for QuitLock's own removal,
     * which says enough. Waits for nothing but a moment's storage.
     */
    fun forget(): Goodbye? {
        val deviceId = phone.deviceId
        val left = synchronized(saving) { store.load()?.also { store.save(null) } } ?: return null
        trace.info("the group is forgotten", "joined" to left.joined, "inbox" to left.inbox.size)
        // Nothing to sign for once the phone's own ID is gone.
        if (deviceId == null) return null
        // Signed with the key just forgotten, under a number no message of it had.
        val request = PhoneRequest(left.server.name, deviceId, maxOf(nowMs(), left.seq + 1), Ask.Leave)
        return Goodbye(left.server, left.key.sign(request.encode()).encode())
    }

    /** The last message to a server the phone has already forgotten. */
    inner class Goodbye internal constructor(private val server: ServerAddress, private val message: ByteArray) {
        /** Ask the server to delete what it has of the phone. True if it confirmed. Waits for the network. */
        fun send(): Boolean {
            val told = exchange(server, message, Ask.Leave.op).first == ServerReply.Done
            trace.info("the server was told that the phone left", "confirmed" to told)
            return told
        }
    }

    /** Send [ask] for the link with [seed], or null when the server cannot be reached or understood, with the reason kept. */
    private fun send(seed: Bytes, ask: Ask): ServerReply? {
        val deviceId = phone.deviceId ?: return null
        // Saved before sending: a number is never used twice, even if the app stops here.
        val state = change(seed) { it.copy(seq = maxOf(nowMs(), it.seq + 1)) } ?: return null
        val message = state.key.sign(PhoneRequest(state.server.name, deviceId, state.seq, ask).encode())
        val (reply, problem) = exchange(state.server, message.encode(), ask.op)
        if (problem != null) change(seed) { it.copy(lastError = problem) }
        return reply
    }

    /** The answer to [message], or why there is none. */
    private fun exchange(server: ServerAddress, message: ByteArray, op: String): Pair<ServerReply?, String?> = try {
        val reply = ServerReply.parse(transport.send(server, message))
        if (reply == null) trace.warn("the server's answer is not one this version reads", "op" to op)
        reply to (if (reply == null) LinkState.NOT_READ else null)
    } catch (e: IOException) {
        trace.warn("server not reached", "op" to op, "error" to e.javaClass.simpleName)
        null to LinkState.NOT_REACHED
    }

    private companion object {
        /** Messages in one sync. Each carries up to about 256 KiB of history. */
        const val MAX_ROUNDS = 12

        /** No further message in a sync that has taken this long. */
        const val MAX_SYNC_MS = 2 * 60 * 1000L
        const val MAX_LINE = 4000
        const val MAX_LOG = 1024 * 1024
    }
}
