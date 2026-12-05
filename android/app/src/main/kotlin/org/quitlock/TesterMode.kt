package org.quitlock

import android.content.Context

/**
 * Tester mode (docs/src/dev/building.md, "Tester mode"): a dev build that
 * behaves as a release build. It keeps adb off while armed, refuses to arm
 * before setup is complete or without a supported browser, and offers only
 * the release ways out on the Leave screen. Instant removal stays in
 * Settings, under Developer tools.
 *
 * A release build has no tester mode: there [on] is always false and
 * [releaseLike] always true, and nothing is read. Settings switches it only
 * while QuitLock is not armed, so an armed phone never changes the rules it
 * runs under. It is kept in device-protected storage, like [StateStore],
 * because the checks after a reboot run before the phone is unlocked.
 * Removal leaves it as it is.
 */
object TesterMode {
    fun on(context: Context): Boolean = BuildConfig.DEBUG && prefs(context).getBoolean(KEY, false)

    /** Whether the release behaviour applies: a release build, or a dev build in tester mode. */
    fun releaseLike(context: Context): Boolean = !BuildConfig.DEBUG || on(context)

    /** Dev builds only; Settings calls this only while QuitLock is not armed. */
    fun set(context: Context, on: Boolean) {
        if (BuildConfig.DEBUG) prefs(context).edit().putBoolean(KEY, on).commit()
    }

    private fun prefs(context: Context) = context.applicationContext.createDeviceProtectedStorageContext()
        .getSharedPreferences("quitlock_tester_mode", Context.MODE_PRIVATE)

    private const val KEY = "on"
}
