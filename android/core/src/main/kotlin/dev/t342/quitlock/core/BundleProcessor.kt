package dev.t342.quitlock.core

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
    val ownerSecret: PhoneSecret? = null,
    val partnerSecret: PhoneSecret? = null,
    /** The change waiting for approvals (docs/src/protocol/verification.md, "Waiting changes"). */
    val waiting: Waiting? = null,
    /** While running, the phone is ready for a partner key (docs/src/design/authorisation.md). */
    val partnerReady: Countdown? = null,
    /** Per role: while running, a new phone secret may be set without the old one (`phone_secret_allow`). */
    val secretAllow: Map<Role, Countdown> = emptyMap(),
    val lockouts: Map<Role, Lockout> = emptyMap(),
    /**
     * True when the stored state could not be read in full and was salvaged
     * ([StoredEnrolment]). Until the next enrolment, the strictest reading
     * applies: a partner is assumed, so nothing loosening completes and a
     * re-pair waits as in partner mode.
     */
    val damaged: Boolean = false,
) {
    fun secretOf(role: Role): PhoneSecret? = if (role == Role.OWNER) ownerSecret else partnerSecret
    fun withSecret(role: Role, secret: PhoneSecret?): Enrolment =
        if (role == Role.OWNER) copy(ownerSecret = secret) else copy(partnerSecret = secret)

    /** A partner exists while there is a partner key, a partner phone secret, or both. */
    val hasPartner: Boolean get() = partnerKey != null || partnerSecret != null

    /** An owner key and a config are what the Arm button needs (docs/src/design/lifecycle.md). */
    val complete: Boolean get() = ownerKeys.isNotEmpty() && config != null
    val mode: String get() = when {
        ownerKeys.isEmpty() -> "none"
        hasPartner -> "partner"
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
     * Keys and a config were just enrolled. The owner chose to set the phone
     * up, so a removal left unfinished must not go on and wipe it.
     */
    fun enrolled() {}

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
 * re-pair started on the phone shares the same delay engine and [apply], and
 * an approval given on the phone completes a waiting change through the same
 * checks a bundle gets.
 */
class BundleProcessor(
    private val store: EnrolmentStore,
    private val lifecycle: () -> Lifecycle,
    private val nowMs: () -> Long,
    private val engine: DelayEngine,
    private val effects: Effects,
    private val verifier: Verifier = Verifier(),
    private val log: EventSink = EventSink.NONE,
    /** For the short windows (ready for a partner, a secret allowed, a lockout). */
    private val clock: Clock,
    private val hasher: SecretHasher = SecretHasher(),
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
        lateinit var result: BundleResult
        val caused = buffered { result = accept(received, apk) }
        val fields = linkedMapOf<String, Json>(
            "type" to Json.Str(typeOf(received)),
            "via" to Json.Str(via.wire),
            "code" to Json.Str(result.code.wire),
        )
        if (result.code == ResultCode.OK) fields["effect"] = Json.Str(result.effect)
        log.record("bundle", fields)
        caused.forEach { (kind, data) -> log.record(kind, data) }
        return result
    }

    /** Runs [block] with the entries it emits held back, and returns them. */
    private fun buffered(block: () -> Unit): List<Pair<String, Map<String, Json>>> {
        val caused = mutableListOf<Pair<String, Map<String, Json>>>()
        buffer = caused
        try {
            block()
        } finally {
            buffer = null
        }
        return caused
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

    private fun running(countdown: Countdown?): Boolean = countdown != null && !countdown.advancedTo(clock).done

    private fun stateOf(enrolment: Enrolment) = DeviceState(
        lifecycle = lifecycle(),
        deviceId = enrolment.deviceId,
        ownerKeys = enrolment.ownerKeys,
        partnerKey = enrolment.partnerKey,
        lastSeq = enrolment.lastSeq,
        pendingAction = engine.current() != null,
        config = enrolment.config,
        awaitingReEnrolment = enrolment.awaitingReEnrolment,
        ownerPhoneSecret = enrolment.ownerSecret != null,
        partnerPhoneSecret = enrolment.partnerSecret != null,
        partnerReady = running(enrolment.partnerReady),
        waiting = enrolment.waiting,
        damaged = enrolment.damaged,
    )

    /** Results that end a waiting change for good; others leave it waiting. */
    private val dropping = setOf(
        ResultCode.EXPIRED, ResultCode.CONFIG_CHANGED, ResultCode.INVALID_CONFIG,
        ResultCode.NOT_PERMITTED, ResultCode.WRONG_STATE, ResultCode.WRONG_DEVICE,
        ResultCode.APK_MISMATCH, ResultCode.APK_REJECTED,
    )

    private fun samePayload(received: ByteArray, waiting: Waiting?): Boolean {
        if (waiting == null) return false
        val a = Envelope.decode(received) ?: return false
        val b = Envelope.decode(waiting.envelope.toByteArray()) ?: return false
        return a.payload.contentEquals(b.payload)
    }

    private fun accept(received: ByteArray, apk: ByteArray?): BundleResult {
        val enrolment = store.load()
        val accepted = when (val verdict = verifier.check(received, stateOf(enrolment), nowMs())) {
            is Verdict.Rejected -> {
                if (verdict.code in dropping && samePayload(received, enrolment.waiting)) dropWaiting(verdict.code)
                return BundleResult(verdict.code)
            }
            is Verdict.Accepted -> verdict
        }
        if (accepted.waits) return wait(accepted, received, apk, enrolment)
        // Complete. If it was waiting, it waits no more; and nothing it
        // consumed before, because a waiting change consumes nothing.
        val base = if (accepted.completing) {
            val type = Json.Str(typeName(accepted.payload.body))
            // A signature that arrived with this bundle approved it too.
            val had = signatureRoles(enrolment.waiting!!.envelope.toByteArray(), enrolment)
            val now = signatureRoles(Envelope.encode(accepted.payloadBytes, accepted.signatures), enrolment)
            for (role in now - had) {
                emit("waiting", mapOf("step" to Json.Str("approved"), "type" to type, "role" to Json.Str(role.wire), "via" to Json.Str("signature")))
            }
            emit("waiting", mapOf("step" to Json.Str("completed"), "type" to type))
            enrolment.copy(waiting = null)
        } else enrolment
        val seq = maxOf(base.lastSeq, accepted.payload.seq)

        val (kind, data) = when (val body = accepted.payload.body) {
            is Body.Enrol -> {
                // First enrolment, or a re-pair. The device ID is adopted the
                // first time and kept after that. A re-pair while armed carries
                // the config in force or a tighter one (the verifier checks).
                // Everything else starts clean: both phone secrets, any waiting change.
                if (base.waiting != null) emit("waiting", mapOf("step" to Json.Str("dropped"), "code" to Json.Str("re_pair")))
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
                effects.enrolled()
                effects.enforce()
                return BundleResult(ResultCode.OK)
            }
            is Body.Config -> PendingKind.CONFIG to Json.Obj(mapOf("config" to body.config))
            is Body.KeyAdd -> PendingKind.KEY_ADD to keyData(body.publicKey, body.role)
            is Body.KeyRemove -> PendingKind.KEY_REMOVE to keyData(body.publicKey, body.role)
            Body.PartnerRemove -> PendingKind.PARTNER_REMOVE to Json.Obj(emptyMap())
            Body.Exit -> PendingKind.EXIT to Json.Obj(emptyMap())
            is Body.PhoneSecretAllow -> {
                store.save(base.copy(lastSeq = seq))
                allowSecret(body.role)
                return BundleResult(ResultCode.OK)
            }
            is Body.Update -> return update(body, accepted, received, apk, base, seq, enrolment.waiting?.updateVersion)
        }

        if (accepted.delayed) {
            // The delay is the tier in force now; a later tier change does not move it.
            val pending = engine.start(kind, data, tier(base).millis)
                ?: return BundleResult(ResultCode.PENDING_ACTION_EXISTS)
            store.save(base.copy(lastSeq = seq))
            logStarted(pending)
            return BundleResult(ResultCode.OK, delayed = true, deadlineMs = engine.deadlineMs(pending))
        }

        store.save(base.copy(lastSeq = seq))
        if (!apply(kind, data)) {
            // An immediate config change that could not be enforced: put the
            // old config back. The sequence number stays consumed, so the
            // same bundle cannot be replayed later at a better moment.
            store.save(base.copy(lastSeq = seq))
            effects.enforce()
            return BundleResult(ResultCode.INVALID_CONFIG)
        }
        return BundleResult(ResultCode.OK)
    }

    /**
     * A bundle that passed everything but still lacks approvals: keep it as
     * the waiting change, or add its signatures to the one already waiting.
     * An update's APK is checked (step 10) and staged the first time.
     */
    private fun wait(accepted: Verdict.Accepted, received: ByteArray, sessionApk: ByteArray?, enrolment: Enrolment): BundleResult {
        val body = accepted.payload.body
        val before = enrolment.waiting
        var version = before?.updateVersion
        if (body is Body.Update && !accepted.completing) {
            // There is one staged APK at a time; it belongs to an update already counting down.
            if (engine.current()?.kind == PendingKind.UPDATE) return BundleResult(ResultCode.PENDING_ACTION_EXISTS)
            val code = checkAndStage(body, accepted, received, sessionApk)
            if (code != null) return BundleResult(code)
            version = stagedVersion
        }
        val envelope = Bytes(Envelope.encode(accepted.payloadBytes, accepted.signatures))
        val phone = if (accepted.completing) before!!.phoneApprovals else emptyMap()
        store.save(enrolment.copy(waiting = Waiting(envelope, phone, version)))
        val type = Json.Str(typeName(body))
        if (!accepted.completing) {
            emit("waiting", mapOf("step" to Json.Str("started"), "type" to type))
        }
        val had = before?.let { signatureRoles(it.envelope.toByteArray(), enrolment) }.orEmpty()
        for (role in signatureRoles(envelope.toByteArray(), enrolment) - had) {
            emit("waiting", mapOf("step" to Json.Str("approved"), "type" to type, "role" to Json.Str(role.wire), "via" to Json.Str("signature")))
        }
        return BundleResult(ResultCode.OK, waiting = true, needs = accepted.missing)
    }

    /** The roles of the enrolled keys that signed [envelope]. Its signatures were verified when stored. */
    private fun signatureRoles(envelope: ByteArray, enrolment: Enrolment): Set<Role> {
        val ids = Envelope.decode(envelope)?.signatures?.map { it.keyId }?.toSet().orEmpty()
        val roles = HashSet<Role>()
        if (enrolment.ownerKeys.any { keyId(it) in ids }) roles += Role.OWNER
        if (enrolment.partnerKey?.let { keyId(it) in ids } == true) roles += Role.PARTNER
        return roles
    }

    private fun dropWaiting(code: ResultCode) {
        val enrolment = store.load()
        val waiting = enrolment.waiting ?: return
        store.save(enrolment.copy(waiting = null))
        emit("waiting", mapOf("step" to Json.Str("dropped"), "type" to Json.Str(typeOfWaiting(waiting)), "code" to Json.Str(code.wire)))
    }

    private fun typeOfWaiting(waiting: Waiting): String = typeOf(waiting.envelope.toByteArray())

    private fun typeName(body: Body): String = body.wireType

    /** Step 10 for an update: the APK itself, then stage it. Null when it passed. */
    private fun checkAndStage(body: Body.Update, accepted: Verdict.Accepted, received: ByteArray, sessionApk: ByteArray?): ResultCode? {
        // A session sends the APK in its own frames, a file carries it after the envelope.
        if (sessionApk != null && accepted.trailingBytes != 0) return ResultCode.MALFORMED
        val apk = sessionApk ?: received.copyOfRange(received.size - accepted.trailingBytes, received.size)
        if (apk.size.toLong() != body.apkSize || sha256(apk) != body.apkSha256) return ResultCode.APK_MISMATCH
        stagedVersion = effects.checkUpdate(apk) ?: return ResultCode.APK_REJECTED
        if (!effects.stageUpdate(apk)) return ResultCode.APK_REJECTED
        return null
    }

    /** The version of the APK [checkAndStage] last staged. */
    private var stagedVersion: String? = null

    /**
     * Step 10 (docs/src/protocol/verification.md, "Acceptance"): the APK itself, then stage it and
     * install now or when the delay has passed. Nothing is consumed unless
     * the APK passes. A waiting update that completes may come without its
     * APK: the one staged when it arrived is used, and its hash is checked
     * again when it is installed.
     */
    private fun update(
        body: Body.Update,
        accepted: Verdict.Accepted,
        received: ByteArray,
        sessionApk: ByteArray?,
        base: Enrolment,
        seq: Long,
        waitingVersion: String?,
    ): BundleResult {
        val hasApk = sessionApk != null || accepted.trailingBytes != 0
        val version = if (!accepted.completing || hasApk) {
            checkAndStage(body, accepted, received, sessionApk)?.let { return BundleResult(it) }
            stagedVersion ?: "?"
        } else {
            waitingVersion ?: "?"
        }
        val data = Json.Obj(
            mapOf(
                "apk_sha256" to Json.Str(body.apkSha256.toHex()),
                "apk_size" to Json.Num(body.apkSize),
                "version" to Json.Str(version),
            )
        )
        if (accepted.delayed) {
            val pending = engine.start(PendingKind.UPDATE, data, tier(base).millis)
            if (pending == null) {
                if (!accepted.completing) effects.discardUpdate()
                return BundleResult(ResultCode.PENDING_ACTION_EXISTS)
            }
            store.save(base.copy(lastSeq = seq))
            logStarted(pending)
            return BundleResult(ResultCode.OK, delayed = true, deadlineMs = engine.deadlineMs(pending))
        }
        store.save(base.copy(lastSeq = seq))
        emit("update", mapOf("version" to Json.Str(version), "step" to Json.Str("installing")))
        if (!effects.installUpdate(body.apkSha256)) return BundleResult(ResultCode.APK_REJECTED)
        return BundleResult(ResultCode.OK)
    }

    /**
     * Apply the pending action if its delay has passed, and let short windows
     * and an expired waiting change lapse. Call it on app open, at boot and on
     * a timer. Returns the action applied, or null.
     */
    @Synchronized
    fun runDue(): Pending? {
        expireWindows()
        val current = engine.current()
        // A staged APK lives only as long as its pending or waiting update; a cancel leaves it behind.
        if (current?.kind != PendingKind.UPDATE && typeOfWaitingOrNull() != "update") effects.discardUpdate()
        val due = current?.takeIf { it.countdown.done } ?: return null.also { finishWaiting() }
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
        finishWaiting()
        return due
    }

    /**
     * A waiting change with every approval, held back only by a countdown
     * that has since ended or been cancelled: accept it now.
     */
    private fun finishWaiting() {
        if (engine.current() != null) return
        val info = waitingInfo() ?: return
        if (info.needs.isNotEmpty() || info.blockedBy != null) return
        accept(info.envelope, null)
    }

    private fun typeOfWaitingOrNull(): String? = store.load().waiting?.let(::typeOfWaiting)

    private fun expireWindows() {
        var enrolment = store.load()
        val waiting = enrolment.waiting
        if (waiting != null) {
            val expires = Envelope.decode(waiting.envelope.toByteArray())
                ?.let { Payload.parse(it.payload) as? Payload.Companion.Parsed.Ok }?.payload?.expires
            if (expires == null || nowMs() >= expires) {
                enrolment = enrolment.copy(waiting = null)
                store.save(enrolment)
                emit("waiting", mapOf("step" to Json.Str("expired"), "type" to Json.Str(typeOfWaiting(waiting))))
            }
        }
        if (enrolment.partnerReady != null && !running(enrolment.partnerReady)) {
            enrolment = enrolment.copy(partnerReady = null)
            store.save(enrolment)
            emit("partner_ready", mapOf("step" to Json.Str("expired")))
        }
        val allow = enrolment.secretAllow.filterValues(::running)
        if (allow != enrolment.secretAllow) store.save(enrolment.copy(secretAllow = allow))
    }

    /** Cancel the pending action, from the phone: instant, no key. Returns whether there was one. */
    @Synchronized
    fun cancelPending(): Boolean {
        val current = engine.current() ?: return false
        if (!engine.cancel()) return false
        emit("pending_cancel", mapOf("kind" to Json.Str(current.kind.wire)))
        return true
    }

    /** Cancel the waiting change, from the phone: instant, nothing needed. */
    @Synchronized
    fun cancelWaiting(): Boolean {
        val enrolment = store.load()
        val waiting = enrolment.waiting ?: return false
        store.save(enrolment.copy(waiting = null))
        emit("waiting", mapOf("step" to Json.Str("cancelled"), "type" to Json.Str(typeOfWaiting(waiting))))
        if (typeOfWaiting(waiting) == "update" && engine.current()?.kind != PendingKind.UPDATE) effects.discardUpdate()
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
        // Damaged state cannot say whether there is a partner: assume one.
        if ((!enrolment.hasPartner && !enrolment.damaged) || lifecycle() != Lifecycle.ARMED) {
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

    // --- People: phone secrets, approvals on the phone, adding a partner ---

    /**
     * Check [secret] against [role]'s phone secret, counting wrong tries
     * (docs/src/design/authorisation.md). Slow on purpose: call it off the main thread.
     */
    @Synchronized
    fun checkSecret(role: Role, secret: String): SecretCheck {
        val enrolment = store.load()
        val stored = enrolment.secretOf(role) ?: return SecretCheck.NotSet
        if (stored.kind == SecretKind.SCREEN_LOCK) return SecretCheck.NotSet
        val lockout = enrolment.lockouts[role] ?: Lockout()
        val wait = lockout.wait?.advancedTo(clock)
        if (wait != null && !wait.done) {
            // Save the checkpoint, so a clock change before the next try earns nothing.
            store.save(enrolment.copy(lockouts = enrolment.lockouts + (role to lockout.copy(wait = wait))))
            return SecretCheck.Locked(wait.remainingMs)
        }
        if (hasher.matches(stored, secret)) {
            if (lockout.failures != 0) store.save(enrolment.copy(lockouts = enrolment.lockouts - role))
            return SecretCheck.Right
        }
        val failures = lockout.failures + 1
        val waitMs = SecretRules.waitAfter(failures)
        val next = Lockout(failures, if (waitMs > 0) Countdown.starting(waitMs, clock) else null)
        store.save(enrolment.copy(lockouts = enrolment.lockouts + (role to next)))
        emit(
            "phone_secret_wrong",
            mapOf("role" to Json.Str(role.wire), "failures" to Json.Num(failures.toLong()), "wait_ms" to Json.Num(waitMs)),
        )
        return SecretCheck.Wrong(waitMs)
    }

    /** What proves a person is there, on the phone. */
    sealed interface Proof {
        /** A PIN or password, checked here. */
        data class Secret(val secret: String) : Proof

        /** The owner's screen lock, already confirmed by Android. */
        data object ScreenLock : Proof

        /** A tap: accepted only to confirm a new partner key while ready for one (5.1). */
        data object Tap : Proof
    }

    /** Check [proof] for [role]; null when it holds. */
    private fun prove(role: Role, proof: Proof): SecretCheck? {
        val stored = store.load().secretOf(role)
        return when (proof) {
            is Proof.Secret -> checkSecret(role, proof.secret).takeIf { it != SecretCheck.Right }
            Proof.ScreenLock -> if (role == Role.OWNER && stored?.kind == SecretKind.SCREEN_LOCK) null else SecretCheck.NotSet
            Proof.Tap -> SecretCheck.NotSet
        }
    }

    /** What the waiting change is, who approved it and who still has to, or null. */
    @Synchronized
    fun waitingInfo(): WaitingInfo? {
        val enrolment = store.load()
        val waiting = enrolment.waiting ?: return null
        val bytes = waiting.envelope.toByteArray()
        val payload = Envelope.decode(bytes)
            ?.let { Payload.parse(it.payload) as? Payload.Companion.Parsed.Ok }?.payload ?: return null
        val approved = signatureRoles(bytes, enrolment) + waiting.phoneApprovals.keys
        val verdict = verifier.check(bytes, stateOf(enrolment), nowMs())
        val needs = (verdict as? Verdict.Accepted)?.missing.orEmpty()
        val blocked = (verdict as? Verdict.Rejected)?.code
        val tap = payload.body is Body.KeyAdd && payload.body.role == Role.PARTNER &&
            Role.OWNER in needs && enrolment.ownerSecret == null && running(enrolment.partnerReady)
        return WaitingInfo(payload, bytes, approved, needs, blocked, tap, enrolment.config)
    }

    /**
     * Approve the waiting change as [role], on the phone. If that completes
     * its approvals, it is accepted through the same checks as a bundle.
     */
    @Synchronized
    fun approveWaiting(role: Role, proof: Proof): Approval {
        val info = waitingInfo() ?: return Approval.NothingWaiting
        if (role !in info.needs) return Approval.NotNeeded
        val allowedTap = proof == Proof.Tap && role == Role.OWNER && info.tapAllowed
        if (!allowedTap) prove(role, proof)?.let { return Approval.Refused(it) }
        val via = if (proof == Proof.Tap) PhoneApproval.TAP else PhoneApproval.SECRET
        val enrolment = store.load()
        val waiting = enrolment.waiting ?: return Approval.NothingWaiting
        store.save(enrolment.copy(waiting = waiting.copy(phoneApprovals = waiting.phoneApprovals + (role to via))))
        lateinit var result: BundleResult
        val type = typeOfWaiting(waiting)
        val caused = buffered { result = accept(waiting.envelope.toByteArray(), null) }
        log.record("waiting", mapOf("step" to Json.Str("approved"), "type" to Json.Str(type), "role" to Json.Str(role.wire), "via" to Json.Str(via.wire)))
        caused.forEach { (kind, data) -> log.record(kind, data) }
        return Approval.Done(result)
    }

    /**
     * Request exit, from the phone: the owner phone secret makes a draft exit
     * that the owner has approved. In solo mode it starts counting down at
     * once; in partner mode it waits for the partner.
     */
    @Synchronized
    fun requestExitOnPhone(proof: Proof): Approval = startOnPhone("exit", Json.Obj(emptyMap()), proof)

    /**
     * Propose a config change, from the phone (docs/src/design/authorisation.md,
     * "Changes made on the phone"): like `quitlock config push --draft`
     * approved there with the owner phone secret. It names the config in force
     * as the one it replaces, so it holds only while that one is in force.
     * The usual rules decide the rest: a tightening change applies at once; a
     * loosening one counts down in solo mode and waits for the partner in
     * partner mode. [Approval.NotNeeded] if [proposed] is the config in force.
     */
    @Synchronized
    fun proposeConfigOnPhone(proposed: Json.Obj, proof: Proof): Approval {
        val current = store.load().config ?: return Approval.Done(BundleResult(ResultCode.WRONG_STATE))
        val parsed = Config.parse(proposed) ?: return Approval.Done(BundleResult(ResultCode.INVALID_CONFIG))
        if (parsed == Config.parse(current)) return Approval.NotNeeded
        return startOnPhone("config", Json.Obj(mapOf("config" to proposed, "replaces" to current)), proof)
    }

    /**
     * A draft of [type] with [body], made on the phone and approved there by
     * the owner: needs the owner phone secret, and nothing else waiting.
     */
    private fun startOnPhone(type: String, body: Json.Obj, proof: Proof): Approval {
        val enrolment = store.load()
        val deviceId = enrolment.deviceId ?: return Approval.Done(BundleResult(ResultCode.WRONG_STATE))
        if (enrolment.waiting != null) return Approval.Done(BundleResult(ResultCode.APPROVAL_PENDING))
        if (enrolment.ownerSecret == null) return Approval.Refused(SecretCheck.NotSet)
        prove(Role.OWNER, proof)?.let { return Approval.Refused(it) }
        val now = nowMs()
        val payload = CanonicalJson.encode(
            Json.Obj(
                mapOf(
                    "body" to body,
                    "device_id" to Json.Str(deviceId.toHex()),
                    "expires" to Json.Num(now + DRAFT_LIFETIME_MS),
                    "seq" to Json.Num(now),
                    "type" to Json.Str(type),
                    "v" to Json.Num(1),
                )
            )
        )
        val draft = Envelope.encode(payload, emptyList())
        val fresh = store.load()
        store.save(fresh.copy(waiting = Waiting(Bytes(draft), mapOf(Role.OWNER to PhoneApproval.SECRET))))
        lateinit var result: BundleResult
        val caused = buffered { result = accept(draft, null) }
        log.record("waiting", mapOf("step" to Json.Str("started"), "type" to Json.Str(type)))
        log.record("waiting", mapOf("step" to Json.Str("approved"), "type" to Json.Str(type), "role" to Json.Str("owner"), "via" to Json.Str("phone")))
        caused.forEach { (kind, data) -> log.record(kind, data) }
        if (result.code != ResultCode.OK && result.code != ResultCode.PENDING_ACTION_EXISTS) {
            // Never left half-made.
            val after = store.load()
            if (after.waiting?.envelope == Bytes(draft)) store.save(after.copy(waiting = null))
        }
        return Approval.Done(result)
    }

    /**
     * Set [role]'s phone secret to [secret] of [kind]. Who may (docs/src/design/authorisation.md):
     * the owner's, freely when there is none; a partner's, freely when there is
     * no partner (this adds one); otherwise with [current] proving the old one,
     * or while `phone_secret_allow` lets that role set one.
     */
    @Synchronized
    fun setSecret(role: Role, kind: SecretKind, secret: String, current: Proof?): SecretChange {
        val enrolment = store.load()
        if (enrolment.ownerKeys.isEmpty() || lifecycle() == Lifecycle.NOT_OWNER) return SecretChange.NotNow
        if (kind == SecretKind.SCREEN_LOCK && role != Role.OWNER) return SecretChange.Invalid
        if (!SecretRules.valid(kind, secret)) return SecretChange.Invalid
        val old = enrolment.secretOf(role)
        val allowed = running(enrolment.secretAllow[role])
        val free = when (role) {
            Role.OWNER -> old == null
            Role.PARTNER -> !enrolment.hasPartner
        }
        if (!free && !allowed) {
            if (old == null || current == null) return SecretChange.NeedsApproval
            prove(role, current)?.let { return SecretChange.Refused(it) }
        }
        val made = hasher.create(kind, secret)
        val after = store.load()
        store.save(
            after.withSecret(role, made).copy(
                secretAllow = after.secretAllow - role,
                lockouts = after.lockouts - role,
                partnerReady = if (role == Role.PARTNER) null else after.partnerReady,
            )
        )
        emit(
            "phone_secret",
            mapOf("role" to Json.Str(role.wire), "step" to Json.Str(if (old == null) "set" else "changed"), "kind" to Json.Str(kind.wire)),
        )
        return SecretChange.Done
    }

    /**
     * Remove [role]'s phone secret, proving it with [current]. The partner's
     * only while they also have a key: otherwise it would remove the partner,
     * which needs both people and the delay.
     */
    @Synchronized
    fun removeSecret(role: Role, current: Proof): SecretChange {
        val enrolment = store.load()
        if (enrolment.secretOf(role) == null) return SecretChange.Invalid
        if (role == Role.PARTNER && enrolment.partnerKey == null) return SecretChange.NeedsApproval
        prove(role, current)?.let { return SecretChange.Refused(it) }
        val after = store.load()
        store.save(after.withSecret(role, null).copy(lockouts = after.lockouts - role))
        emit("phone_secret", mapOf("role" to Json.Str(role.wire), "step" to Json.Str("removed")))
        return SecretChange.Done
    }

    /** `phone_secret_allow`: clear [role]'s phone secret and let a new one be set for a while. */
    private fun allowSecret(role: Role) {
        val enrolment = store.load()
        val had = enrolment.secretOf(role) != null
        store.save(
            enrolment.withSecret(role, null).copy(
                secretAllow = enrolment.secretAllow + (role to Countdown.starting(WINDOW_MS, clock)),
                lockouts = enrolment.lockouts - role,
            )
        )
        if (had) emit("phone_secret", mapOf("role" to Json.Str(role.wire), "step" to Json.Str("cleared")))
        emit("phone_secret", mapOf("role" to Json.Str(role.wire), "step" to Json.Str("allowed")))
    }

    /** Add a partner, Use a computer: ready for a partner key for 10 minutes. */
    @Synchronized
    fun startPartnerReady(): Boolean {
        val enrolment = store.load()
        if (enrolment.hasPartner || enrolment.ownerKeys.isEmpty() || lifecycle() == Lifecycle.NOT_OWNER) return false
        store.save(enrolment.copy(partnerReady = Countdown.starting(WINDOW_MS, clock)))
        emit("partner_ready", mapOf("step" to Json.Str("ready")))
        return true
    }

    @Synchronized
    fun stopPartnerReady() {
        val enrolment = store.load()
        if (enrolment.partnerReady == null) return
        store.save(enrolment.copy(partnerReady = null))
        emit("partner_ready", mapOf("step" to Json.Str("stopped")))
    }

    /** What the phone's screen and status show about people. */
    @Synchronized
    fun people(): People {
        val e = store.load()
        fun remaining(c: Countdown?) = c?.advancedTo(clock)?.takeIf { !it.done }?.remainingMs
        return People(
            ownerKeys = e.ownerKeys,
            ownerSecret = e.ownerSecret?.kind,
            partnerKey = e.partnerKey,
            partnerSecret = e.partnerSecret?.kind,
            partnerReadyMs = remaining(e.partnerReady),
            allowMs = e.secretAllow.mapNotNull { (role, c) -> remaining(c)?.let { role to it } }.toMap(),
            lockedMs = e.lockouts.mapNotNull { (role, l) -> remaining(l.wait)?.let { role to it } }.toMap(),
        )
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
                if (role() == Role.PARTNER.wire) {
                    // One partner key at most, whatever happened since.
                    if (enrolment.partnerKey != null) enrolment
                    else enrolment.copy(partnerKey = key(), partnerReady = null)
                } else enrolment.copy(ownerKeys = (enrolment.ownerKeys + key()).distinct())
            )
            PendingKind.KEY_REMOVE -> store.save(
                if (role() == Role.PARTNER.wire) {
                    // Older pending removals named the partner key; the result is the same.
                    if (enrolment.partnerKey == key()) enrolment.copy(partnerKey = null, partnerSecret = null) else enrolment
                } else {
                    // Never the last owner key, whatever happened since the bundle was accepted.
                    val left = enrolment.ownerKeys - key()
                    if (left.isEmpty()) enrolment else enrolment.copy(ownerKeys = left)
                }
            )
            PendingKind.PARTNER_REMOVE -> {
                store.save(
                    enrolment.copy(
                        partnerKey = null,
                        partnerSecret = null,
                        lockouts = enrolment.lockouts - Role.PARTNER,
                        secretAllow = enrolment.secretAllow - Role.PARTNER,
                    )
                )
                if (enrolment.partnerSecret != null) emit("phone_secret", mapOf("role" to Json.Str("partner"), "step" to Json.Str("removed")))
                logKeys("partner_remove")
                return true
            }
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

    companion object {
        /** How long "ready for a partner" and a `phone_secret_allow` last. */
        const val WINDOW_MS = 10L * 60 * 1000

        /** How long a draft made on the phone (Request exit) may wait. */
        const val DRAFT_LIFETIME_MS = 7L * 24 * 60 * 60 * 1000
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

/** The answer to a phone secret. */
sealed interface SecretCheck {
    data object Right : SecretCheck

    /** Wrong; the next try must wait [waitMs] (0 while tries are still free). */
    data class Wrong(val waitMs: Long) : SecretCheck

    /** Too many wrong tries: wait [waitMs] first. Nothing was checked. */
    data class Locked(val waitMs: Long) : SecretCheck

    /** That role has no phone secret (or uses the screen lock, which Android checks). */
    data object NotSet : SecretCheck
}

/** What approving on the phone did. */
sealed interface Approval {
    data object NothingWaiting : Approval
    data object NotNeeded : Approval
    data class Refused(val why: SecretCheck) : Approval

    /** The approval was recorded; [result] says whether the change is now accepted or still waits. */
    data class Done(val result: BundleResult) : Approval
}

/** What changing a phone secret did. */
sealed interface SecretChange {
    data object Done : SecretChange

    /** Not a valid PIN or password, or nothing to remove. */
    data object Invalid : SecretChange

    /** Needs the old secret, or `phone_secret_allow`, first. */
    data object NeedsApproval : SecretChange
    data class Refused(val why: SecretCheck) : SecretChange

    /** No keys enrolled yet. */
    data object NotNow : SecretChange
}

/** The waiting change as the screen shows it. */
class WaitingInfo(
    val payload: Payload,
    val envelope: ByteArray,
    val approved: Set<Role>,
    val needs: Set<Role>,
    /** Why it cannot complete now, for example a countdown already running; null if it can. */
    val blockedBy: ResultCode?,
    /** Whether a tap may stand in for the owner (a new partner key while ready for one). */
    val tapAllowed: Boolean,
    /** The config in force, to show what a config change would change. */
    val currentConfig: Json.Obj?,
) {
    /** The bundle type, as on the wire. */
    val typeName: String get() = payload.body.wireType
}

/** Who can approve, and how, for the screen and the session status. */
data class People(
    val ownerKeys: List<Bytes>,
    val ownerSecret: SecretKind?,
    val partnerKey: Bytes?,
    val partnerSecret: SecretKind?,
    /** Time left while ready for a partner key, else null. */
    val partnerReadyMs: Long?,
    val allowMs: Map<Role, Long>,
    val lockedMs: Map<Role, Long>,
) {
    val hasPartner: Boolean get() = partnerKey != null || partnerSecret != null
}
