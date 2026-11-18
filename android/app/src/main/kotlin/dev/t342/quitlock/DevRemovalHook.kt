package dev.t342.quitlock

import android.content.Context

/**
 * Instant removal while armed. Only the debug source set implements this;
 * in a release build `DevRemoval.hook` is null and no implementation exists.
 */
interface DevRemovalHook {
    /** Disarm and tear down without any delay. Call from a worker thread. */
    fun removeNow(context: Context): Enforcer.Result
}
