package org.quitlock.core

/*
 * What the bundle processor answers besides a [BundleResult]: re-pairing,
 * phone secrets, approvals on the phone, and what the screens show.
 */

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

    /** That role has no phone secret: it is sent from their key, and none has been. */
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

    /** Nothing to remove. */
    data object Invalid : SecretChange

    /** Removing it would remove the partner, which needs both people and the delay. */
    data object NeedsApproval : SecretChange
    data class Refused(val why: SecretCheck) : SecretChange
}

/** Why the screen lock stopped standing in for the owner's phone secret, for the event log. */
enum class ScreenLockOff(val wire: String) {
    /** Turned off on the phone. */
    TURNED_OFF("turned_off"),

    /** The owner's phone secret was replaced or removed. */
    SECRET("secret"),

    /** The phone's screen lock was removed, so whoever sets the next one may not be the owner. */
    LOCK_REMOVED("lock_removed"),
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
    /** The partner keys that have signed it. */
    val partnersSigned: List<Bytes> = emptyList(),
    /** How many more partners must approve. */
    val partnersNeeded: Int = 0,
) {
    /** The bundle type, as on the wire. */
    val typeName: String get() = payload.body.wireType
}

/** Who can approve, and how, for the screen and the session status. */
data class People(
    val ownerKeys: List<Bytes>,
    val ownerSecret: SecretKind?,
    val partnerKeys: List<Bytes>,
    val partnerSecret: SecretKind?,
    /** Time left while ready for a partner key, else null. */
    val partnerReadyMs: Long?,
    val lockedMs: Map<Role, Long>,
    /** The rule in force; null in solo mode. */
    val rule: Rule? = null,
    /** Whether another partner key may be added (fewer than ten, no partner phone secret). */
    val canAddPartnerKey: Boolean = true,
    /** Whether the phone's screen lock stands in for the owner's phone secret ([Enrolment.ownerScreenLock]). */
    val ownerScreenLock: Boolean = false,
) {
    val hasPartner: Boolean get() = partnerKeys.isNotEmpty() || partnerSecret != null
}
