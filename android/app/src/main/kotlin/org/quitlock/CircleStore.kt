package org.quitlock

import android.content.Context
import dev.t342.tracemark.logger
import org.quitlock.circle.protocol.LinkState
import org.quitlock.circle.protocol.LinkStore

/** The developer log (docs/src/dev/debugging.md): damaged state only. Never what the state holds. */
private val trace = logger("CircleStore")

/**
 * What the phone remembers of its group ([LinkState]), in a file of its own.
 * Device-protected, as [StateStore] is, so that a removal of QuitLock that
 * finishes after a reboot and before the first unlock can still clear it.
 * It holds the link's secret key, which signs reports to the group and can
 * change nothing on the phone.
 *
 * [lost] is told when the stored state could not be read. The phone is then
 * in no group; protection never depended on it.
 */
internal class CircleStore(context: Context, private val lost: () -> Unit) : LinkStore {
    private val prefs = context.applicationContext.createDeviceProtectedStorageContext()
        .getSharedPreferences(FILE, Context.MODE_PRIVATE)

    /** What was last read, since screens ask every few seconds and an inbox can be long. */
    private var known: Pair<String, LinkState>? = null

    @Synchronized
    override fun load(): LinkState? {
        val stored = prefs.all[KEY] ?: return null
        known?.let { (text, state) -> if (text == stored) return state }
        val state = (stored as? String)?.let { LinkState.decode(it.toByteArray(Charsets.UTF_8)) }
        if (state != null) {
            known = stored to state
            return state
        }
        trace.error("the stored group link could not be read", "then" to "the phone is in no group")
        prefs.edit().remove(KEY).commit()
        lost()
        return null
    }

    @Synchronized
    override fun save(state: LinkState?) {
        val text = state?.let { String(it.encode(), Charsets.UTF_8) }
        val edit = prefs.edit().apply { if (text == null) remove(KEY) else putString(KEY, text) }
        // commit(), not apply(): a message's number must be on disk before it is sent.
        check(edit.commit()) { "could not save the group link" }
        known = if (text == null) null else text to state
    }

    internal companion object {
        const val FILE = "quitlock_group"
        const val KEY = "link"
    }
}
