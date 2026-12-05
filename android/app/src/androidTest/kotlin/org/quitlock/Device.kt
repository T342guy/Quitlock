package org.quitlock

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

    fun restricted(key: String): Boolean = context.getSystemService(UserManager::class.java).hasUserRestriction(key)

    val adbOn: Boolean get() = Settings.Global.getInt(context.contentResolver, Settings.Global.ADB_ENABLED, 0) != 0
    val debuggingLocked: Boolean
        get() = context.getSystemService(UserManager::class.java)
            .hasUserRestriction(UserManager.DISALLOW_DEBUGGING_FEATURES)

    /** Put an owned device back to UNARMED with no policy, without giving up ownership. */
    fun resetToUnarmed() {
        check(isOwner) { NOT_OWNER }
        DebugWindow.peek()?.close()
        val store = StateStore(context)
        store.armed = false
        store.removing = false
        store.removed = false
        store.removedDnsHost = null
        store.upkeepError = null
        store.clearEnrolment()
        AppGuard(context) { org.quitlock.core.Config.DEFAULT }.releaseAll()
        dpm.clearUserRestriction(admin, UserManager.DISALLOW_DEBUGGING_FEATURES)
        for (restriction in Enforcer.RESTRICTIONS) dpm.clearUserRestriction(admin, restriction)
        dpm.setUninstallBlocked(admin, context.packageName, false)
        for (name in org.quitlock.core.Browsers.configured) dpm.setApplicationRestrictions(admin, name, android.os.Bundle.EMPTY)
        dpm.setRecommendedGlobalProxy(admin, null)
        dpm.setGlobalSetting(admin, Settings.Global.ADB_ENABLED, "1")
        dpm.clearUserRestriction(admin, UserManager.DISALLOW_CONFIG_PRIVATE_DNS)
        dpm.setGlobalSetting(admin, "private_dns_mode", "opportunistic")
        dpm.setGlobalSetting(admin, "private_dns_specifier", "")
        // What the user agrees to in a system dialog when arming. A detached
        // run has no shell; scripts/emulator-test.sh grants it beforehand.
        if (InstrumentationRegistry.getInstrumentation().uiAutomation != null) {
            shell("cmd deviceidle whitelist +${context.packageName}")
        }
    }

    fun shell(command: String): String {
        val descriptor = InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command)
        return android.os.ParcelFileDescriptor.AutoCloseInputStream(descriptor).use { it.readBytes().decodeToString() }
    }

    /**
     * Airplane mode, through the shell (the app itself has no permission to
     * look at or change connectivity). Waits until the change has taken effect.
     */
    fun setOffline(offline: Boolean) {
        shell("cmd connectivity airplane-mode " + if (offline) "enable" else "disable")
        repeat(40) {
            val reachable = " 0% packet loss" in shell("ping -c 1 -W 1 185.228.168.168")
            if (reachable != offline) return
            Thread.sleep(500)
        }
        error("network did not go " + if (offline) "offline" else "online")
    }

    /** A clock the test moves by hand. Starts at the real time. */
    class TestClock : org.quitlock.core.Clock {
        var wall = System.currentTimeMillis()
        var elapsed = 100_000L
        var boot = 1L
        override fun wallMs() = wall
        override fun elapsedMs() = elapsed
        override fun bootCount() = boot
        fun pass(ms: Long) {
            wall += ms
            elapsed += ms
        }
    }

    /** A Core of its own for a test, with the clock and adb handling the test wants. */
    fun core(manageAdb: Boolean = false, clock: org.quitlock.core.Clock = DeviceClock(context)) =
        Core(context, Enforcer(context, manageAdb), clock)

    const val NOT_OWNER = "The app under test must be device owner. Use scripts/emulator-test.sh."
}
