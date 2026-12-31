package org.quitlock

import android.content.Context
import dev.t342.tracemark.logger
import org.quitlock.core.CanonicalJson
import org.quitlock.core.DelayTier
import org.quitlock.core.Enrolment
import org.quitlock.core.EnrolmentStore
import org.quitlock.core.Countdown
import org.quitlock.core.Json
import org.quitlock.core.Pending
import org.quitlock.core.PendingKind
import org.quitlock.core.PendingStore
import org.quitlock.core.StoredEnrolment

/** The developer log (docs/src/dev/debugging.md): damaged state and failed writes. Never keys or secrets. */
private val trace = logger("StateStore")

/**
 * Small persistent state. Kept in device-protected storage so it can be read
 * after a reboot before the user unlocks the phone.
 *
 * Nothing about browsing or app use is ever stored here.
 */
class StateStore(context: Context) : EnrolmentStore, PendingStore {
    private val appContext: Context = context.applicationContext ?: context
    private val prefs = appContext.createDeviceProtectedStorageContext()
        .getSharedPreferences("quitlock_state", Context.MODE_PRIVATE)

    var armed: Boolean
        get() = prefs.getBoolean(KEY_ARMED, false)
        set(value) {
            // commit(), not apply(): the flag must be on disk before we report success.
            check(prefs.edit().putBoolean(KEY_ARMED, value).commit()) { "could not save state" }
        }

    /**
     * True from the start of a removal (an exit, or Remove) until device
     * owner has been given up. Upkeep finishes a removal left half-done.
     */
    var removing: Boolean
        get() = prefs.getBoolean(KEY_REMOVING, false)
        set(value) {
            check(prefs.edit().putBoolean(KEY_REMOVING, value).commit()) { "could not save state" }
        }

    /**
     * True once a removal has given up device owner, so the screen can say
     * so and offer to uninstall. Cleared when the app is device owner again.
     */
    var removed: Boolean
        get() = prefs.getBoolean(KEY_REMOVED, false)
        set(value) {
            prefs.edit().putBoolean(KEY_REMOVED, value).commit()
        }

    /** The Private DNS host a removal could not set back to automatic, or null. */
    var removedDnsHost: String?
        get() = prefs.getString(KEY_REMOVED_DNS, null)
        set(value) {
            prefs.edit().apply { if (value == null) remove(KEY_REMOVED_DNS) else putString(KEY_REMOVED_DNS, value) }.commit()
        }

    /** The version code of the QuitLock that last configured the browsers ([BrowserPolicy.repair]), or null before that was kept. */
    var browsersSetBy: Long?
        get() = prefs.getLong(KEY_BROWSERS_SET_BY, 0).takeIf { it != 0L }
        set(value) {
            if (value != browsersSetBy) prefs.edit().putLong(KEY_BROWSERS_SET_BY, value ?: 0).commit()
        }

    /**
     * The apps given QuitLock's site list for the pages they show
     * ([AppPagePolicy]), so that a teardown can take it back from one
     * uninstalled since, whose setting Android keeps.
     */
    var pageListApps: Set<String>
        get() = prefs.getStringSet(KEY_PAGE_LIST_APPS, null)?.toSet().orEmpty()
        set(value) {
            if (value == pageListApps) return
            check(prefs.edit().putStringSet(KEY_PAGE_LIST_APPS, value).commit()) { "could not save state" }
        }

    /** What the last background upkeep could not do, or null. Shown on the status screen. */
    var upkeepError: String?
        get() = prefs.getString(KEY_UPKEEP_ERROR, null)
        set(value) {
            prefs.edit().apply { if (value == null) remove(KEY_UPKEEP_ERROR) else putString(KEY_UPKEEP_ERROR, value) }.commit()
        }

    /** Why the last update failed to install, or null. Shown on the status screen. */
    var lastUpdateError: String?
        get() = prefs.getString(KEY_UPDATE_ERROR, null)
        set(value) {
            prefs.edit().apply { if (value == null) remove(KEY_UPDATE_ERROR) else putString(KEY_UPDATE_ERROR, value) }.commit()
        }

