package dev.t342.quitlock

import android.content.Context

/**
 * Dev builds only: instant removal while armed. This file is in the debug
 * source set, so none of it is compiled into a release build.
 */
object DevRemoval {
    val hook: DevRemovalHook? = object : DevRemovalHook {
        override fun removeNow(context: Context): Enforcer.Result {
            // An open session first: closing it turns adb back off and ends
            // its use of the policy, which teardown is about to undo.
            SessionManager.get(context).close()
            val core = Core.get(context)
            val enforcer = core.enforcer
            // Skipping the delay is the whole of "instant removal": drop the
            // armed flag, then run the ordinary teardown, as one step that no
            // bundle or policy change can come between (locks in their usual order).
            return synchronized(core.processor) {
                enforcer.withPolicyLock {
                    enforcer.store.armed = false
                    Events.get(context).record("disarm", mapOf("how" to dev.t342.quitlock.core.Json.Str("dev_removal")))
                    enforcer.teardown()
                }
            }
        }
    }
}
