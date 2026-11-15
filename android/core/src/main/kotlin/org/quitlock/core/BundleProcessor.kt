package org.quitlock.core

/** What the phone remembers about keys, config and sequence numbers. */
data class Enrolment(
    val deviceId: Bytes? = null,
    val ownerKeys: List<Bytes> = emptyList(),
    val partnerKey: Bytes? = null,
    val lastSeq: Long = 0,
    val config: Json.Obj? = null,
    /**
     * True while the phone waits to pair a new key: from a re-pair started on
     * the phone until the next enrolment, or until the re-pair is cancelled.
     * The old keys keep working meanwhile.
     */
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

    /**
     * Whether [apk] may replace the installed app: same package, signed with
     * the same certificate, version not lower. Returns its version name, or
     * null if it may not. [apk] is untrusted bytes.
     */
    fun checkUpdate(apk: ByteArray): String?

    /** Keep [apk] durably until it is installed or discarded. Returns false on failure. */
    fun stageUpdate(apk: ByteArray): Boolean

    /**
     * Install the staged APK if its SHA-256 is still [sha256], and discard it
     * either way. The install may finish after this returns, and the app is
     * restarted when it does. Returns false if it could not be started.
     */
    fun installUpdate(sha256: Bytes): Boolean

    /** Delete a staged APK, if there is one. Called often; must be cheap when there is none. */
    fun discardUpdate()
}

/**
 * The one acceptance path, and the one place actions are applied. A session
 * and a file import both end up in [process] with the bytes they received,
 * so a bundle is treated the same however it arrived (invariant 12). A
 * re-pair started on the phone shares the same delay engine and [apply].
 */