    /**
     * An installer session holding a written update, waiting to be
     * committed, or null. Kept on disk so an update is not lost when the
     * process dies before the commit.
     */
    var updateSession: Int?
        get() = if (prefs.contains(KEY_UPDATE_SESSION)) prefs.getInt(KEY_UPDATE_SESSION, 0) else null
        set(value) {
            prefs.edit().apply { if (value == null) remove(KEY_UPDATE_SESSION) else putInt(KEY_UPDATE_SESSION, value) }.commit()
        }

    /**
     * The version code QuitLock's own update path is installing, or null. A
     * start as any other new version was replaced from outside
     * ([org.quitlock.core.VersionChange]).
     */
    var expectedVersionCode: Long?
        get() = if (prefs.contains(KEY_EXPECTED_VERSION)) prefs.getLong(KEY_EXPECTED_VERSION, 0) else null
        set(value) {
            prefs.edit().apply { if (value == null) remove(KEY_EXPECTED_VERSION) else putLong(KEY_EXPECTED_VERSION, value) }.commit()
        }

    /** The version code the app last started as, to notice an installed update. */
    var lastVersionCode: Long?
        get() = if (prefs.contains(KEY_VERSION)) prefs.getLong(KEY_VERSION, 0) else null
        set(value) {
            prefs.edit().apply { if (value == null) remove(KEY_VERSION) else putLong(KEY_VERSION, value) }.commit()
        }

    /**
     * When the open session started (wall clock), or null. Lets a new process
     * log a session the old one did not live to close.
     */
    var sessionOpenedAt: Long?
        get() = if (prefs.contains(KEY_SESSION)) prefs.getLong(KEY_SESSION, 0) else null
        set(value) {
            prefs.edit().apply { if (value == null) remove(KEY_SESSION) else putLong(KEY_SESSION, value) }.commit()
        }

    /** The teardown failure last written to the event log, so a retry is not logged again. */
    var loggedTeardownFailure: String
        get() = prefs.getString(KEY_LOGGED_TEARDOWN, null).orEmpty()
        set(value) {
            prefs.edit().putString(KEY_LOGGED_TEARDOWN, value).commit()
        }

    /** When Private DNS last moved between the DNS filter and its fallback (wall clock), or null ([org.quitlock.core.DnsFailover]). */
    var dnsSwitchedAt: Long?
        get() = if (prefs.contains(KEY_DNS_SWITCHED)) prefs.getLong(KEY_DNS_SWITCHED, 0) else null
        set(value) {
            prefs.edit().apply { if (value == null) remove(KEY_DNS_SWITCHED) else putLong(KEY_DNS_SWITCHED, value) }.commit()
        }

    /** When Private DNS last went back to the DNS filter because the fallback did not help either, or null. */
    var dnsFruitlessAt: Long?
        get() = if (prefs.contains(KEY_DNS_FRUITLESS)) prefs.getLong(KEY_DNS_FRUITLESS, 0) else null
        set(value) {
            prefs.edit().apply { if (value == null) remove(KEY_DNS_FRUITLESS) else putLong(KEY_DNS_FRUITLESS, value) }.commit()
        }

    /** The one-time move off the old default DNS filter has run ([org.quitlock.core.DnsMigration]). */
    var dnsMigrated: Boolean
        get() = prefs.getBoolean(KEY_DNS_MIGRATED, false)
        set(value) {
            prefs.edit().putBoolean(KEY_DNS_MIGRATED, value).commit()
        }

    /** The self-check problems last written to the event log, so a repeat is not logged again. */
    var loggedProblems: String
        get() = prefs.getString(KEY_LOGGED_PROBLEMS, null).orEmpty()
        set(value) {
            prefs.edit().putString(KEY_LOGGED_PROBLEMS, value).commit()
        }

    /**
     * The enrolment. Never throws: a damaged value is salvaged
     * ([StoredEnrolment]), after trying the backup copy kept by [save].
     */
    override fun load(): Enrolment {
        var notice: Pair<String, List<String>>? = null
        val enrolment = synchronized(STATE_LOCK) {
            // One read of everything, so a save landing meanwhile is seen whole or not at all.
            val now = System.currentTimeMillis()
            val main = StoredEnrolment.decode(prefs.all, now)
            if (main.damaged.isEmpty()) return@synchronized main.enrolment
            val copy = StoredEnrolment.decode(backup.all, now)
            val chosen = if (copy.damaged.isEmpty() && !copy.empty) {
                notice = "restored" to main.damaged
                copy.enrolment
            } else {
                // Stored with its marker, so the strict reading lasts until the next enrolment.
                notice = "damaged" to main.damaged
                main.enrolment
            }
            // Writing it back may fail (a full disk); the reading stands
            // either way, and is made again on the next load.
            try {
                writeLocked(chosen)
            } catch (e: RuntimeException) {
                trace.error("could not write back the salvaged enrolment", cause = e)
                notice = notice.let { (step, fields) -> "$step, not saved" to fields }
            }
            chosen
        }
        notice?.let { (step, fields) -> noteDamage(step, fields) }
        return enrolment
    }

