package dev.t342.quitlock.core

/**
 * Outcome of offering a bundle to the device. The wire names and the order of
 * the checks that produce them are fixed by docs/src/protocol/verification.md, "Acceptance".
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
    CONFIG_CHANGED("config_changed"),
    INVALID_CONFIG("invalid_config"),
    PENDING_ACTION_EXISTS("pending_action_exists"),
    APK_MISMATCH("apk_mismatch"),
    APK_REJECTED("apk_rejected"),
    APPROVAL_PENDING("approval_pending");

    companion object {
        fun fromWire(wire: String): ResultCode? = entries.firstOrNull { it.wire == wire }
    }
}
