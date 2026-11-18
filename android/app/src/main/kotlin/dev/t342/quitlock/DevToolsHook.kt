package dev.t342.quitlock

import android.app.Activity

/**
 * Developer tools: a screen for looking inside the app and moving its
 * clocks along. Only the debug source set implements this; in a release
 * build `DevTools.hook` is null and no implementation exists.
 */
interface DevToolsHook {
    fun open(activity: Activity)
}
