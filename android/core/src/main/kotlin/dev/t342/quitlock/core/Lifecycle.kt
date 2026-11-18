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
