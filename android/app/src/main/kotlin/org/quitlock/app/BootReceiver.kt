package org.quitlock.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/**
 * After a reboot: credit the time spent powered off to any countdown, apply
 * an action that came due, and verify policy. Runs before the first unlock,
 * which is why state is kept in device-protected storage.
 */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_LOCKED_BOOT_COMPLETED && intent.action != Intent.ACTION_BOOT_COMPLETED) return
        val result = goAsync()
        Thread({
            try {
                Core.get(context).upkeep()
            } finally {
                result.finish()
            }
        }, "quitlock-boot").start()
    }
}
