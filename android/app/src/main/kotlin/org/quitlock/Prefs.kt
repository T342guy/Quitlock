package org.quitlock

import android.content.Context
import android.content.res.Configuration

/**
 * The phone owner's display preferences (Settings). They live in their own
 * file, apart from [StateStore], so enrolment, exit and teardown never touch
 * them, and nothing here can weaken protection.
 */
class Prefs(context: Context) {
    private val prefs = context.applicationContext.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    enum class Theme(val wire: String) {
        SYSTEM("system"),
        LIGHT("light"),
        DARK("dark"),
        ;

        /** The night bits to force, or null to follow the system. */
        val nightMode: Int?
            get() = when (this) {
                SYSTEM -> null
                LIGHT -> Configuration.UI_MODE_NIGHT_NO
                DARK -> Configuration.UI_MODE_NIGHT_YES
            }
    }

    var theme: Theme
        get() = prefs.getString(KEY_THEME, null)?.let { w -> Theme.entries.firstOrNull { it.wire == w } } ?: Theme.SYSTEM
        set(value) = prefs.edit().putString(KEY_THEME, value.wire).apply()

    /** How many entries of the history the main screen shows. */
    var historyRows: Int
        get() = prefs.getInt(KEY_HISTORY_ROWS, HISTORY_CHOICES[1]).takeIf { it in HISTORY_CHOICES } ?: HISTORY_CHOICES[1]
        set(value) = prefs.edit().putInt(KEY_HISTORY_ROWS, value).apply()

    /** Show times in the history on a 24-hour clock, whatever the phone's setting. */
    var clock24: Boolean
        get() = prefs.getBoolean(KEY_CLOCK_24, false)
        set(value) = prefs.edit().putBoolean(KEY_CLOCK_24, value).apply()

    /** Keep the screen on while a computer is connected and QuitLock is showing. */
    var keepScreenOn: Boolean
        get() = prefs.getBoolean(KEY_SCREEN_ON, true)
        set(value) = prefs.edit().putBoolean(KEY_SCREEN_ON, value).apply()

    /** The main screen has asked once to show countdowns in the notifications; Settings offers it from then on. */
    var countdownAsked: Boolean
        get() = prefs.getBoolean(KEY_COUNTDOWN_ASKED, false)
        set(value) = prefs.edit().putBoolean(KEY_COUNTDOWN_ASKED, value).apply()

    /** Android's dialog about the local network has been shown once by itself; the main screen has a button from then on. */
    var wifiAsked: Boolean
        get() = prefs.getBoolean(KEY_WIFI_ASKED, false)
        set(value) = prefs.edit().putBoolean(KEY_WIFI_ASKED, value).apply()

    /** Remind every week to look for an update ([UpdateNotice]). */
    var updateReminder: Boolean
        get() = prefs.getBoolean(KEY_UPDATE_REMINDER, true)
        set(value) = prefs.edit().putBoolean(KEY_UPDATE_REMINDER, value).apply()

    /** When that reminder was last answered, and last shown in the notifications; 0 for never. */
    var updateAnsweredAtMs: Long
        get() = prefs.getLong(KEY_UPDATE_ANSWERED, 0)
        set(value) = prefs.edit().putLong(KEY_UPDATE_ANSWERED, value).apply()
    var updateNotifiedAtMs: Long
        get() = prefs.getLong(KEY_UPDATE_NOTIFIED, 0)
        set(value) = prefs.edit().putLong(KEY_UPDATE_NOTIFIED, value).apply()

    companion object {
        const val FILE = "quitlock_settings"
        private const val KEY_THEME = "theme"
        private const val KEY_HISTORY_ROWS = "history_rows"
        private const val KEY_CLOCK_24 = "clock_24"
        private const val KEY_SCREEN_ON = "keep_screen_on"
        private const val KEY_COUNTDOWN_ASKED = "countdown_asked"
        private const val KEY_WIFI_ASKED = "wifi_asked"
        private const val KEY_UPDATE_REMINDER = "update_reminder"
        private const val KEY_UPDATE_ANSWERED = "update_answered_at"
        private const val KEY_UPDATE_NOTIFIED = "update_notified_at"

        val HISTORY_CHOICES = listOf(5, 10, 20)
    }
}
