package org.quitlock

import android.content.Context

/**
 * Instant removal while armed. Only the debug source set implements this;
 * in a release build `DevRemoval.hook` is null and no implementation exists.
 */
interface DevRemovalHook {
    /** Disarm and tear down without any delay. Call from a worker thread. */
    fun removeNow(context: Context): Enforcer.Result

    /**
     * Disarm without any delay and keep the setup (keys, config, device
     * owner), so the phone can be armed again. Call from a worker thread.
     */
    fun disarmNow(context: Context): Enforcer.Result
}
