package org.quitlock.app

import android.content.Context
import org.quitlock.core.Defaults

/**
 * Small persistent state. Kept in device-protected storage so it can be read
 * after a reboot before the user unlocks the phone.
 *
 * Nothing about browsing or app use is ever stored here.
 */
class StateStore(context: Context) {
    private val prefs = context.createDeviceProtectedStorageContext()
        .getSharedPreferences("quitlock_state", Context.MODE_PRIVATE)

    var armed: Boolean
        get() = prefs.getBoolean(KEY_ARMED, false)
        set(value) {
            // commit(), not apply(): the flag must be on disk before we report success.
            check(prefs.edit().putBoolean(KEY_ARMED, value).commit()) { "could not save state" }
        }

    /** The filtering resolver. Becomes a config field in milestone 4. */
    val dnsHost: String
        get() = prefs.getString(KEY_DNS_HOST, null) ?: Defaults.DNS_HOST

    /** Whether an owner key and a config are enrolled. Enrolment arrives in milestone 3. */
    val enrolled: Boolean
        get() = false

    private companion object {
        const val KEY_ARMED = "armed"
        const val KEY_DNS_HOST = "dns_host"
    }
}
