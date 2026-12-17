package org.quitlock

import android.content.Context
import android.content.pm.ApplicationInfo
import android.view.inputmethod.InputMethodManager

/**
 * Whether a phone PIN or password may be typed on the phone's own keyboard
 * (docs/src/design/authorisation.md, "Phone secrets"). Only while every
 * keyboard turned on came with the phone, such as Samsung Keyboard or a
 * Pixel's Gboard: a keyboard someone downloaded could record what a partner
 * types on the owner's phone, and that is also their key's PIN or password.
 * Android will not let a device owner switch a downloaded keyboard off
 * (docs/src/dev/platform-facts.md, item 28), so QuitLock asks each time.
 * QUERY_ALL_PACKAGES makes the list complete from API 30 on.
 */
object Keyboards {
    /**
     * How many keyboards turned on did not come with the phone. When Android
     * cannot say, one: QuitLock's own keys are then used, the safe side.
     */
    fun downloadedOn(context: Context): Int = try {
        context.getSystemService(InputMethodManager::class.java).enabledInputMethodList
            .count { (it.serviceInfo.applicationInfo.flags and ApplicationInfo.FLAG_SYSTEM) == 0 }
    } catch (e: RuntimeException) {
        1
    }
}
