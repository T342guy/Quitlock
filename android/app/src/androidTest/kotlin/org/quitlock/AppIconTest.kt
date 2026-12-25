package org.quitlock

import android.content.ComponentName
import android.content.Intent
import android.content.pm.PackageManager
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The two app icons (docs/src/guide/phone-app.md, "Appearance"): whatever
 * happens, exactly one is on the home screen
 * (docs/src/design/invariants.md, "No stealth"), and it opens QuitLock and
 * carries its Recovery shortcut.
 */
@RunWith(AndroidJUnit4::class)
class AppIconTest {
    private val context get() = Device.context
    private val packages get() = context.packageManager

    private fun alias(name: String) = ComponentName(context.packageName, "org.quitlock.$name")

    private fun turn(name: String, state: Int) = packages.setComponentEnabledSetting(alias(name), state, PackageManager.DONT_KILL_APP)

    /** QuitLock's entries as a home screen finds them. */
    @Suppress("DEPRECATION") // The replacement needs API 33.
    private fun shown(): List<String> = packages.queryIntentActivities(
        Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER).setPackage(context.packageName), 0,
    ).map { it.activityInfo.name.substringAfterLast('.') }

    @Before
    @After
    fun padlock() {
        listOf("PadlockIcon", "StopSignIcon").forEach { turn(it, PackageManager.COMPONENT_ENABLED_STATE_DEFAULT) }
    }

    @Test
    fun oneIconIsOnAsInstalled() {
        assertEquals(listOf("PadlockIcon"), shown())
        assertEquals(AppIcon.PADLOCK, AppIcon.current(context))
    }

    @Test
    fun theIconIsChangedOnTheScreenAndBack() {
        ActivityScenario.launch<AppearanceActivity>(Intent(context, AppearanceActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)).use {
            OnScreen.waitFor(OnScreen.string(R.string.look_stop_sign))
            OnScreen.tapRow(OnScreen.string(R.string.look_stop_sign))
            OnScreen.until("the stop sign is the icon") { shown() == listOf("StopSignIcon") }
            // It opens the same app.
            val entry = packages.getLaunchIntentForPackage(context.packageName)
            assertEquals(alias("StopSignIcon"), entry?.component)
            // After a restart too: upkeep leaves a choice alone.
            Core.get(context).upkeep("AppIconTest")
            assertEquals(listOf("StopSignIcon"), shown())

            OnScreen.tapRow(OnScreen.string(R.string.look_padlock))
            OnScreen.until("the padlock is the icon") { shown() == listOf("PadlockIcon") }
        }
    }

    @Test
    fun upkeepNeverLeavesNoIconOrTwo() {
        turn("PadlockIcon", PackageManager.COMPONENT_ENABLED_STATE_DISABLED)
        assertTrue("none, as after tampering", shown().isEmpty())
        Core.get(context).upkeep("AppIconTest")
        assertEquals(listOf("PadlockIcon"), shown())

        // A change cut short after its first half.
        turn("StopSignIcon", PackageManager.COMPONENT_ENABLED_STATE_ENABLED)
        assertEquals(2, shown().size)
        Core.get(context).upkeep("AppIconTest")
        assertEquals(listOf("StopSignIcon"), shown())
    }

    @Test
    fun bothIconsHaveTheRecoveryShortcut() {
        for (name in listOf("StopSignIcon", "PadlockIcon")) {
            AppIcon.choose(context, if (name == "PadlockIcon") AppIcon.PADLOCK else AppIcon.STOP_SIGN)
            val shortcuts = context.getSystemService(android.content.pm.ShortcutManager::class.java)
            OnScreen.until("the shortcut is on $name") {
                shortcuts.manifestShortcuts.any { it.id == "recovery" && it.isEnabled && it.activity == alias(name) }
            }
        }
    }
}
