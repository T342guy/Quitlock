package org.quitlock

import android.content.Context

/**
 * Dev builds only: instant removal while armed. This file is in the debug
 * source set, so none of it is compiled into a release build.
 */
object DevRemoval {
    val hook: DevRemovalHook? = object : DevRemovalHook {
        override fun removeNow(context: Context): Enforcer.Result = InstantRemoval.run(context, "dev_removal")
        override fun disarmNow(context: Context): Enforcer.Result = InstantRemoval.disarm(context)
    }
}
