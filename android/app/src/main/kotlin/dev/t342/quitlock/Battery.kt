package dev.t342.quitlock

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.PowerManager
import android.provider.Settings

/**
 * QuitLock's place on Android's power allowlist ("not optimized" for
 * battery). On it, Doze does not hold back the periodic and after-session
 * jobs, and a background restriction set over adb does not stop them
 * (docs/src/dev/platform-facts.md, item 16).
 *
 * A device owner cannot put itself there; the user agrees once, in a system
 * dialog, before arming. Settings offers no way to take it back for a device
 * owner, so only an adb shell can.
 */
object Battery {
    fun exempt(context: Context): Boolean =
        context.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(context.packageName)

    /** The system dialog that asks the user to exempt QuitLock. */
    // Lint warns against this request in ordinary apps. QuitLock's checks
    // are what keep adb off after a session, so they must not be deferred.
    @SuppressLint("BatteryLife")
    fun request(context: Context): Intent =
        Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.fromParts("package", context.packageName, null))
}
