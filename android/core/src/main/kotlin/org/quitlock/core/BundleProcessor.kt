package org.quitlock.core

/** What the phone remembers about keys, config and sequence numbers. */
data class Enrolment(
    val deviceId: Bytes? = null,
    val ownerKeys: List<Bytes> = emptyList(),
    val partnerKey: Bytes? = null,
    val lastSeq: Long = 0,
    val config: Json.Obj? = null,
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

/**
 * The one acceptance path. A session and a file import both end up in
 * [process] with the bytes they received, so a bundle is treated the same
 * however it arrived (invariant 12).
 */
class BundleProcessor(
    private val store: EnrolmentStore,
    private val lifecycle: () -> Lifecycle,
    private val nowMs: () -> Long,
    private val verifier: Verifier = Verifier(),
) {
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
            pendingAction = false, // Pending actions arrive with the delay engine (milestone 5).
            config = enrolment.config,
        )
        val accepted = when (val verdict = verifier.check(received, state, nowMs())) {
            is Verdict.Rejected -> return BundleResult(verdict.code)
            is Verdict.Accepted -> verdict
        }
        return when (val body = accepted.payload.body) {
            is Body.Enrol -> {
                store.save(
                    Enrolment(
                        deviceId = accepted.payload.deviceId,
                        ownerKeys = body.ownerKeys,
                        partnerKey = body.partnerKey,
                        lastSeq = accepted.payload.seq,
                        config = body.config,
                    )
                )
                BundleResult(ResultCode.OK)
            }
            // Applying these is built in later milestones. Until then they
            // are refused outright rather than accepted and ignored.
            else -> BundleResult(ResultCode.NOT_IMPLEMENTED)
        }
    }
}
