package org.quitlock.core

/** Everything about the device that deciding on a bundle depends on. */
data class DeviceState(
    val lifecycle: Lifecycle,
    val deviceId: Bytes?,
    val ownerKeys: List<Bytes>,
    val partnerKeys: List<Bytes>,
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
    /** The partners' rule as stored; null means the default. */
    val rule: Rule? = null,
) {
    /**
     * A partner exists while there is a partner key, a partner phone secret,
     * or both. Damaged state counts as one, whichever it was: the stricter reading.
     */
    val partnerMode: Boolean get() = partnerKeys.isNotEmpty() || partnerPhoneSecret || damaged

    /** How many partners there are. A phone secret is the one partner's, if they also have a key. */
    val partnerCount: Int get() = if (!partnerMode) 0 else maxOf(partnerKeys.size, 1)

    /** The rule in force, brought within the partners there are; none in solo mode. Damaged state: the strictest. */
    val effectiveRule: Rule? get() = when {
        !partnerMode -> null
        damaged -> Rule.strictest(partnerCount)
        else -> (rule ?: Rule.DEFAULT).clampedTo(partnerCount)
    }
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
     * effect, and [partnersMissing] says how many more partners must.
     * [delayed] means it must wait out the delay tier once approved.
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
        val partnersMissing: Int = 0,
        /** A loosening action on an armed phone, approved by enough partners to skip the delay. */
        val atOnce: Boolean = false,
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
        val (owners, partners) = if (body is Body.Enrol) body.ownerKeys to body.partnerKeys
        else device.ownerKeys to device.partnerKeys
        for (key in owners) known[keyId(key)] = key to Role.OWNER
        for (key in partners) known[keyId(key)] = key to Role.PARTNER
        // A partner key being added signs too, to prove it is held. That
        // signature is nobody's approval (role null).
        val provingKey = (body as? Body.KeyAdd)?.takeIf { it.role == Role.PARTNER }?.publicKey
        if (provingKey != null && keyId(provingKey) !in known) known[keyId(provingKey)] = provingKey to null

        var ownerApproved = false
        /** An owner key signed: [ownerApproved] may also come from the owner phone secret. */
        var ownerSigned = false
        val partnerSigners = HashSet<Bytes>()
        var proved = false
        val verified = ArrayList<SignatureEntry>()
        fun count(key: Bytes, role: Role?) {
            if (role == Role.OWNER) {
                ownerApproved = true
                ownerSigned = true
            }
            if (role == Role.PARTNER) partnerSigners += key
            if (key == provingKey) proved = true
        }
        for (entry in envelope.signatures) {
            val (key, role) = known[entry.keyId] ?: return reject(ResultCode.UNKNOWN_KEY)
            if (!Signatures.verify(envelope.payload, key, entry.signature)) return reject(ResultCode.BAD_SIGNATURE)
            count(key, role)
            verified += entry
        }
        var partnerSecretApproved = false
        if (completing) {
            // The stored signatures were verified when they arrived, but keys
            // may have changed since: check them again, and keep each key once.
            for (entry in waitingEnvelope.signatures) {
                if (verified.any { it.keyId == entry.keyId }) continue
                val (key, role) = known[entry.keyId] ?: continue
                if (!Signatures.verify(envelope.payload, key, entry.signature)) continue
                count(key, role)
                verified += entry
            }
            if (verified.size > Envelope.MAX_SIGNATURES) return reject(ResultCode.MALFORMED)
            if (Role.OWNER in device.waiting.phoneApprovals) ownerApproved = true
            partnerSecretApproved = Role.PARTNER in device.waiting.phoneApprovals
        }
        // The phone secret belongs to the one partner there is, so with their
        // key it still counts once.
        val partnersApproved = partnerSigners.size +
            if (partnerSecretApproved && partnerSigners.isEmpty() && device.partnerKeys.size <= 1) 1 else 0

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
        val rule = device.effectiveRule

        var needOwner = true
        var needPartners = 0
        var loosening = false
        var atOnce = false

        /**
         * A loosening action: the owner and the rule's partners, then the
         * delay; with the rule's at-once number, at once, unless [ever] is false.
         */
        fun loosens(ever: Boolean = true) {
            loosening = true
            needPartners = rule?.delayed ?: 0
            atOnce = ever && rule != null && rule.atOnce > 0 && ownerApproved && partnersApproved >= rule.atOnce
        }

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
                if (!ownerApproved) return reject(ResultCode.INSUFFICIENT_SIGNATURES)
            }
            else -> {
                if (device.lifecycle == Lifecycle.NOT_OWNER || !hasKeys) return reject(ResultCode.WRONG_STATE)
                when (body) {
                    is Body.Config -> {
                        val current = device.config
                        if (current == null || !rules.isTightening(current, body.config)) loosens()
                        else if (rule != null && rule.tighten > 0 && partnersApproved >= rule.tighten) {
                            // Partners the rule lets tighten without the owner.
                            needOwner = false
                        }
                    }
                    // The owner's key alone, at once: no delay and no partners
                    // (docs/src/dev/decisions.md, "App updates apply at once (2026-12-19)").
                    // The APK must still be this app, signed like it and not
                    // older (step 10), so only a genuine later release gets
                    // in. Releases up to 1.0.0-rc1 made it wait.
                    is Body.Update -> {}
                    is Body.KeyAdd -> {
                        if (body.publicKey in device.ownerKeys || body.publicKey in device.partnerKeys) {
                            return reject(ResultCode.NOT_PERMITTED)
                        }
                        if (body.role == Role.PARTNER) {
                            if (device.partnerKeys.size >= Rule.MAX_PARTNERS) return reject(ResultCode.NOT_PERMITTED)
                            // A phone secret belongs to one partner: not with a second key.
                            if (device.partnerKeys.isNotEmpty() && device.partnerPhoneSecret) return reject(ResultCode.NOT_PERMITTED)
                            if (!proved) return reject(ResultCode.INSUFFICIENT_SIGNATURES)
                            when {
                                // Another partner: as many as loosening needs,
                                // since a partner more could approve what others would not.
                                device.partnerKeys.isNotEmpty() -> loosens()
                                // A partner with only a phone secret adds their own key.
                                device.partnerMode -> {
                                    needOwner = false
                                    needPartners = 1
                                }
                                // The first partner: stricter, so the owner alone.
                                else -> {}
                            }
                        } else loosens()
                    }
                    is Body.KeyRemove -> {
                        val permitted = body.role == Role.OWNER &&
                            body.publicKey in device.ownerKeys && device.ownerKeys.size > 1
                        if (!permitted) return reject(ResultCode.NOT_PERMITTED)
                        loosens()
                    }
                    is Body.PartnerRemove -> {
                        val permitted = device.partnerMode && when (val key = body.publicKey) {
                            null -> device.partnerKeys.size <= 1
                            else -> key in device.partnerKeys
                        }
                        if (!permitted) return reject(ResultCode.NOT_PERMITTED)
                        loosens()
                    }
                    is Body.PhoneSecret -> {
                        if (body.role == Role.PARTNER) {
                            // Only the one partner's own key may set theirs:
                            // with several partners, whose would it be?
                            if (device.partnerKeys.size != 1) return reject(ResultCode.NOT_PERMITTED)
                            needOwner = false
                            needPartners = 1
                        }
                        // That person's key itself, never an approval on the
                        // phone: the phone secret is the key's PIN or password,
                        // so a phone secret must not be able to replace itself.
                        val signed = if (body.role == Role.OWNER) ownerSigned else partnerSigners.isNotEmpty()
                        if (!signed) return reject(ResultCode.INSUFFICIENT_SIGNATURES)
                    }
                    is Body.SetRule -> {
                        if (rule == null || !body.rule.fits(device.partnerCount)) return reject(ResultCode.NOT_PERMITTED)
                        // A weaker rule always waits: one moment of agreement
                        // must not switch the delay off for good.
                        if (!rule.isTighteningTo(body.rule)) loosens(ever = false)
                    }
                    Body.Exit -> loosens()
                    is Body.Enrol -> error("handled above")
                }
            }
        }
        val ownerMissing = needOwner && !ownerApproved
        val partnersMissing = (needPartners - partnersApproved).coerceAtLeast(0)
        val missing = buildSet {
            if (ownerMissing) add(Role.OWNER)
            if (partnersMissing > 0) add(Role.PARTNER)
        }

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
        // Applied at once or not, a loosening action never runs beside another.
        val armed = device.lifecycle == Lifecycle.ARMED
        if (missing.isEmpty() && loosening && armed && device.pendingAction) return reject(ResultCode.PENDING_ACTION_EXISTS)
        val delayed = loosening && armed && !atOnce

        // Step 9b: still lacking approvals, it waits; one waiting change at a time.
        if (missing.isNotEmpty() && device.waiting != null && !completing) return reject(ResultCode.APPROVAL_PENDING)

        return Verdict.Accepted(payload, delayed, envelope.trailingBytes, missing, envelope.payload, verified, completing, partnersMissing,
            atOnce = loosening && armed && atOnce,
        )
    }

    private companion object {
        const val MAX_FUTURE_MS = 24L * 60 * 60 * 1000
    }
}
