package org.quitlock

import android.content.Context
import org.quitlock.core.Json

/**
 * Removal without the delay, armed or not. Only dev builds (DevRemoval) and
 * tester builds (TesterOverride) compile this file; a release build does not
 * contain it (docs/src/design/invariants.md, invariant 5).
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
}
