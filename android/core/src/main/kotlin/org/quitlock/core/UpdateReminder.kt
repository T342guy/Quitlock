package org.quitlock.core

/**
 * When to remind someone to look for a newer QuitLock
 * (docs/src/guide/phone-app.md, "Update reminder"). QuitLock does not look for
 * one itself (docs/src/design/invariants.md, "No third-party services"), so it
 * cannot know whether there is one: it goes by the calendar alone.
 */
object UpdateReminder {
    const val EVERY_MS = 7L * 24 * 60 * 60 * 1000

    /** Times this far ahead are still believed: the clock was set right by a little since. */
    private const val AHEAD_MS = 24L * 60 * 60 * 1000

    /**
     * Whether a week has passed since the last of [events], in wall-clock
     * time; 0 stands for one that never happened. An event further in the
     * future was noted while the clock was wrong, and is not counted, or it
     * could keep the reminder away for years.
     */
    fun due(nowMs: Long, vararg events: Long): Boolean {
        val last = events.filter { it <= nowMs + AHEAD_MS }.maxOrNull() ?: return true
        return nowMs - last >= EVERY_MS
    }
}
