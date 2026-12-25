package org.quitlock

import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import dev.t342.tracemark.logger

/** The developer log (docs/src/dev/debugging.md). */
private val trace = logger("AppIcon")

/**
 * The icon on the home screen, one of two (docs/src/guide/phone-app.md,
 * "Appearance"). Each is a launcher entry of its own in the manifest, an
 * alias of the main screen, and exactly one is on: QuitLock is never without
 * one (docs/src/design/invariants.md, "No stealth"). Which one is on is kept
 * by Android alone, so there is no second record that could differ from it.
 */
enum class AppIcon(private val alias: String, val logo: Int, val launcher: Int) {
    PADLOCK("PadlockIcon", R.drawable.logo, R.mipmap.ic_launcher),
    STOP_SIGN("StopSignIcon", R.drawable.logo_stop_sign, R.mipmap.ic_launcher_stop_sign),
    ;

    private fun component(context: Context) = ComponentName(context.packageName, "org.quitlock.$alias")

    private fun isOn(context: Context) = when (context.packageManager.getComponentEnabledSetting(component(context))) {
        PackageManager.COMPONENT_ENABLED_STATE_ENABLED -> true
        // As in the manifest, where the padlock is on.
        PackageManager.COMPONENT_ENABLED_STATE_DEFAULT -> this == PADLOCK
        else -> false
    }

    private fun turn(context: Context, on: Boolean) = context.packageManager.setComponentEnabledSetting(
        component(context),
        if (on) PackageManager.COMPONENT_ENABLED_STATE_ENABLED else PackageManager.COMPONENT_ENABLED_STATE_DISABLED,
        PackageManager.DONT_KILL_APP,
    )

    companion object {
        /** The icon in use. */
        fun current(context: Context): AppIcon = if (STOP_SIGN.isOn(context)) STOP_SIGN else PADLOCK

        /** Change to [icon]: it is turned on before the other is turned off, so there is never none. */
        fun choose(context: Context, icon: AppIcon) {
            icon.turn(context, on = true)
            entries.filter { it != icon }.forEach { it.turn(context, on = false) }
            trace.info("app icon changed", "icon" to icon.name)
        }

        /**
         * Exactly one icon is on afterwards: with none, the padlock is, and
         * with both, which a change cut short leaves, the stop sign stays.
         * Part of upkeep, so it runs whenever QuitLock starts.
         */
        fun repair(context: Context) {
            val on = entries.filter { it.isOn(context) }
            if (on.size == 1) return
            trace.warn("not exactly one app icon was on", "on" to on.size, "then" to "one is chosen again")
            choose(context, current(context))
        }
    }
}
