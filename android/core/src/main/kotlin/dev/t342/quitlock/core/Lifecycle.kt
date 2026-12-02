package dev.t342.quitlock.core

/** Lifecycle states from docs/src/design/lifecycle.md. */
enum class Lifecycle {
    /** Installed, not device owner. Normal uninstall. */
    NOT_OWNER,

    /** Device owner, nothing enforced. Removal is instant. */
    UNARMED,

    /** Policies enforced. Delayed exit only. */
    ARMED;

    companion object {
        /**
         * The armed flag only means something while the app is device owner.
         * If ownership was lost some other way, nothing can be enforced, so
         * the state is NOT_OWNER whatever the flag says.
         */
        fun resolve(isDeviceOwner: Boolean, armedFlag: Boolean): Lifecycle = when {
            !isDeviceOwner -> NOT_OWNER
            armedFlag -> ARMED
            else -> UNARMED
        }
    }
}

/**
 * How far setting the phone up has got. Every screen says the same thing
 * about it, so this is the one place that decides (docs/src/guide/phone-app.md).
 */
enum class SetupStage {
    /** QuitLock is not the device owner. */
    NOT_OWNER,

    /** Device owner, but no owner key and config have been enrolled from a computer yet. */
    NO_KEYS,

    /** Enrolled and not armed: ready to arm. */
    READY,

    /** Armed. */
    ARMED;

    companion object {
        fun of(lifecycle: Lifecycle, enrolment: Enrolment): SetupStage = when (lifecycle) {
            Lifecycle.NOT_OWNER -> NOT_OWNER
            Lifecycle.ARMED -> ARMED
            Lifecycle.UNARMED -> if (enrolment.complete) READY else NO_KEYS
        }
    }
}
