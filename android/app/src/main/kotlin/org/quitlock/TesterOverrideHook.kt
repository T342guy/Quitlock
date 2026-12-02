package org.quitlock

import android.content.Context

/**
 * The tester build's override (docs/src/dev/building.md, "Tester builds"): a
 * code, made on the computer that built the APK, that removes QuitLock at
 * once. Only the tester build's source set (src/qa) implements this; in dev and release
 * builds `TesterOverride.hook` is null and no implementation exists.
 */
interface TesterOverrideHook {
    /**
     * Remove at once if [typed] is this build's code (case, spaces and
     * dashes do not matter); null if it is not. Call from a worker thread.
     */
    fun removeNow(context: Context, typed: String): Enforcer.Result?
}
