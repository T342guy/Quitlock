package org.quitlock

import android.content.Context
import org.quitlock.core.Json
import org.quitlock.core.PendingKind

/**
 * Removal without the delay, armed or not (DevRemoval). In the debug source
 * set, so a release build does not contain it (docs/src/design/invariants.md,
 * "No instant removal in release builds").
 */
internal object InstantRemoval {
    /** Disarm and tear down at once; [how] goes in the event log. Call from a worker thread. */
    fun run(context: Context, how: String): Enforcer.Result {
        // An open debugging window first: closing it turns adb back off,
        // and teardown is about to undo the policy it watches.
        DebugWindow.peek()?.close()
        val core = Core.get(context)
        val enforcer = core.enforcer
        // Skipping the delay is the whole of "instant removal": drop the
        // armed flag, then run the ordinary teardown, as one step that no
        // bundle or policy change can come between (locks in their usual order).
        return synchronized(core.processor) {
            enforcer.withPolicyLock {
                enforcer.store.armed = false
                Events.get(context).record("disarm", mapOf("how" to Json.Str(how)))
                enforcer.teardown()
            }
        }
    }

    /**
     * Disarm at once and keep the setup: keys, config and device owner stay,
     * and every policy is undone, as after an exit but without the removal.
     * A pending exit is cancelled, or it would remove QuitLock when its
     * countdown ends. Call from a worker thread.
     */
    fun disarm(context: Context): Enforcer.Result {
        DebugWindow.peek()?.close()
        val core = Core.get(context)
        val enforcer = core.enforcer
        return synchronized(core.processor) {
            enforcer.withPolicyLock {
                if (core.engine.current()?.kind == PendingKind.EXIT) core.processor.cancelPending()
                enforcer.store.armed = false
                Events.get(context).record("disarm", mapOf("how" to Json.Str("dev_disarm")))
                enforcer.releaseKeepingSetup()
            }
        }
    }
}
