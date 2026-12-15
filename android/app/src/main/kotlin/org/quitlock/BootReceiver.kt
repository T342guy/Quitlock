package org.quitlock

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import dev.t342.tracemark.logger

/** The developer log (docs/src/dev/debugging.md). */
private val trace = logger("BootReceiver")

/**
 * After a reboot: credit the time spent powered off to any countdown, apply
 * an action that came due, and verify policy. Runs before the first unlock,
 * which is why state is kept in device-protected storage. Also runs right
 * after the app has been updated, so policy is checked by the new version.
 */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action !in ACTIONS) return
        trace.info("boot or update broadcast", "action" to intent.action)
        val result = goAsync()
        // As in UpkeepJob: never crash at boot, so the periodic job still runs.
        Crashes.thread("quitlock-boot") {
            try {
                Core.get(context).upkeep(intent.action ?: "boot")
            } finally {
                result.finish()
            }
        }.start()
    }

    private companion object {
        val ACTIONS = setOf(
            Intent.ACTION_LOCKED_BOOT_COMPLETED,
            Intent.ACTION_BOOT_COMPLETED,
            Intent.ACTION_MY_PACKAGE_REPLACED,
        )
    }
}
