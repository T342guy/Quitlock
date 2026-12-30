/*
 * A phone without a phone: QuitLock's real acceptance path, delay engine and
 * event log, over storage in memory and a clock that can be moved. What it
 * cannot show is anything Android does, such as suspending apps.
 */
package org.quitlock.circle.simphone

import dev.t342.tracemark.Tracemark
import dev.t342.tracemark.dumpText
import org.quitlock.circle.protocol.Device
import org.quitlock.circle.protocol.Item
import org.quitlock.circle.protocol.LinkEvent
import org.quitlock.circle.protocol.LinkState
import org.quitlock.circle.protocol.LinkStore
import org.quitlock.circle.protocol.Overview
import org.quitlock.circle.protocol.Payloads
import org.quitlock.circle.protocol.PhoneLink
import org.quitlock.circle.protocol.PhoneSide
import org.quitlock.circle.protocol.Transport
import org.quitlock.circle.protocol.json
import org.quitlock.circle.protocol.jsonOf
import org.quitlock.core.Approval
import org.quitlock.core.BundleProcessor
import org.quitlock.core.BundleProcessor.Proof
import org.quitlock.core.BundleResult
import org.quitlock.core.Bytes
import org.quitlock.core.Clock
import org.quitlock.core.Config
import org.quitlock.core.DelayEngine
import org.quitlock.core.Effects
import org.quitlock.core.Enrolment
import org.quitlock.core.EnrolmentStore
import org.quitlock.core.EventLog
import org.quitlock.core.Json
import org.quitlock.core.Lifecycle
import org.quitlock.core.LogStore
import org.quitlock.core.Pending
import org.quitlock.core.PendingStore
import org.quitlock.core.ResultCode
import org.quitlock.core.Role
import org.quitlock.core.SecretCheck
import org.quitlock.core.SecretHasher
import org.quitlock.core.SecretKind
import org.quitlock.core.sha256

/** A clock that only moves by [skip], or also with real time when [live]. */
class SimClock(start: Long = System.currentTimeMillis(), private val live: Boolean = false) : Clock {
    private val offset = start - System.currentTimeMillis()
    private var skipped = 0L
    private fun real() = if (live) System.currentTimeMillis() + offset else frozen
    private val frozen = start
    override fun wallMs() = real() + skipped
    override fun elapsedMs() = wallMs() - frozen + 1000
    override fun bootCount() = 1L
    fun skip(ms: Long) {
        skipped += ms
    }
}

