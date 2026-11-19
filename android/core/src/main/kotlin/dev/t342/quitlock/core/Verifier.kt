package dev.t342.quitlock.core

/** Everything about the device that deciding on a bundle depends on. */
data class DeviceState(
    val lifecycle: Lifecycle,
    val deviceId: Bytes?,
    val ownerKeys: List<Bytes>,
    val partnerKey: Bytes?,
    val lastSeq: Long,
    val pendingAction: Boolean,
    val config: Json.Obj?,
    /** True while the phone waits to pair a new key (a re-pair was started on the phone). */
    val awaitingReEnrolment: Boolean = false,
    val ownerPhoneSecret: Boolean = false,
    val partnerPhoneSecret: Boolean = false,
    /** True while the phone is ready for a partner key (Add a partner, Use a computer). */
    val partnerReady: Boolean = false,
    /** The change waiting for approvals, if any (docs/src/protocol/verification.md, "Waiting changes"). */
    val waiting: Waiting? = null,
    /** The stored state was damaged and salvaged ([Enrolment.damaged]). */
    val damaged: Boolean = false,
) {
    /**
     * A partner exists while there is a partner key, a partner phone secret,
     * or both. Damaged state counts as one, whichever it was: the stricter reading.
     */
    val partnerMode: Boolean get() = partnerKey != null || partnerPhoneSecret || damaged
}

/**
 * Config knowledge the verifier needs: validity and the tightening
 * classifier. [ConfigRulesV1] is the real one. [Pessimistic] treats every
 * change as loosening and is for tests of the other steps.
 */
interface ConfigRules {
    fun isValid(config: Json.Obj): Boolean
    fun isTightening(current: Json.Obj, proposed: Json.Obj): Boolean

    object Pessimistic : ConfigRules {
        override fun isValid(config: Json.Obj) = true
        override fun isTightening(current: Json.Obj, proposed: Json.Obj) = false
    }
}

sealed interface Verdict {
    /**
     * The bundle passed every check. [missing] lists the roles that still have
     * to approve: when it is not empty the bundle waits (5.1) instead of taking
     * effect. [delayed] means it must wait out the delay tier once approved.
     * [trailingBytes] counts the bytes after the envelope: for an update in a
     * file, the APK. [signatures] are the ones that verified, merged with a
     * waiting change's when [completing]: the payload is the waiting one.
     */
    data class Accepted(
        val payload: Payload,
        val delayed: Boolean,
        val trailingBytes: Int = 0,
        val missing: Set<Role> = emptySet(),
        val payloadBytes: ByteArray = ByteArray(0),
        val signatures: List<SignatureEntry> = emptyList(),
        val completing: Boolean = false,
    ) : Verdict {
        val waits: Boolean get() = missing.isNotEmpty()
    }
    data class Rejected(val code: ResultCode) : Verdict
}

/**
 * The single acceptance path (docs/src/protocol/verification.md, "Acceptance"). Both transports,
 * session and file import, feed bytes into [check]. It only decides; storing
 * the sequence number and applying or queueing the action is the caller's job.
 */
class Verifier(private val rules: ConfigRules = ConfigRulesV1) {

