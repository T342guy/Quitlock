package dev.t342.quitlock

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/**
 * The CLI's wake-up over adb: `am broadcast -a dev.t342.quitlock.LISTEN -p <package>`
 * (docs/src/protocol/sessions.md, "adb"). It makes the app listen on its
 * socket for a short while; only the adb shell user may then connect.
 *
 * The manifest guards it with android.permission.DUMP, which the shell
 * holds and no app can be granted, so other apps cannot keep QuitLock
 * listening. Even if one could, it could not connect.
 */
class LinkReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != ACTION_LISTEN) return
        val app = context.applicationContext
        val result = goAsync()
        Thread({
            try {
                Links.get(app).wake()
            } finally {
                result.finish()
            }
        }, "quitlock-wake").start()
    }

    companion object {
        const val ACTION_LISTEN = "dev.t342.quitlock.LISTEN"
    }
}