    /**
     * One commit, so a crash cannot leave keys from one enrolment with the
     * config of another; then the same into the backup copy, which [load]
     * falls back on if this file is ever damaged.
     */
    override fun save(enrolment: Enrolment) = synchronized(STATE_LOCK) { writeLocked(enrolment) }

    private fun writeLocked(enrolment: Enrolment) {
        val values = StoredEnrolment.encode(enrolment)
        if (!put(prefs.edit(), values).commit()) {
            trace.error("could not save the enrolment (disk full?)")
            error("could not save enrolment")
        }
        // Best effort: the main file is the one that counts.
        if (!put(backup.edit(), values).commit()) trace.warn("could not save the enrolment's backup copy")
    }

    private fun put(editor: android.content.SharedPreferences.Editor, values: Map<String, Any?>) = editor.apply {
        for ((name, value) in values) {
            when (value) {
                null -> remove(name)
                is String -> putString(name, value)
                is Long -> putLong(name, value)
                is Boolean -> putBoolean(name, value)
                else -> error("cannot store ${value::class.simpleName}")
            }
        }
    }

    /** Forget keys, config, sequence number and any pending action, in one commit. Part of teardown. */
    fun clearEnrolment() = synchronized(STATE_LOCK) {
        val editor = put(prefs.edit(), StoredEnrolment.encode(Enrolment()))
        PENDING_KEYS.forEach(editor::remove)
        trace.info("clearing the enrolment and any pending action")
        check(editor.commit()) { "could not clear enrolment" }
        val copy = put(backup.edit(), StoredEnrolment.encode(Enrolment()))
        PENDING_KEYS.forEach(copy::remove)
        copy.commit()
    }

    private fun json(text: String) = CanonicalJson.parse(text.toByteArray(Charsets.UTF_8)) as? Json.Obj

    /**
     * The pending action. Never throws. An unreadable kind loses the action,
     * which only ever loosens: the safe side. An unreadable countdown starts
     * again from its whole delay, or the longest tier.
     */
    override fun loadPending(): Pending? = synchronized(STATE_LOCK) {
        val all = prefs.all
        // No action stored is an answer, never a reason to look at the
        // backup: that could bring back one that was cancelled.
        if (all[KEY_PENDING_KIND] == null) return@synchronized null
        decodePending(all) ?: decodePending(backup.all).also {
            trace.error("stored pending action unreadable", "restored_from_backup" to (it != null), "kind" to all[KEY_PENDING_KIND])
        }?.also { savePendingLocked(it) }
    }

    private fun decodePending(all: Map<String, *>): Pending? {
        val kind = (all[KEY_PENDING_KIND] as? String)?.let(PendingKind::of) ?: return null
        val data = (all[KEY_PENDING_DATA] as? String)?.let { text -> runCatching { json(text) }.getOrNull() } ?: Json.Obj(emptyMap())
        val total = (all[KEY_PENDING_TOTAL] as? Long)?.takeIf { it > 0 } ?: DelayTier.VERY_LONG.millis
        val remaining = all[KEY_PENDING_REMAINING] as? Long
        val wall = all[KEY_PENDING_WALL] as? Long
        val elapsed = all[KEY_PENDING_ELAPSED] as? Long
        val boot = all[KEY_PENDING_BOOT] as? Long
        val countdown = if (remaining != null && wall != null && elapsed != null && boot != null) {
            Countdown(remaining.coerceIn(0, total), wall, elapsed, boot)
        } else {
            Countdown(total, System.currentTimeMillis(), android.os.SystemClock.elapsedRealtime(), -1)
        }
        return Pending(kind, data, total, countdown)
    }

