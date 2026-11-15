package org.quitlock.app

import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Context
import android.os.UserManager
import android.provider.Settings
import org.quitlock.core.Hostnames
import org.quitlock.core.Lifecycle

/**
 * Applies, checks and removes device policy.
 *
 * So far this covers the DNS lock and keeping adb off outside sessions.
 * These calls go to system services and write to disk, so use a worker thread.
 *
 * [manageAdb]: whether adb is kept off while armed. A dev build leaves adb
 * on (spec section 13); tests pass true to exercise the release behaviour.
 */
class Enforcer(context: Context, private val manageAdb: Boolean = !BuildConfig.DEBUG) {
    private val appContext = context.applicationContext
    private val dpm = appContext.getSystemService(DevicePolicyManager::class.java)
    private val admin = ComponentName(appContext, QuitLockAdminReceiver::class.java)
    val store = StateStore(appContext)

    sealed interface Result {
        data object Ok : Result
        data class Failed(val reason: Reason, val detail: String? = null) : Result
    }

    enum class Reason { NOT_OWNER, ALREADY_ARMED, NOT_ENROLLED, DNS_SETTING_FAILED, DNS_INVALID_HOST, ARMED }

    val isDeviceOwner: Boolean
        get() = dpm.isDeviceOwnerApp(appContext.packageName)

    val lifecycle: Lifecycle
        get() = Lifecycle.resolve(isDeviceOwner, store.armed)

    /**
     * Whether the Arm button may be used. A release build needs an owner key
     * and a config first, since those are what later authorise changes. A dev
     * build may arm without them: it can always be removed instantly.
     */
    val canArm: Boolean
        get() = lifecycle == Lifecycle.UNARMED && (store.load().complete || BuildConfig.DEBUG)

    /** UNARMED to ARMED. Nothing is recorded as armed unless every policy was applied. */
    fun arm(): Result {
        when (lifecycle) {
            Lifecycle.NOT_OWNER -> return Result.Failed(Reason.NOT_OWNER)
            Lifecycle.ARMED -> return Result.Failed(Reason.ALREADY_ARMED)
            Lifecycle.UNARMED -> Unit
        }
        if (!canArm) return Result.Failed(Reason.NOT_ENROLLED)

        val dns = applyDns()
        if (dns != Result.Ok) {
            // Leave nothing half-applied behind a failed arm.
            releaseDns()
            return dns
        }
        if (manageAdb) lockAdb()
        store.armed = true
        return Result.Ok
    }

    /** Session start: let adb in. Only meaningful while armed in a build that manages adb. */
    fun openAdbForSession() {
        if (!manageAdb || lifecycle != Lifecycle.ARMED) return
        dpm.clearUserRestriction(admin, UserManager.DISALLOW_DEBUGGING_FEATURES)
        dpm.setGlobalSetting(admin, Settings.Global.ADB_ENABLED, "1")
    }

    /** Session end: adb off again and the restriction back. */
    fun closeAdbAfterSession() {
        if (manageAdb && lifecycle == Lifecycle.ARMED) lockAdb()
    }

    private fun lockAdb() {
        dpm.setGlobalSetting(admin, Settings.Global.ADB_ENABLED, "0")
        dpm.addUserRestriction(admin, UserManager.DISALLOW_DEBUGGING_FEATURES)
    }

    private fun adbLocked(): Boolean =
        Settings.Global.getInt(appContext.contentResolver, Settings.Global.ADB_ENABLED, 0) == 0 &&
            dpm.getUserRestrictions(admin).getBoolean(UserManager.DISALLOW_DEBUGGING_FEATURES)

    /**
     * Verify every policy and re-apply any that drifted. Returns a description
     * of each problem found, empty if all was in place. Does nothing unless armed.
     */
    fun selfCheck(): List<String> {
        if (lifecycle != Lifecycle.ARMED) return emptyList()
        val problems = mutableListOf<String>()

        val host = store.dnsHost
        val dnsInPlace = dnsInPlace(host)
        val lockInPlace = dpm.getUserRestrictions(admin).getBoolean(UserManager.DISALLOW_CONFIG_PRIVATE_DNS)
        if (!dnsInPlace || !lockInPlace) {
            val what = if (!dnsInPlace) "Private DNS was not set to $host" else "Private DNS settings were not locked"
            val fixed = applyDns()
            problems += if (fixed == Result.Ok) "$what (re-applied)" else "$what (could not re-apply: $fixed)"
        }
        // Covers the app having been killed in the middle of a session.
        if (manageAdb && !SessionManager.isOpen && !adbLocked()) {
            lockAdb()
            problems += if (adbLocked()) "USB debugging was on outside a session (turned off)"
            else "USB debugging is on outside a session and could not be turned off"
        }
        return problems
    }

