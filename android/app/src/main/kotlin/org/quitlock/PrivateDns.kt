package org.quitlock

import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Context
import android.os.UserManager
import android.provider.Settings
import dev.t342.tracemark.logger
import org.quitlock.Enforcer.Reason
import org.quitlock.Enforcer.Result
import org.quitlock.core.Hostnames
import org.quitlock.core.Meters

/** Logged as part of enforcement (docs/src/dev/debugging.md, nickname `Enforcer`). */
private val trace = logger("Enforcer")

/**
 * Private DNS, the filter itself (docs/src/design/enforcement.md, "DNS"):
 * set to the filtering host and locked, checked, and released. Part of
 * [Enforcer], which calls it under its policy lock.
 */
internal class PrivateDns(
    private val context: Context,
    private val dpm: DevicePolicyManager,
    private val admin: ComponentName,
) {
    /**
     * Point Private DNS at [host] and lock the setting.
     *
     * The documented call tests the resolver first, from inside this process.
     * That test is the only reason the app holds the INTERNET permission; no
     * other code here opens a network connection.
     *
     * [uncheckedFallback]: when restoring a setting that drifted, a failed
     * test (no network, DNS over TLS blocked) must not leave the phone
     * unfiltered. The settings are then written directly, without the test,
     * which fails closed. Arming never uses the fallback: it should refuse a
     * host that does not work.
     */
    fun apply(host: String, uncheckedFallback: Boolean): Result {
        if (!Hostnames.isValid(host)) {
            trace.error("Private DNS host is not a valid hostname", "host" to host)
            return Result.Failed(Reason.DNS_INVALID_HOST, host)
        }
        trace.info("setting Private DNS", "host" to host, "unchecked_fallback" to uncheckedFallback)

        val checked: Result = try {
            when (val code = Meters.dnsTestTime.time { dpm.setGlobalPrivateDnsModeSpecifiedHost(admin, host) }) {
                DevicePolicyManager.PRIVATE_DNS_SET_NO_ERROR -> Result.Ok
                DevicePolicyManager.PRIVATE_DNS_SET_ERROR_HOST_NOT_SERVING -> Result.Failed(Reason.DNS_NOT_SERVING)
                else -> Result.Failed(Reason.DNS_SETTING_FAILED, "code $code")
            }
        } catch (e: IllegalArgumentException) {
            trace.error("Private DNS: the platform rejected the host", "host" to host, cause = e)
            return Result.Failed(Reason.DNS_INVALID_HOST, e.message)
        } catch (e: SecurityException) {
            // Seen when unaffiliated users or profiles exist.
            trace.warn("Private DNS: documented call refused (other users or profiles?)", cause = e)
            Result.Failed(Reason.DNS_SETTING_FAILED, e.message)
        }

        if (checked != Result.Ok) {
            trace.warn("Private DNS: resolver test failed", "result" to checked, "will_write_directly" to uncheckedFallback)
            if (!uncheckedFallback) return checked
            if (!writeSettings(MODE_HOSTNAME, host)) {
                trace.error("Private DNS: direct write refused too")
                return checked
            }
        }
        if (!inPlace(host)) {
            trace.error("Private DNS: setting did not take effect", "mode" to mode())
            return Result.Failed(Reason.DNS_SETTING_FAILED, "setting did not take effect")
        }
        dpm.addUserRestriction(admin, UserManager.DISALLOW_CONFIG_PRIVATE_DNS)
        trace.info("Private DNS set and locked", "host" to host, "via_resolver_test" to (checked == Result.Ok))
        return Result.Ok
    }

    /** Whether Private DNS is set to [host]. Says nothing of the lock. */
    fun inPlace(host: String): Boolean =
        mode() == MODE_HOSTNAME && Settings.Global.getString(context.contentResolver, PRIVATE_DNS_SPECIFIER) == host

    /** Whether some specific host is set and the setting is locked: what tampering would undo. */
    fun hostSetAndLocked(): Boolean =
        mode() == MODE_HOSTNAME && dpm.getUserRestrictions(admin).getBoolean(UserManager.DISALLOW_CONFIG_PRIVATE_DNS)

    /** The Private DNS host now set, if the mode is a specific host. */
    fun currentHost(): String? {
        if (mode() != MODE_HOSTNAME) return null
        return Settings.Global.getString(context.contentResolver, PRIVATE_DNS_SPECIFIER) ?: ""
    }

    /** Back to automatic, unlocked. May fail while other users exist; teardown goes on regardless. */
    fun release(): Result {
        dpm.clearUserRestriction(admin, UserManager.DISALLOW_CONFIG_PRIVATE_DNS)
        val documented = try {
            dpm.setGlobalPrivateDnsModeOpportunistic(admin) == DevicePolicyManager.PRIVATE_DNS_SET_NO_ERROR
        } catch (e: SecurityException) {
            // Thrown when unaffiliated users exist. Teardown must not be blockable.
            false
        }
        if (!documented) writeSettings(MODE_AUTOMATIC, "")
        val mode = mode()
        trace.info("Private DNS released", "documented_call_ok" to documented, "mode_now" to mode)
        return if (mode == MODE_AUTOMATIC) Result.Ok
        else Result.Failed(Reason.DNS_SETTING_FAILED, "setting did not take effect")
    }

    private fun mode(): String? = Settings.Global.getString(context.contentResolver, PRIVATE_DNS_MODE)

    /**
     * Write the Private DNS settings directly. No resolver test, and not
     * blocked by extra users. Undocumented for these two settings, so it is
     * only ever a fallback; see docs/src/dev/platform-facts.md, item 12.
     */
    private fun writeSettings(mode: String, host: String): Boolean = try {
        dpm.setGlobalSetting(admin, PRIVATE_DNS_SPECIFIER, host)
        dpm.setGlobalSetting(admin, PRIVATE_DNS_MODE, mode)
        true
    } catch (e: SecurityException) {
        trace.warn("Private DNS: writing the settings directly was refused", "mode" to mode, cause = e)
        false
    }

    private companion object {
        // Settings.Global keys; the constants are hidden in the SDK.
        const val PRIVATE_DNS_MODE = "private_dns_mode"
        const val PRIVATE_DNS_SPECIFIER = "private_dns_specifier"
        const val MODE_HOSTNAME = "hostname"
        const val MODE_AUTOMATIC = "opportunistic"
    }
}
