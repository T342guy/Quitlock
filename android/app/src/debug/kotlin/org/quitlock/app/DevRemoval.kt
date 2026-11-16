package org.quitlock.app

import android.content.Context

/**
 * Dev builds only: instant removal while armed. This file is in the debug
 * source set, so none of it is compiled into a release build.
 */
object DevRemoval {
    val hook: DevRemovalHook? = object : DevRemovalHook {
        override fun removeNow(context: Context): Enforcer.Result {
            // Skipping the delay is the whole of "instant removal": drop the
            // armed flag, then run the ordinary teardown.
            StateStore(context).armed = false
            Events.get(context).record("disarm", mapOf("how" to org.quitlock.core.Json.Str("dev_removal")))
            return Enforcer(context).teardown()
        }
    }
}
