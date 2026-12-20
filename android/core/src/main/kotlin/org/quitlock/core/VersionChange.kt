package org.quitlock.core

/**
 * What a start with a different version code means for the history
 * (docs/src/protocol/event-log.md, `update`). QuitLock's own update path
 * notes the version it is installing first; a version nobody expected came
 * from somewhere else, such as `adb install -r` in a debugging window, which
 * skips the owner's signature QuitLock's own update needs. Pure, so it is
 * unit-tested here.
 */
object VersionChange {
    /** Through QuitLock's own update. */
    const val INSTALLED = "installed"

    /** Replaced some other way. */
    const val OUTSIDE = "outside"

    /**
     * The `update` step to record when the app starts as [now], having last
     * started as [before], with [expected] noted by the update path. Null when
     * nothing is recorded: the first start, or the same version as before.
     */
    fun step(before: Long?, now: Long, expected: Long?): String? = when {
        before == null || before == now -> null
        expected == now -> INSTALLED
        else -> OUTSIDE
    }

    /**
     * Whether the noted version is done with at this start: used, or for this
     * very version (an update to the same version). One for a later version
     * is kept, as its install may still be on its way.
     */
    fun consumed(before: Long?, now: Long, expected: Long?): Boolean =
        expected != null && (before != now || expected == now)
}
