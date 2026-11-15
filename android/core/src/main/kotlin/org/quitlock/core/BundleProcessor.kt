package org.quitlock.core

/** What the phone remembers about keys, config and sequence numbers. */
data class Enrolment(
    val deviceId: Bytes? = null,
    val ownerKeys: List<Bytes> = emptyList(),
    val partnerKey: Bytes? = null,
    val lastSeq: Long = 0,
    val config: Json.Obj? = null,
    /** True after a completed keyless key replacement, until the next enrolment. */
    val awaitingReEnrolment: Boolean = false,
) {
    /** An owner key and a config are what the Arm button needs (spec section 4). */
    val complete: Boolean get() = ownerKeys.isNotEmpty() && config != null
    val mode: String get() = when {
        ownerKeys.isEmpty() -> "none"
        partnerKey != null -> "partner"
        else -> "solo"
    }
}

/** Durable storage for [Enrolment]. [save] must be atomic. */
interface EnrolmentStore {
    fun load(): Enrolment
    fun save(enrolment: Enrolment)
}

/** What applying an action needs from the device. */
interface Effects {
    /**
     * Make the stored config take effect now. Returns false if it could not
     * be enforced.
     */
    fun enforce(): Boolean

    /** Disarm and tear down: the end of QuitLock on this phone. */
    fun exit()
}

/**
 * The one acceptance path, and the one place actions are applied. A session
 * and a file import both end up in [process] with the bytes they received,
 * so a bundle is treated the same however it arrived (invariant 12). Actions
 * started on the phone (keyless exit, key replacement) share the same delay
 * engine and the same [apply].
 */
class BundleProcessor(
    private val store: EnrolmentStore,
    private val lifecycle: () -> Lifecycle,
    private val nowMs: () -> Long,
    private val engine: DelayEngine,
    private val effects: Effects,
    private val verifier: Verifier = Verifier(),
) {
    private fun tier(enrolment: Enrolment): DelayTier =
        (enrolment.config?.let(Config::parse) ?: Config.DEFAULT).delayTier

    /**
     * [received] is everything that arrived: the envelope, and for an update
     * in a file, the APK after it. A session passes the APK separately in [apk].
     */
    @Synchronized
    fun process(received: ByteArray, apk: ByteArray? = null): BundleResult {
        val enrolment = store.load()
        val state = DeviceState(
            lifecycle = lifecycle(),
            deviceId = enrolment.deviceId,
            ownerKeys = enrolment.ownerKeys,
            partnerKey = enrolment.partnerKey,
            lastSeq = enrolment.lastSeq,
            pendingAction = engine.current() != null,
            config = enrolment.config,
            awaitingReEnrolment = enrolment.awaitingReEnrolment,
        )
        val accepted = when (val verdict = verifier.check(received, state, nowMs())) {
            is Verdict.Rejected -> return BundleResult(verdict.code)
            is Verdict.Accepted -> verdict
        }
        val seq = accepted.payload.seq

        val (kind, data) = when (val body = accepted.payload.body) {
            is Body.Enrol -> {
                // First enrolment, or the one that follows a key replacement.
                // The device ID is adopted the first time and kept after that.
                store.save(
                    Enrolment(
                        deviceId = accepted.payload.deviceId,
                        ownerKeys = body.ownerKeys,
                        partnerKey = body.partnerKey,
                        lastSeq = seq,
                        config = body.config,
                    )
                )
                effects.enforce()
                return BundleResult(ResultCode.OK)
            }
            is Body.Config -> PendingKind.CONFIG to Json.Obj(mapOf("config" to body.config))
            is Body.KeyAdd -> PendingKind.KEY_ADD to keyData(body.publicKey, body.role)
            is Body.KeyRemove -> PendingKind.KEY_REMOVE to keyData(body.publicKey, body.role)
            Body.Exit -> PendingKind.EXIT to Json.Obj(emptyMap())
            // Installing an update is built in milestone 9. Until then it is
            // refused outright rather than accepted and ignored.
            is Body.Update -> return BundleResult(ResultCode.NOT_IMPLEMENTED)
        }

        if (accepted.delayed) {
            // The delay is the tier in force now; a later tier change does not move it.
            val pending = engine.start(kind, data, tier(enrolment).millis)
                ?: return BundleResult(ResultCode.PENDING_ACTION_EXISTS)
            store.save(enrolment.copy(lastSeq = seq))
            return BundleResult(ResultCode.OK, delayed = true, deadlineMs = engine.deadlineMs(pending))
        }

        store.save(enrolment.copy(lastSeq = seq))
        if (!apply(kind, data)) {
            // An immediate config change that could not be enforced: put the
            // old config back. The sequence number stays consumed, so the
            // same bundle cannot be replayed later at a better moment.
            store.save(enrolment.copy(lastSeq = seq))
            effects.enforce()
            return BundleResult(ResultCode.INVALID_CONFIG)
        }
        return BundleResult(ResultCode.OK)
    }

    /**
     * Apply the pending action if its delay has passed. Call it on app open,
     * at boot and on a timer. Returns the action applied, or null.
     */
    @Synchronized
    fun runDue(): Pending? {
        val due = engine.due() ?: return null
        apply(due.kind, due.data)
        engine.complete(due)
        return due
    }

    /** Keyless exit, started on the phone. Returns null if another action is pending. */
    @Synchronized
    fun requestKeylessExit(): Pending? = startKeyless(PendingKind.KEYLESS_EXIT)

    /** Keyless replacement of all keys, started on the phone. */
    @Synchronized
    fun requestKeyReplacement(): Pending? = startKeyless(PendingKind.KEY_REPLACEMENT)

    private fun startKeyless(kind: PendingKind): Pending? {
        val enrolment = store.load()
        val delay = DelayEngine.keylessDelayMs(tier(enrolment), partnerMode = enrolment.partnerKey != null)
        return engine.start(kind, Json.Obj(emptyMap()), delay)
    }

    private fun keyData(key: Bytes, role: Role) =
        Json.Obj(mapOf("public_key" to Json.Str(key.toHex()), "role" to Json.Str(role.wire)))

    /** Carry out an action, now. Every branch is safe to repeat. */
    private fun apply(kind: PendingKind, data: Json.Obj): Boolean {
        val enrolment = store.load()
        fun key() = Bytes.fromHex((data["public_key"] as Json.Str).value, 32)!!
        fun role() = (data["role"] as Json.Str).value
        when (kind) {
            PendingKind.CONFIG -> {
                store.save(enrolment.copy(config = data["config"] as Json.Obj))
                return effects.enforce()
            }
            PendingKind.KEY_ADD -> store.save(
                if (role() == Role.PARTNER.wire) enrolment.copy(partnerKey = key())
                else enrolment.copy(ownerKeys = (enrolment.ownerKeys + key()).distinct())
            )
            PendingKind.KEY_REMOVE -> store.save(
                if (role() == Role.PARTNER.wire) {
                    if (enrolment.partnerKey == key()) enrolment.copy(partnerKey = null) else enrolment
                } else {
                    // Never the last owner key, whatever happened since the bundle was accepted.
                    val left = enrolment.ownerKeys - key()
                    if (left.isEmpty()) enrolment else enrolment.copy(ownerKeys = left)
                }
            )
            PendingKind.EXIT, PendingKind.KEYLESS_EXIT -> effects.exit()
            // Policies stay enforced; only the keys go, and one enrolment is allowed.
            PendingKind.KEY_REPLACEMENT -> store.save(
                enrolment.copy(ownerKeys = emptyList(), partnerKey = null, awaitingReEnrolment = true)
            )
        }
        return true
    }
}
