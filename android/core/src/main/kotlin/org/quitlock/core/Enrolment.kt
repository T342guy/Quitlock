package org.quitlock.core

/** What the phone remembers about keys, config and sequence numbers. */
data class Enrolment(
    val deviceId: Bytes? = null,
    val ownerKeys: List<Bytes> = emptyList(),
    /** Up to [Rule.MAX_PARTNERS]. A partner phone secret belongs to the one partner, so with at most one key. */
    val partnerKeys: List<Bytes> = emptyList(),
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
    /**
     * Whether the phone's own screen lock (a fingerprint, pattern or passcode,
     * asked for by Android) stands in for the owner's phone secret. The owner
     * turns it on with that secret, so it never outlives it ([withSecret]).
     */
    val ownerScreenLock: Boolean = false,
    /** The change waiting for approvals (docs/src/protocol/verification.md, "Waiting changes"). */
    val waiting: Waiting? = null,
    /** While running, the phone is ready for a partner key (docs/src/design/authorisation.md). */
    val partnerReady: Countdown? = null,
    val lockouts: Map<Role, Lockout> = emptyMap(),
    /**
     * True when the stored state could not be read in full and was salvaged
     * ([StoredEnrolment]). Until the next enrolment, the strictest reading
     * applies: a partner is assumed, so nothing loosening completes and a
     * re-pair waits as in partner mode.
     */
    val damaged: Boolean = false,
    /** How many partners changes need ([Rule]); null means the default. Only with partners. */
    val rule: Rule? = null,
) {
    fun secretOf(role: Role): PhoneSecret? = if (role == Role.OWNER) ownerSecret else partnerSecret

    /** A new owner secret, or none, also turns the screen lock off: whoever turned it on may have known only the old one. */
    fun withSecret(role: Role, secret: PhoneSecret?): Enrolment =
        if (role == Role.OWNER) copy(ownerSecret = secret, ownerScreenLock = false) else copy(partnerSecret = secret)

    /** A partner exists while there is a partner key, a partner phone secret, or both. */
    val hasPartner: Boolean get() = partnerKeys.isNotEmpty() || partnerSecret != null

    /** How many partners there are; a phone secret is the one partner's. */
    val partnerCount: Int get() = if (!hasPartner) 0 else maxOf(partnerKeys.size, 1)

    /** The rule in force: the stored one brought within the partners there are, or none in solo mode. */
    val ruleInForce: Rule? get() = if (!hasPartner) null else (rule ?: Rule.DEFAULT).clampedTo(partnerCount)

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