    /** One commit: a countdown is never stored half-updated. */
    override fun savePending(pending: Pending?) = synchronized(STATE_LOCK) { savePendingLocked(pending) }

    private fun savePendingLocked(pending: Pending?) {
        fun write(editor: android.content.SharedPreferences.Editor) = editor.apply {
            if (pending == null) {
                PENDING_KEYS.forEach(::remove)
            } else {
                putString(KEY_PENDING_KIND, pending.kind.wire)
                putString(KEY_PENDING_DATA, String(CanonicalJson.encode(pending.data), Charsets.UTF_8))
                putLong(KEY_PENDING_TOTAL, pending.totalMs)
                putLong(KEY_PENDING_REMAINING, pending.countdown.remainingMs)
                putLong(KEY_PENDING_WALL, pending.countdown.wallMs)
                putLong(KEY_PENDING_ELAPSED, pending.countdown.elapsedMs)
                putLong(KEY_PENDING_BOOT, pending.countdown.bootCount)
            }
        }
        check(write(prefs.edit()).commit()) { "could not save pending action" }
        // The backup only when the action itself changes, not at every
        // checkpoint of its countdown: a backup with more time left is the
        // strict side, and this runs every second while the screen shows.
        val stored = decodePending(backup.all)
        if (stored?.kind != pending?.kind || stored?.data != pending?.data || stored?.totalMs != pending?.totalMs) {
            write(backup.edit()).commit()
        }
    }

    private val backup = appContext.createDeviceProtectedStorageContext()
        .getSharedPreferences("quitlock_state_backup", Context.MODE_PRIVATE)

    /** Log damage once per process and kind, outside the state lock. */
    private fun noteDamage(step: String, fields: List<String>) {
        val key = step + fields
        synchronized(NOTED) { if (!NOTED.add(key)) return }
        trace.error("stored state was damaged", "step" to step, "fields" to fields)
        try {
            Events.get(appContext).record("state", mapOf("step" to Json.Str(step), "fields" to Json.Arr(fields.map { Json.Str(it) })))
        } catch (e: Exception) {
            // Logging must never be why the app cannot start.
        }
    }

    private companion object {
        const val KEY_ARMED = "armed"
        const val KEY_REMOVING = "removing"
        const val KEY_UPKEEP_ERROR = "upkeep_error"
        const val KEY_REMOVED = "removed"
        const val KEY_REMOVED_DNS = "removed_dns_host"
        const val KEY_BROWSERS_SET_BY = "browsers_set_by"
        const val KEY_PAGE_LIST_APPS = "page_list_apps"
        const val KEY_UPDATE_ERROR = "last_update_error"
        const val KEY_UPDATE_SESSION = "update_session"
        const val KEY_VERSION = "last_version_code"
        const val KEY_EXPECTED_VERSION = "expected_version_code"
        const val KEY_LOGGED_PROBLEMS = "logged_problems"
        const val KEY_LOGGED_TEARDOWN = "logged_teardown_failure"
        const val KEY_SESSION = "session_opened_at"
        const val KEY_DNS_SWITCHED = "dns_switched_at"
        const val KEY_DNS_FRUITLESS = "dns_fruitless_at"
        const val KEY_DNS_MIGRATED = "dns_migrated"
        const val KEY_PENDING_KIND = "pending_kind"
        const val KEY_PENDING_DATA = "pending_data"
        const val KEY_PENDING_TOTAL = "pending_total_ms"
        const val KEY_PENDING_REMAINING = "pending_remaining_ms"
        const val KEY_PENDING_WALL = "pending_wall_ms"
        const val KEY_PENDING_ELAPSED = "pending_elapsed_ms"
        const val KEY_PENDING_BOOT = "pending_boot_count"
        /**
         * One lock for this state in the whole process: every StateStore
         * shares the same file, and a load, change and save must not
         * interleave with another's.
         */
        val STATE_LOCK = Any()
        val NOTED = HashSet<String>()
        val PENDING_KEYS = listOf(
            KEY_PENDING_KIND, KEY_PENDING_DATA, KEY_PENDING_TOTAL, KEY_PENDING_REMAINING,
            KEY_PENDING_WALL, KEY_PENDING_ELAPSED, KEY_PENDING_BOOT,
        )
    }
}
