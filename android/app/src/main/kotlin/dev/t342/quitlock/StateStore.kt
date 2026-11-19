package dev.t342.quitlock

import android.content.Context
import dev.t342.quitlock.core.Bytes
import dev.t342.quitlock.core.CanonicalJson
import dev.t342.quitlock.core.Enrolment
import dev.t342.quitlock.core.EnrolmentStore
import dev.t342.quitlock.core.Countdown
import dev.t342.quitlock.core.Json
import dev.t342.quitlock.core.Pending
import dev.t342.quitlock.core.PeopleCodec
import dev.t342.quitlock.core.PendingKind
import dev.t342.quitlock.core.PendingStore

/**
 * Small persistent state. Kept in device-protected storage so it can be read
 * after a reboot before the user unlocks the phone.
 *
 * Nothing about browsing or app use is ever stored here.
 */
class StateStore(context: Context) : EnrolmentStore, PendingStore {
    private val prefs = context.createDeviceProtectedStorageContext()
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

    /** The self-check problems last written to the event log, so a repeat is not logged again. */
    var loggedProblems: String
        get() = prefs.getString(KEY_LOGGED_PROBLEMS, null).orEmpty()
        set(value) {
            prefs.edit().putString(KEY_LOGGED_PROBLEMS, value).commit()
        }

    override fun load(): Enrolment {
        fun key(text: String) = checkNotNull(Bytes.fromHex(text, 32)) { "corrupt stored key" }
        val base = Enrolment(
            deviceId = prefs.getString(KEY_DEVICE_ID, null)?.let { checkNotNull(Bytes.fromHex(it, 16)) },
            ownerKeys = prefs.getString(KEY_OWNER_KEYS, null)?.split(',')?.filter { it.isNotEmpty() }?.map(::key).orEmpty(),
            partnerKey = prefs.getString(KEY_PARTNER_KEY, null)?.let(::key),
            lastSeq = prefs.getLong(KEY_LAST_SEQ, 0),
            config = prefs.getString(KEY_CONFIG, null)?.let(::json),
            awaitingReEnrolment = prefs.getBoolean(KEY_AWAITING, false),
        )
        // Phone secrets are hashes only; never the secret itself.
        return prefs.getString(KEY_PEOPLE, null)?.let { PeopleCodec.decode(json(it), base) } ?: base
    }

    /** One commit, so a crash cannot leave keys from one enrolment with the config of another. */
    override fun save(enrolment: Enrolment) {
        val editor = prefs.edit()
        fun put(name: String, value: String?) = if (value == null) editor.remove(name) else editor.putString(name, value)
        put(KEY_DEVICE_ID, enrolment.deviceId?.toHex())
        put(KEY_OWNER_KEYS, enrolment.ownerKeys.joinToString(",") { it.toHex() }.ifEmpty { null })
        put(KEY_PARTNER_KEY, enrolment.partnerKey?.toHex())
        put(KEY_CONFIG, enrolment.config?.let { String(CanonicalJson.encode(it), Charsets.UTF_8) })
        editor.putLong(KEY_LAST_SEQ, enrolment.lastSeq)
        editor.putBoolean(KEY_AWAITING, enrolment.awaitingReEnrolment)
        put(KEY_PEOPLE, String(CanonicalJson.encode(PeopleCodec.encode(enrolment)), Charsets.UTF_8))
        check(editor.commit()) { "could not save enrolment" }
    }

    /** Forget keys, config, sequence number and any pending action. Part of teardown. */
    fun clearEnrolment() {
        save(Enrolment())
        savePending(null)
    }

    private fun json(text: String) = CanonicalJson.parse(text.toByteArray(Charsets.UTF_8)) as Json.Obj

    override fun loadPending(): Pending? {
        val kind = prefs.getString(KEY_PENDING_KIND, null)?.let(PendingKind::of) ?: return null
        return Pending(
            kind = kind,
            data = json(prefs.getString(KEY_PENDING_DATA, null) ?: "{}"),
            totalMs = prefs.getLong(KEY_PENDING_TOTAL, 0),
            countdown = Countdown(
                remainingMs = prefs.getLong(KEY_PENDING_REMAINING, 0),
                wallMs = prefs.getLong(KEY_PENDING_WALL, 0),
                elapsedMs = prefs.getLong(KEY_PENDING_ELAPSED, 0),
                bootCount = prefs.getLong(KEY_PENDING_BOOT, 0),
            ),
        )
    }

    /** One commit: a countdown is never stored half-updated. */
    override fun savePending(pending: Pending?) {
        val editor = prefs.edit()
        if (pending == null) {
            PENDING_KEYS.forEach(editor::remove)
        } else {
            editor.putString(KEY_PENDING_KIND, pending.kind.wire)
            editor.putString(KEY_PENDING_DATA, String(CanonicalJson.encode(pending.data), Charsets.UTF_8))
            editor.putLong(KEY_PENDING_TOTAL, pending.totalMs)
            editor.putLong(KEY_PENDING_REMAINING, pending.countdown.remainingMs)
            editor.putLong(KEY_PENDING_WALL, pending.countdown.wallMs)
            editor.putLong(KEY_PENDING_ELAPSED, pending.countdown.elapsedMs)
            editor.putLong(KEY_PENDING_BOOT, pending.countdown.bootCount)
        }
        check(editor.commit()) { "could not save pending action" }
    }

    private companion object {
        const val KEY_ARMED = "armed"
        const val KEY_REMOVING = "removing"
        const val KEY_UPKEEP_ERROR = "upkeep_error"
        const val KEY_REMOVED = "removed"
        const val KEY_REMOVED_DNS = "removed_dns_host"
        const val KEY_DEVICE_ID = "device_id"
        const val KEY_OWNER_KEYS = "owner_keys"
        const val KEY_PARTNER_KEY = "partner_key"
        const val KEY_LAST_SEQ = "last_seq"
        const val KEY_CONFIG = "config"
        const val KEY_AWAITING = "awaiting_re_enrolment"
        const val KEY_PEOPLE = "people"
        const val KEY_UPDATE_ERROR = "last_update_error"
        const val KEY_VERSION = "last_version_code"
        const val KEY_LOGGED_PROBLEMS = "logged_problems"
        const val KEY_SESSION = "session_opened_at"
        const val KEY_PENDING_KIND = "pending_kind"
        const val KEY_PENDING_DATA = "pending_data"
        const val KEY_PENDING_TOTAL = "pending_total_ms"
        const val KEY_PENDING_REMAINING = "pending_remaining_ms"
        const val KEY_PENDING_WALL = "pending_wall_ms"
        const val KEY_PENDING_ELAPSED = "pending_elapsed_ms"
        const val KEY_PENDING_BOOT = "pending_boot_count"
        val PENDING_KEYS = listOf(
            KEY_PENDING_KIND, KEY_PENDING_DATA, KEY_PENDING_TOTAL, KEY_PENDING_REMAINING,
            KEY_PENDING_WALL, KEY_PENDING_ELAPSED, KEY_PENDING_BOOT,
        )
    }
}
