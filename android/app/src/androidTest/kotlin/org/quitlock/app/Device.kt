package org.quitlock.app

import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Context
import android.os.UserManager
import android.provider.Settings
import androidx.test.platform.app.InstrumentationRegistry

/** Direct views of system state, independent of the Enforcer under test. */
object Device {
    val context: Context get() = InstrumentationRegistry.getInstrumentation().targetContext
    val dpm: DevicePolicyManager get() = context.getSystemService(DevicePolicyManager::class.java)
    val admin: ComponentName get() = ComponentName(context, QuitLockAdminReceiver::class.java)

    val isOwner: Boolean get() = dpm.isDeviceOwnerApp(context.packageName)

    val dnsLocked: Boolean
        get() = context.getSystemService(UserManager::class.java)
            .hasUserRestriction(UserManager.DISALLOW_CONFIG_PRIVATE_DNS)

    val dnsMode: String? get() = Settings.Global.getString(context.contentResolver, "private_dns_mode")
    val dnsHost: String? get() = Settings.Global.getString(context.contentResolver, "private_dns_specifier")

    val adbOn: Boolean get() = Settings.Global.getInt(context.contentResolver, Settings.Global.ADB_ENABLED, 0) != 0
    val debuggingLocked: Boolean
        get() = context.getSystemService(UserManager::class.java)
            .hasUserRestriction(UserManager.DISALLOW_DEBUGGING_FEATURES)

    /** Put an owned device back to UNARMED with no policy, without giving up ownership. */
    fun resetToUnarmed() {
        check(isOwner) { NOT_OWNER }
        SessionManager.get(context).close()
        val store = StateStore(context)
        store.armed = false
        store.clearEnrolment()
        dpm.clearUserRestriction(admin, UserManager.DISALLOW_DEBUGGING_FEATURES)
        dpm.setGlobalSetting(admin, Settings.Global.ADB_ENABLED, "1")
        dpm.clearUserRestriction(admin, UserManager.DISALLOW_CONFIG_PRIVATE_DNS)
        dpm.setGlobalSetting(admin, "private_dns_mode", "opportunistic")
        dpm.setGlobalSetting(admin, "private_dns_specifier", "")
    }

    const val NOT_OWNER = "The app under test must be device owner. Use scripts/emulator-test.sh."
}
