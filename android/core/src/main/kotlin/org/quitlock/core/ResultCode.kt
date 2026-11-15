package org.quitlock.core

/**
 * Outcome of offering a bundle to the device. The wire names and the order of
 * the checks that produce them are fixed by protocol/SPEC.md section 5.
 */
enum class ResultCode(val wire: String) {
    OK("ok"),
    MALFORMED("malformed"),
    UNSUPPORTED_VERSION("unsupported_version"),
    UNSUPPORTED_TYPE("unsupported_type"),
    MISSING_SIGNATURE("missing_signature"),
    UNKNOWN_KEY("unknown_key"),
    BAD_SIGNATURE("bad_signature"),
    WRONG_DEVICE("wrong_device"),
    EXPIRED("expired"),
    STALE_SEQUENCE("stale_sequence"),
    SEQUENCE_IN_FUTURE("sequence_in_future"),
    WRONG_STATE("wrong_state"),
    NOT_PERMITTED("not_permitted"),
    INSUFFICIENT_SIGNATURES("insufficient_signatures"),
    INVALID_CONFIG("invalid_config"),
    PENDING_ACTION_EXISTS("pending_action_exists"),

    /**
     * Development only, not in the protocol: the bundle passed every check
     * but this build cannot apply its type yet. Nothing is changed and the
     * sequence number is not consumed. To be removed once every type is
     * applied (milestones 4, 5, 8 and 9).
     */
    NOT_IMPLEMENTED("not_implemented");

    companion object {
        fun fromWire(wire: String): ResultCode? = entries.firstOrNull { it.wire == wire }
    }
}