    fun check(bytes: ByteArray, device: DeviceState, nowMs: Long): Verdict {
        fun reject(code: ResultCode) = Verdict.Rejected(code)

        // Step 1: envelope.
        val envelope = Envelope.decode(bytes) ?: return reject(ResultCode.MALFORMED)

        // Step 2: payload, parsed but trusted for nothing yet.
        val payload = when (val parsed = Payload.parse(envelope.payload)) {
            is Payload.Companion.Parsed.Failed -> return reject(parsed.code)
            is Payload.Companion.Parsed.Ok -> parsed.payload
        }
        val body = payload.body
        if (envelope.trailingBytes != 0 && body !is Body.Update) return reject(ResultCode.MALFORMED)

        // The same payload as the waiting change: this adds approvals to it.
        val waitingEnvelope = device.waiting?.let { Envelope.decode(it.envelope.toByteArray()) }
        val completing = waitingEnvelope != null && waitingEnvelope.payload.contentEquals(envelope.payload)

        // Step 3: signatures, over the bytes exactly as received. Every one must pass.
        if (envelope.signatures.isEmpty() && body is Body.Enrol) return reject(ResultCode.MISSING_SIGNATURE)
        if (envelope.signatures.map { it.keyId }.toSet().size != envelope.signatures.size) {
            return reject(ResultCode.MALFORMED)
        }
        val known = HashMap<Bytes, Pair<Bytes, Role?>>()
        val (owners, partner) = if (body is Body.Enrol) body.ownerKeys to body.partnerKey
        else device.ownerKeys to device.partnerKey
        for (key in owners) known[keyId(key)] = key to Role.OWNER
        if (partner != null) known[keyId(partner)] = partner to Role.PARTNER
        // A partner key being added signs too, to prove it is held. That
        // signature is nobody's approval (role null).
        val provingKey = (body as? Body.KeyAdd)?.takeIf { it.role == Role.PARTNER }?.publicKey
        if (provingKey != null && keyId(provingKey) !in known) known[keyId(provingKey)] = provingKey to null

        val approvals = HashSet<Role>()
        var proved = false
        val verified = ArrayList<SignatureEntry>()
        for (entry in envelope.signatures) {
            val (key, role) = known[entry.keyId] ?: return reject(ResultCode.UNKNOWN_KEY)
            if (!Signatures.verify(envelope.payload, key, entry.signature)) return reject(ResultCode.BAD_SIGNATURE)
            if (role != null) approvals += role
            if (key == provingKey) proved = true
            verified += entry
        }
        if (completing) {
            // The stored signatures were verified when they arrived, but keys
            // may have changed since: check them again, and keep each key once.
            for (entry in waitingEnvelope.signatures) {
                if (verified.any { it.keyId == entry.keyId }) continue
                val (key, role) = known[entry.keyId] ?: continue
                if (!Signatures.verify(envelope.payload, key, entry.signature)) continue
                if (role != null) approvals += role
                if (key == provingKey) proved = true
                verified += entry
            }
            if (verified.size > Envelope.MAX_SIGNATURES) return reject(ResultCode.MALFORMED)
            approvals += device.waiting.phoneApprovals.keys
        }

        // Step 4: device binding.
        val adoptsId = body is Body.Enrol && device.deviceId == null
        if (!adoptsId && payload.deviceId != device.deviceId) return reject(ResultCode.WRONG_DEVICE)

        // Steps 5 and 6: expiry and sequence. A waiting change was checked for
        // its sequence number when it arrived and has consumed nothing since.
        if (nowMs >= payload.expires) return reject(ResultCode.EXPIRED)
        if (!completing) {
            if (payload.seq <= device.lastSeq) return reject(ResultCode.STALE_SEQUENCE)
            if (payload.seq > nowMs + MAX_FUTURE_MS) return reject(ResultCode.SEQUENCE_IN_FUTURE)
        }

        // Step 7: state, mode, and who has to approve.
        val hasKeys = device.ownerKeys.isNotEmpty()
        val partnerMode = device.partnerMode
        val ownerOnly = setOf(Role.OWNER)
        val partnerOnly = setOf(Role.PARTNER)
        val ifPartnered = if (partnerMode) setOf(Role.OWNER, Role.PARTNER) else ownerOnly

        val required: Set<Role>
        val loosening: Boolean
        when (body) {
            is Body.Enrol -> {
                val fresh = device.lifecycle == Lifecycle.UNARMED && !hasKeys
                if (!fresh && !device.awaitingReEnrolment) return reject(ResultCode.WRONG_STATE)
                // A re-pair replaces the keys at once, so while armed it must
                // not loosen the config: that would skip the delay. The new
                // keys can then send a loosening change, which waits as usual.
                val current = device.config
                if (device.lifecycle == Lifecycle.ARMED && current != null &&
                    body.config != current && !rules.isTightening(current, body.config)
                ) {
                    return reject(ResultCode.NOT_PERMITTED)
                }
                // Step 7c: an enrolment is signed by an owner key it lists.
                if (Role.OWNER !in approvals) return reject(ResultCode.INSUFFICIENT_SIGNATURES)
                required = ownerOnly
                loosening = false
            }
            else -> {
                if (device.lifecycle == Lifecycle.NOT_OWNER || !hasKeys) return reject(ResultCode.WRONG_STATE)
                when (body) {
                    is Body.Config -> {
                        val current = device.config
                        loosening = current == null || !rules.isTightening(current, body.config)
                        required = if (loosening) ifPartnered else ownerOnly
                    }
                    is Body.Update -> {
                        required = ifPartnered
                        loosening = true
                    }
                    is Body.KeyAdd -> {
                        if (body.publicKey in device.ownerKeys || body.publicKey == device.partnerKey) {
                            return reject(ResultCode.NOT_PERMITTED)
                        }
                        if (body.role == Role.PARTNER) {
                            // One partner key at most. A partner with only a
                            // phone secret may add a key with their own approval.
                            if (device.partnerKey != null) return reject(ResultCode.NOT_PERMITTED)
                            if (!proved) return reject(ResultCode.INSUFFICIENT_SIGNATURES)
                            required = if (partnerMode) partnerOnly else ownerOnly
                            loosening = false
                        } else {
                            required = ifPartnered
                            loosening = true
                        }
                    }
                    is Body.KeyRemove -> {
                        val permitted = body.role == Role.OWNER &&
                            body.publicKey in device.ownerKeys && device.ownerKeys.size > 1
                        if (!permitted) return reject(ResultCode.NOT_PERMITTED)
                        required = ifPartnered
                        loosening = true
                    }
                    Body.PartnerRemove -> {
                        if (!partnerMode) return reject(ResultCode.NOT_PERMITTED)
                        required = ifPartnered
                        loosening = true
                    }
                    is Body.PhoneSecretAllow -> {
                        if (body.role == Role.PARTNER && !partnerMode) return reject(ResultCode.NOT_PERMITTED)
                        required = setOf(body.role)
                        loosening = false
                    }
                    Body.Exit -> {
                        required = ifPartnered
                        loosening = true
                    }
                    is Body.Enrol -> error("handled above")
                }
            }
        }
        val missing = required - approvals

        // Step 7d: a config change that names the config it replaces was
        // approved as a change from that one, so it holds only while that is
        // the config in force.
        if (body is Body.Config && body.replaces != null && body.replaces != device.config) {
            return reject(ResultCode.CONFIG_CHANGED)
        }

        // Step 8: config validity.
        val config = when (body) {
            is Body.Enrol -> body.config
            is Body.Config -> body.config
            else -> null
        }
        if (config != null && !rules.isValid(config)) return reject(ResultCode.INVALID_CONFIG)

        // Step 9a: nothing is delayed before arming; while armed, one pending
        // action at most. Only once the approvals are complete: until then the
        // change waits, and may wait out a countdown already running.
        val delayed = loosening && device.lifecycle == Lifecycle.ARMED
        if (missing.isEmpty() && delayed && device.pendingAction) return reject(ResultCode.PENDING_ACTION_EXISTS)

        // Step 9b: still lacking approvals, it waits; one waiting change at a time.
        if (missing.isNotEmpty() && device.waiting != null && !completing) return reject(ResultCode.APPROVAL_PENDING)

        return Verdict.Accepted(payload, delayed, envelope.trailingBytes, missing, envelope.payload, verified, completing)
    }

    private companion object {
        const val MAX_FUTURE_MS = 24L * 60 * 60 * 1000
    }
}
