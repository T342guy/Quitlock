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

    /**
     * Runs [block] holding the enforcer's policy lock, for a test that changes
     * policy behind QuitLock's back and then runs the self-check. Arming
     * schedules the periodic job, and Android picks when in its first 15
     * minutes it runs, which can be at once (platform facts, item 29); so can
     * upkeep after an install. Their self-check, which takes the same lock,
     * would otherwise repair the change before the test's own one saw it.
     */
    fun <T> holdingPolicy(block: () -> T): T = synchronized(Enforcer.POLICY_LOCK) { block() }

    /** Put an owned device back to UNARMED with no policy, without giving up ownership. */
    fun resetToUnarmed() {
        check(isOwner) { NOT_OWNER }
        // Before taking the policy lock: closing runs upkeep, which takes
        // Core's lock and then the policy lock, so the other way round could
        // deadlock with upkeep running in the background.
        DebugWindow.peek()?.close()
        holdingPolicy { releasePolicy() }
    }

    /** What [resetToUnarmed] undoes, with the policy lock held. */
    private fun releasePolicy() {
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
     * change connectivity). Waits until the change has taken effect. Leaves
     * the switch alone when it is already where the test wants it, so the
     * many teardowns that never went offline cost one connection, not a
     * network restart.
     */
    fun setOffline(offline: Boolean) {
        val airplane = shell("settings get global airplane_mode_on").trim() == "1"
        if (airplane != offline) shell("cmd connectivity airplane-mode " + if (offline) "enable" else "disable")
        val start = System.currentTimeMillis()
        while (System.currentTimeMillis() < start + 60_000) {
            if (resolverReachable() != offline) {
                android.util.Log.i("QuitLockTest", "offline=$offline after ${System.currentTimeMillis() - start} ms")
                return
            }
            Thread.sleep(250)
        }
        error("network did not go " + if (offline) "offline" else "online")
    }

    /**
     * Whether the default DNS filter takes a TCP connection on the Private
     * DNS port: what arming checks (platform facts, item 12), so the same
     * thing a test depends on. Not ping: on GitHub's runners the emulator's
     * pings got no reply even while that connection worked, and each failed
     * teardown waited a minute. The test runs in the app's process, which
     * holds INTERNET for the platform's own check; this code is test-only.
     */
    private fun resolverReachable(): Boolean = try {
        java.net.Socket().use { it.connect(java.net.InetSocketAddress(org.quitlock.core.Defaults.DNS_HOST, 853), 2_000) }
        true
    } catch (_: java.io.IOException) {
        false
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
