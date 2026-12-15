package org.quitlock

import android.app.Activity
import android.content.Context

/**
 * Developer tools: a screen for looking inside the app and moving its
 * clocks along. Only the debug source set implements this; in a release
 * build `DevTools.hook` is null and no implementation exists.
 */
interface DevToolsHook {
    fun open(activity: Activity)

    /** Called once as the process starts, after logging is set up: resumes the live log stream a developer started. */
    fun onAppStart(context: Context)
}