    /**
     * Undo everything, then give up device owner. Allowed only when UNARMED;
     * the armed paths out (delayed exit, dev removal) disarm first.
     * Safe to run again if interrupted.
     */
    fun teardown(): Result {
        if (!isDeviceOwner) return Result.Ok // Nothing left to undo.
        if (store.armed) return Result.Failed(Reason.ARMED)
        val released = releaseDns()
        if (released != Result.Ok) return released
        // adb itself is left as it is; only the lock on it is lifted.
        dpm.clearUserRestriction(admin, UserManager.DISALLOW_DEBUGGING_FEATURES)
        store.clearEnrolment()
        // Deprecated since API 26 as "for testing", but it is the only way to
        // give up device owner without a factory reset. See docs/VERIFIED.md.
        @Suppress("DEPRECATION")
        dpm.clearDeviceOwnerApp(appContext.packageName)
        return Result.Ok
    }

    private fun applyDns(): Result {
        val host = store.dnsHost
        if (!Hostnames.isValid(host)) return Result.Failed(Reason.DNS_INVALID_HOST, host)
        // Not setGlobalPrivateDnsModeSpecifiedHost: that call tests the resolver
        // from inside this process, which needs the INTERNET permission this
        // app must never hold, so it always reports failure here. Writing the
        // two settings does the same job with no check; the result is verified
        // by reading them back. See docs/VERIFIED.md, item 12.
        try {
            dpm.setGlobalSetting(admin, PRIVATE_DNS_SPECIFIER, host)
            dpm.setGlobalSetting(admin, PRIVATE_DNS_MODE, MODE_HOSTNAME)
        } catch (e: SecurityException) {
            return Result.Failed(Reason.DNS_SETTING_FAILED, e.message)
        }
        if (!dnsInPlace(host)) return Result.Failed(Reason.DNS_SETTING_FAILED, "setting did not take effect")
        dpm.addUserRestriction(admin, UserManager.DISALLOW_CONFIG_PRIVATE_DNS)
        return Result.Ok
    }

    private fun dnsInPlace(host: String): Boolean {
        val resolver = appContext.contentResolver
        return Settings.Global.getString(resolver, PRIVATE_DNS_MODE) == MODE_HOSTNAME &&
            Settings.Global.getString(resolver, PRIVATE_DNS_SPECIFIER) == host
    }

    private fun releaseDns(): Result {
        dpm.clearUserRestriction(admin, UserManager.DISALLOW_CONFIG_PRIVATE_DNS)
        // Same route as applyDns. The dedicated call for this
        // (setGlobalPrivateDnsModeOpportunistic) throws when the device has
        // unaffiliated users, and teardown must not be blockable.
        try {
            dpm.setGlobalSetting(admin, PRIVATE_DNS_MODE, MODE_AUTOMATIC)
            dpm.setGlobalSetting(admin, PRIVATE_DNS_SPECIFIER, "")
        } catch (e: SecurityException) {
            return Result.Failed(Reason.DNS_SETTING_FAILED, e.message)
        }
        val mode = Settings.Global.getString(appContext.contentResolver, PRIVATE_DNS_MODE)
        return if (mode == MODE_AUTOMATIC) Result.Ok
        else Result.Failed(Reason.DNS_SETTING_FAILED, "setting did not take effect")
    }

    private companion object {
        // Settings.Global keys. The constants are hidden in the SDK but the
        // names are stable and are on the device owner's allowlist for
        // setGlobalSetting.
        const val PRIVATE_DNS_MODE = "private_dns_mode"
        const val PRIVATE_DNS_SPECIFIER = "private_dns_specifier"
        const val MODE_HOSTNAME = "hostname"
        const val MODE_AUTOMATIC = "opportunistic"
    }
}