class BundleProcessor(
    private val store: EnrolmentStore,
    private val lifecycle: () -> Lifecycle,
    private val nowMs: () -> Long,
    private val engine: DelayEngine,
    private val effects: Effects,
    private val verifier: Verifier = Verifier(),
    private val log: EventSink = EventSink.NONE,
) {
    private fun tier(enrolment: Enrolment): DelayTier =
        (enrolment.config?.let(Config::parse) ?: Config.DEFAULT).delayTier

    /** How a bundle arrived, for the event log. */
    enum class Via(val wire: String) { SESSION("session"), FILE("file") }

    /**
     * [received] is everything that arrived: the envelope, and for an update
     * in a file, the APK after it. A session passes the APK separately in [apk].
     * Every bundle offered is written to the event log with its result.
     */
    @Synchronized
    fun process(received: ByteArray, apk: ByteArray? = null, via: Via = Via.FILE): BundleResult {
        // What the bundle caused is logged after the bundle itself.
        val caused = mutableListOf<Pair<String, Map<String, Json>>>()
        buffer = caused
        val result = try {
            accept(received, apk)
        } finally {
            buffer = null
        }
        val fields = linkedMapOf<String, Json>(
            "type" to Json.Str(typeOf(received)),
            "via" to Json.Str(via.wire),
            "code" to Json.Str(result.code.wire),
        )
        if (result.code == ResultCode.OK) fields["effect"] = Json.Str(if (result.delayed) "delayed" else "immediate")
        log.record("bundle", fields)
        caused.forEach { (kind, data) -> log.record(kind, data) }
        return result
    }

    private var buffer: MutableList<Pair<String, Map<String, Json>>>? = null

    private fun emit(kind: String, data: Map<String, Json>) {
        buffer?.add(kind to data) ?: log.record(kind, data)
    }

    /** The bundle's type as it claims, for the log only; nothing is trusted from it. */
    private fun typeOf(received: ByteArray): String {
        val envelope = Envelope.decode(received) ?: return "unreadable"
        val root = CanonicalJson.parse(envelope.payload) as? Json.Obj ?: return "unreadable"
        val type = (root["type"] as? Json.Str)?.value ?: return "unreadable"
        return type.takeIf { it.length <= 32 && it.all { c -> c in 'a'..'z' || c == '_' } } ?: "unknown"
    }

    private fun accept(received: ByteArray, apk: ByteArray?): BundleResult {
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
                // First enrolment, or a re-pair. The device ID is adopted the
                // first time and kept after that. A re-pair while armed carries
                // the config in force or a tighter one (the verifier checks).
                store.save(
                    Enrolment(
                        deviceId = accepted.payload.deviceId,
                        ownerKeys = body.ownerKeys,
                        partnerKey = body.partnerKey,
                        lastSeq = seq,
                        config = body.config,
                    )
                )
                logKeys(if (enrolment.ownerKeys.isEmpty()) "enrolment" else "re_pair")
                if (body.config != enrolment.config) logConfig(body.config)
                effects.enforce()
                return BundleResult(ResultCode.OK)
            }
            is Body.Config -> PendingKind.CONFIG to Json.Obj(mapOf("config" to body.config))
            is Body.KeyAdd -> PendingKind.KEY_ADD to keyData(body.publicKey, body.role)
            is Body.KeyRemove -> PendingKind.KEY_REMOVE to keyData(body.publicKey, body.role)
            Body.Exit -> PendingKind.EXIT to Json.Obj(emptyMap())
            is Body.Update -> return update(body, accepted, received, apk, enrolment)
        }

        if (accepted.delayed) {
            // The delay is the tier in force now; a later tier change does not move it.
            val pending = engine.start(kind, data, tier(enrolment).millis)
                ?: return BundleResult(ResultCode.PENDING_ACTION_EXISTS)
            store.save(enrolment.copy(lastSeq = seq))
            logStarted(pending)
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
     * Step 10 (protocol/SPEC.md section 5): the APK itself, then stage it and
     * install now or when the delay has passed. Nothing is consumed unless
     * the APK passes.
     */
    private fun update(
        body: Body.Update,
        accepted: Verdict.Accepted,
        received: ByteArray,
        sessionApk: ByteArray?,
        enrolment: Enrolment,
    ): BundleResult {
        // A session sends the APK in its own frames, a file carries it after the envelope.
        if (sessionApk != null && accepted.trailingBytes != 0) return BundleResult(ResultCode.MALFORMED)
        val apk = sessionApk ?: received.copyOfRange(received.size - accepted.trailingBytes, received.size)
        if (apk.size.toLong() != body.apkSize || sha256(apk) != body.apkSha256) {
            return BundleResult(ResultCode.APK_MISMATCH)
        }
        val version = effects.checkUpdate(apk) ?: return BundleResult(ResultCode.APK_REJECTED)
        if (!effects.stageUpdate(apk)) return BundleResult(ResultCode.APK_REJECTED)
        val data = Json.Obj(
            mapOf(
                "apk_sha256" to Json.Str(body.apkSha256.toHex()),
                "apk_size" to Json.Num(body.apkSize),
                "version" to Json.Str(version),
            )
        )
        val seq = accepted.payload.seq
        if (accepted.delayed) {
            val pending = engine.start(PendingKind.UPDATE, data, tier(enrolment).millis)
            if (pending == null) {
                effects.discardUpdate()
                return BundleResult(ResultCode.PENDING_ACTION_EXISTS)
            }
            store.save(enrolment.copy(lastSeq = seq))
            logStarted(pending)
            return BundleResult(ResultCode.OK, delayed = true, deadlineMs = engine.deadlineMs(pending))
        }
        store.save(enrolment.copy(lastSeq = seq))
        emit("update", mapOf("version" to Json.Str(version), "step" to Json.Str("installing")))
        if (!effects.installUpdate(body.apkSha256)) return BundleResult(ResultCode.APK_REJECTED)
        return BundleResult(ResultCode.OK)
    }

    /**
     * Apply the pending action if its delay has passed. Call it on app open,
     * at boot and on a timer. Returns the action applied, or null.
     */
    @Synchronized
    fun runDue(): Pending? {
        val current = engine.current()
        // A staged APK lives only as long as its pending update; a cancel leaves it behind.
        if (current?.kind != PendingKind.UPDATE) effects.discardUpdate()
        val due = current?.takeIf { it.countdown.done } ?: return null
        emit("pending_done", mapOf("kind" to Json.Str(due.kind.wire)))
        if (due.kind == PendingKind.UPDATE) {
            // Forgotten before installing: installing restarts the app, and a
            // pending update that survived that would install again and again.
            // If the install fails, the update is dropped; that is the safe side.
            engine.complete(due)
            apply(due.kind, due.data)
            return due
        }
        apply(due.kind, due.data)
        engine.complete(due)
        return due
    }

    /** Cancel the pending action, from the phone: instant, no key. Returns whether there was one. */
    @Synchronized
    fun cancelPending(): Boolean {
        val current = engine.current() ?: return false
        if (!engine.cancel()) return false
        emit("pending_cancel", mapOf("kind" to Json.Str(current.kind.wire)))
        return true
    }

    /**
     * Pair a new key, started on the phone: after this the phone accepts one
     * enrolment, which replaces every key. In solo mode (and with no keys)
     * that is immediate, since a new key can do nothing a lost one could not:
     * every loosening change it signs still waits out the delay. In partner
     * mode it would let the owner drop the partner at once, so there it waits
     * [DelayEngine.partnerRePairDelayMs] as a pending action.
     */
    @Synchronized
    fun requestRePair(): RePair {
        val enrolment = store.load()
        if (enrolment.awaitingReEnrolment) return RePair.Ready
        if (enrolment.partnerKey == null || lifecycle() != Lifecycle.ARMED) {
            store.save(enrolment.copy(awaitingReEnrolment = true))
            emit("re_pair", mapOf("step" to Json.Str("ready")))
            return RePair.Ready
        }
        val pending = engine.start(PendingKind.KEY_REPLACEMENT, Json.Obj(emptyMap()), DelayEngine.partnerRePairDelayMs(tier(enrolment)))
            ?: return RePair.Busy
        logStarted(pending)
        return RePair.Waiting(pending)
    }

    /** Stop waiting for a new key. The current keys stay as they are. */
    @Synchronized
    fun cancelRePair() {
        val enrolment = store.load()
        if (!enrolment.awaitingReEnrolment) return
        store.save(enrolment.copy(awaitingReEnrolment = false))
        emit("re_pair", mapOf("step" to Json.Str("cancelled")))
    }

    private fun logStarted(pending: Pending) = emit(
        "pending_start",
        mapOf("kind" to Json.Str(pending.kind.wire), "delay_ms" to Json.Num(pending.totalMs)),
    )

    /** The keys now enrolled, by key ID (not secret, and not personal). */
    private fun logKeys(reason: String) {
        val enrolment = store.load()
        val fields = linkedMapOf<String, Json>(
            "reason" to Json.Str(reason),
            "owner_key_ids" to Json.Arr(enrolment.ownerKeys.map { Json.Str(keyId(it).toHex()) }),
        )
        enrolment.partnerKey?.let { fields["partner_key_id"] = Json.Str(keyId(it).toHex()) }
        emit("keys", fields)
    }

    /** The whole config now in force, so the log shows exactly what changed and when. */
    private fun logConfig(config: Json.Obj) = emit("config", mapOf("config" to config))

    private fun keyData(key: Bytes, role: Role) =
        Json.Obj(mapOf("public_key" to Json.Str(key.toHex()), "role" to Json.Str(role.wire)))

    /** Carry out an action, now. Every branch is safe to repeat. */
    private fun apply(kind: PendingKind, data: Json.Obj): Boolean {
        val enrolment = store.load()
        fun key() = Bytes.fromHex((data["public_key"] as Json.Str).value, 32)!!
        fun role() = (data["role"] as Json.Str).value
        when (kind) {
            PendingKind.CONFIG -> {
                val config = data["config"] as Json.Obj
                store.save(enrolment.copy(config = config))
                val enforced = effects.enforce()
                if (enforced) logConfig(config)
                return enforced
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
            PendingKind.EXIT -> effects.exit()
            // Policies stay enforced and the keys stay until the new enrolment replaces them.
            PendingKind.KEY_REPLACEMENT -> {
                store.save(enrolment.copy(awaitingReEnrolment = true))
                emit("re_pair", mapOf("step" to Json.Str("ready")))
            }
            PendingKind.UPDATE -> {
                emit("update", mapOf("version" to (data["version"] ?: Json.Str("?")), "step" to Json.Str("installing")))
                return effects.installUpdate(Bytes.fromHex((data["apk_sha256"] as Json.Str).value, 32)!!)
            }
        }
        if (kind == PendingKind.KEY_ADD || kind == PendingKind.KEY_REMOVE) logKeys(kind.wire)
        return true
    }
}

/** What [BundleProcessor.requestRePair] did. */
sealed interface RePair {
    /** The phone now accepts one enrolment. */
    data object Ready : RePair

    /** Partner mode: the re-pair is counting down. */
    data class Waiting(val pending: Pending) : RePair

    /** Another action is already counting down. */
    data object Busy : RePair
}