class SimPhone(
    val name: String,
    transport: Transport,
    val clock: SimClock = SimClock(),
    val device: Device = Device("Simulated", "Phone", "No Android", listOf("battery" to "80 %", "storage" to "12 GB free of 128 GB")),
    /** The owner's phone PIN. */
    private val pin: String = "123456",
) {
    val owner = SimKey("owner of $name")
    private var enrolment = Enrolment()
    private var pending: Pending? = null
    private val lines = mutableListOf<String>()
    private var linkState: LinkState? = null
    var lifecycle = Lifecycle.UNARMED
        private set

    /** What a real phone would be keeping suspended: package to QuitLock's reason code. */
    var suspended: Map<String, String> = emptyMap()

    private val log = EventLog(object : LogStore {
        override fun append(line: String) {
            lines += line
        }
        override fun lines(): List<String> = lines.toList()
        override fun keepLast(count: Int) {
            while (lines.size > count) lines.removeAt(0)
        }
    }) { clock.wallMs() }

    private val engine = DelayEngine(object : PendingStore {
        override fun loadPending() = pending
        override fun savePending(pending: Pending?) {
            this@SimPhone.pending = pending
        }
    }, clock)

    private val effects = object : Effects {
        override fun enforce() = true
        override fun exit() {
            log.record("disarm", mapOf("how" to Json.Str("exit")))
            lifecycle = Lifecycle.NOT_OWNER
            link.leave()
        }
        override fun checkUpdate(apk: ByteArray): String? = null
        override fun stageUpdate(apk: ByteArray) = false
        override fun installUpdate(sha256: Bytes) = false
        override fun discardUpdate() {}
    }

    val processor = BundleProcessor(
        object : EnrolmentStore {
            override fun load() = enrolment
            override fun save(enrolment: Enrolment) {
                this@SimPhone.enrolment = enrolment
            }
        },
        { lifecycle }, { clock.wallMs() }, engine, effects, log = log, clock = clock,
    )

    private val side = object : PhoneSide {
        override val deviceId get() = enrolment.deviceId
        override val partnerKeys get() = enrolment.partnerKeys
        override val countingDown get() = engine.current() != null
        override fun overview() = Overview("1.0.0-sim", "dev", device, status(), enrolment.config)
        override fun history(from: Long) = log.page(from).lines
        override fun waiting() = enrolment.waiting?.envelope?.toByteArray()
        override fun offer(bundle: ByteArray) = processor.process(bundle, via = BundleProcessor.Via.GROUP)
        override fun checkOwner(proof: Proof): SecretCheck = processor.checkOwner(proof)
        override fun approveAsOwner(proof: Proof): Approval = processor.approveWaiting(Role.OWNER, proof)
        override fun appLog() = Tracemark.dumpText(reason = "sent to the group").lines()
        override fun happened(event: LinkEvent, item: Item.Kind?) {
            val fields = listOfNotNull("step" to event.wire, item?.let { "item" to it.wire })
            log.record("group", fields.associate { (name, value) -> name to Json.Str(value) })
        }
    }

    val link: PhoneLink = PhoneLink(side, transport, object : LinkStore {
        override fun load() = linkState
        override fun save(state: LinkState?) {
            linkState = state
        }
    }, nowMs = { clock.wallMs() })

    val config: Config get() = checkNotNull(enrolment.config?.let(Config::parse))
    val partnerKeys: List<Bytes> get() = enrolment.partnerKeys
    val countdown: Pending? get() = engine.current()
    val waitingType: String? get() = processor.waitingInfo()?.typeName
    val history: List<String> get() = lines.toList()

    /** Set the phone up as `quitlock setup` does: enrol the owner's key and send their phone PIN. */
    fun setUp(config: Config = Config.DEFAULT) {
        val id = Bytes(sha256("simulated phone $name".toByteArray()).toByteArray().copyOf(16))
        send("enrol", jsonOf("config" to config.toJson(), "device_id" to json(id.toHex()), "owner_keys" to json(listOf(Json.Str(owner.publicKey.toHex())))), id)
        clock.skip(1)
        val secret = SecretHasher().create(SecretKind.PIN, pin)
        send(
            "phone_secret",
            jsonOf(
                "hash" to json(secret.hash.toHex()), "iterations" to json(secret.iterations.toLong()), "kind" to json(secret.kind.wire),
                "memory_kib" to json(secret.memoryKib.toLong()), "role" to json("owner"), "salt" to json(secret.salt.toHex()),
            ),
        )
        clock.skip(1)
    }

    private fun send(type: String, body: Json.Obj, id: Bytes = checkNotNull(enrolment.deviceId)) {
        val result = processor.process(owner.bundle(Payloads.payload(type, id, clock.wallMs(), body)))
        check(result.code == ResultCode.OK) { "$type was refused: ${result.code.wire}" }
    }

    fun arm() {
        check(lifecycle == Lifecycle.UNARMED && enrolment.complete)
        lifecycle = Lifecycle.ARMED
        log.record("arm", mapOf("dns_host" to Json.Str(config.dnsHost), "delay_tier" to Json.Str(config.delayTier.wire)))
    }

    /** Propose a config change on the phone itself, approved there by the owner. */
    fun propose(proposed: Config): BundleResult = approved(processor.proposeConfigOnPhone(proposed.toJson(), Proof.Secret(pin)))

    fun requestExit(): BundleResult = approved(processor.requestExitOnPhone(Proof.Secret(pin)))

    private fun approved(approval: Approval): BundleResult = (approval as? Approval.Done)?.result ?: error("not approved: $approval")

    fun cancelCountdown() = processor.cancelPending()
    fun cancelWaiting() = processor.cancelWaiting()

    /** Let [ms] pass, and finish whatever is due. */
    fun skip(ms: Long) {
        clock.skip(ms)
        processor.runDue()
    }

    /** The same fields as QuitLock's `Links.kt` answers `{"op":"status"}` with. */
    private fun status(): Json.Obj {
        val people = processor.people()
        val info = processor.waitingInfo()
        fun roles(set: Set<Role>) = json(set.sortedBy { it.wire }.map { Json.Str(it.wire) })
        fun keys(list: List<Bytes>) = json(list.map { Json.Str(it.toHex()) })
        val stored = enrolment.config?.let(Config::parse)
        return jsonOf(
            "state" to json(when (lifecycle) { Lifecycle.ARMED -> "armed"; Lifecycle.UNARMED -> "unarmed"; Lifecycle.NOT_OWNER -> "not_owner" }),
            "mode" to json(enrolment.mode),
            "owner_keys" to keys(enrolment.ownerKeys),
            "partner_keys" to keys(enrolment.partnerKeys).takeIf { enrolment.partnerKeys.isNotEmpty() },
            "rule" to enrolment.ruleInForce?.toJson(),
            "self_check" to json(emptyList()),
            "dns_host" to json(stored?.dnsHost),
            "delay_tier" to json(stored?.delayTier?.wire),
            "dns_fallback" to json(stored?.dnsFallback),
            "dns_fallback_in_use" to stored?.dnsFallback?.let { Json.Bool(false) },
            "phone_secrets" to jsonOf("owner" to json(people.ownerSecret?.wire), "partner" to json(people.partnerSecret?.wire)),
            "partner_ready" to Json.Bool(people.partnerReadyMs != null),
            "pending" to engine.current()?.let {
                jsonOf("kind" to json(it.kind.wire), "remaining_ms" to json(it.countdown.remainingMs), "deadline" to json(engine.deadlineMs(it)))
            },
            "waiting" to info?.let {
                jsonOf(
                    "type" to json(it.typeName), "approved" to roles(it.approved), "needs" to roles(it.needs),
                    "expires" to json(it.payload.expires), "approved_partners" to keys(it.partnersSigned),
                    "partners_needed" to json(it.partnersNeeded.toLong()),
                )
            },
            "suspended" to if (lifecycle != Lifecycle.ARMED) null else json(
                suspended.toSortedMap().map { (name, why) -> jsonOf("package" to json(name), "reason" to json(why)) }
            ),
        )
    }
}
