package org.quitlock

import android.app.Activity
import android.content.Context
import android.content.Intent

/**
 * Dev builds only: the developer tools screen. This file is in the debug
 * source set, so none of it is compiled into a release build.
 */
object DevTools {
    val hook: DevToolsHook? = object : DevToolsHook {
        override fun open(activity: Activity) {
            activity.startActivity(Intent(activity, DevToolsActivity::class.java))
        }

        override fun onAppStart(context: Context) {
            LogStream.restore(context)
        }

        override val liveLogNotice: String?
            get() = if (LogStream.on) "Sending the developer log to your computer" else null
    }
}
