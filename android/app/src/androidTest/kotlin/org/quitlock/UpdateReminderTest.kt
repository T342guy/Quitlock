package org.quitlock

import android.Manifest
import android.app.NotificationManager
import android.content.Intent
import android.os.Build
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.Lifecycle
import org.quitlock.core.UpdateReminder

/** The weekly reminder to look for an update (docs/src/guide/phone-app.md, "Update reminder"). */
@RunWith(AndroidJUnit4::class)
class UpdateReminderTest {
    private val context get() = Device.context
    private val prefs = Prefs(Device.context)
    private val installed = UpdateNotice.installedAtMs(Device.context)

    @Before
    fun setUp() {
        Device.resetToUnarmed()
        TesterMode.set(context, true) // A dev build shows it only then.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            Device.shell("pm grant ${context.packageName} ${Manifest.permission.POST_NOTIFICATIONS}")
        }
        forget()
    }

    @After
    fun tearDown() {
        UpdateNotice.nowMs = System::currentTimeMillis
        UpdateNotice.clear(context)
        forget()
        TesterMode.set(context, false)
    }

    private fun forget() {
        prefs.updateReminder = true
        prefs.updateAnsweredAtMs = 0
        prefs.updateNotifiedAtMs = 0
    }

    private fun weeksLater(weeks: Int) {
        UpdateNotice.nowMs = { installed + weeks * UpdateReminder.EVERY_MS + 1 }
    }

    private fun follow() = UpdateNotice.follow(context, Lifecycle.ARMED)

    /** What is in the notifications, once Android has caught up. */
    private fun assertNotified(expected: Boolean) {
        val title = OnScreen.string(R.string.update_reminder_title)
        OnScreen.until("notified: $expected") {
            context.getSystemService(NotificationManager::class.java).activeNotifications
                .any { it.notification.extras.getCharSequence("android.title")?.toString() == title } == expected
        }
    }

    @Test
    fun aWeekAfterTheUpdateItNotifiesOnceUntilTheNextWeek() {
        follow()
        assertNotified(false)

        weeksLater(1)
        follow()
        assertNotified(true)

        // Swiped away, it stays away until another week has passed.
        UpdateNotice.clear(context)
        assertNotified(false)
        follow()
        assertNotified(false)
        weeksLater(2)
        follow()
        assertNotified(true)

        // Turned off in Settings, it goes, and nothing comes back.
        prefs.updateReminder = false
        follow()
        assertNotified(false)
        weeksLater(3)
        follow()
        assertNotified(false)
    }

    @Test
    fun onlyAPhoneThatCanUpdateItselfIsReminded() {
        weeksLater(1)
        assertTrue(UpdateNotice.due(context, Lifecycle.UNARMED))
        assertFalse("not set up", UpdateNotice.due(context, Lifecycle.NOT_OWNER))
        TesterMode.set(context, false)
        assertFalse("a dev build", UpdateNotice.due(context, Lifecycle.ARMED))
    }

    @Test
    fun theMainScreenRemindsUntilItIsAnswered() {
        val title = OnScreen.string(R.string.update_reminder_title)
        val done = OnScreen.string(R.string.update_reminder_done)
        val intent = Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        weeksLater(1)
        follow()
        ActivityScenario.launch<MainActivity>(intent).use {
            OnScreen.waitFor(title, OnScreen.string(R.string.update_reminder_see), done)
            assertTrue(OnScreen.hasStart("You have version ${BuildConfig.VERSION_NAME}"))
            OnScreen.tapButton(done)
            OnScreen.waitUntilGone(title)
        }
        assertNotified(false)
        assertEquals("answered now", UpdateNotice.nowMs(), prefs.updateAnsweredAtMs)
        ActivityScenario.launch<MainActivity>(intent).use {
            OnScreen.waitFor(OnScreen.string(R.string.section_leave))
            assertFalse("not again this week", OnScreen.has(title))
        }
    }
}
