package org.quitlock.app

import android.content.Context
import org.quitlock.core.Bytes
import org.quitlock.core.CanonicalJson
import org.quitlock.core.Defaults
import org.quitlock.core.Enrolment
import org.quitlock.core.EnrolmentStore
import org.quitlock.core.Json

/**
 * Small persistent state. Kept in device-protected storage so it can be read
 * after a reboot before the user unlocks the phone.
 *
 * Nothing about browsing or app use is ever stored here.
 */
class StateStore(context: Context) : EnrolmentStore {
    private val prefs = context.createDeviceProtectedStorageContext()
        .getSharedPreferences("quitlock_state", Context.MODE_PRIVATE)

    var armed: Boolean
        get() = prefs.getBoolean(KEY_ARMED, false)
        set(value) {
            // commit(), not apply(): the flag must be on disk before we report success.
            check(prefs.edit().putBoolean(KEY_ARMED, value).commit()) { "could not save state" }
        }

    override fun load(): Enrolment {
        fun key(text: String) = checkNotNull(Bytes.fromHex(text, 32)) { "corrupt stored key" }
        return Enrolment(
            deviceId = prefs.getString(KEY_DEVICE_ID, null)?.let { checkNotNull(Bytes.fromHex(it, 16)) },
            ownerKeys = prefs.getString(KEY_OWNER_KEYS, null)?.split(',')?.filter { it.isNotEmpty() }?.map(::key).orEmpty(),
            partnerKey = prefs.getString(KEY_PARTNER_KEY, null)?.let(::key),
            lastSeq = prefs.getLong(KEY_LAST_SEQ, 0),
            config = prefs.getString(KEY_CONFIG, null)?.let { CanonicalJson.parse(it.toByteArray(Charsets.UTF_8)) as Json.Obj },
        )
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
        check(editor.commit()) { "could not save enrolment" }
    }

    /** Forget keys, config and sequence number. Part of teardown. */
    fun clearEnrolment() = save(Enrolment())

    /** The filtering resolver: from the enrolled config, else the default. */
    val dnsHost: String
        get() = ((load().config?.get("dns") as? Json.Obj)?.get("provider_host") as? Json.Str)?.value ?: Defaults.DNS_HOST

    private companion object {
        const val KEY_ARMED = "armed"
        const val KEY_DEVICE_ID = "device_id"
        const val KEY_OWNER_KEYS = "owner_keys"
        const val KEY_PARTNER_KEY = "partner_key"
        const val KEY_LAST_SEQ = "last_seq"
        const val KEY_CONFIG = "config"
    }
}
