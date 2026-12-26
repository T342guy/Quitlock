package org.quitlock

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import dev.t342.tracemark.logger
import org.quitlock.core.Lifecycle
import org.quitlock.core.UpdateReminder

/** The developer log (docs/src/dev/debugging.md): the update reminder shown and answered. */
private val trace = logger("UpdateNotice")

/**
 * The weekly reminder to look for a newer QuitLock
 * (docs/src/guide/phone-app.md, "Update reminder"), on a phone that is set up,
 * armed or not: a card on the main screen, and a silent notification from the
 * periodic job if notifications are allowed. It goes online for nothing:
 * [openReleases] hands an address to the browser, when tapped.
 *
 * A dev build cannot update itself, so there it shows in tester mode only.
 */
object UpdateNotice {
    private const val CHANNEL = "updates"
    private const val NOTIFICATION_ID = 3
    private const val RELEASES = "https://github.com/T342guy/Quitlock/releases/latest"

    /** The wall clock, which a device test moves on. */
    internal var nowMs: () -> Long = System::currentTimeMillis

    /** When this version was installed, which starts the week again. */
    fun installedAtMs(context: Context): Long = context.packageManager.getPackageInfo(context.packageName, 0).lastUpdateTime

    /** Whether to remind now, on a phone in state [lifecycle]. */
    fun due(context: Context, lifecycle: Lifecycle): Boolean {
        val prefs = Prefs(context)
        return prefs.updateReminder && lifecycle != Lifecycle.NOT_OWNER && TesterMode.releaseLike(context) &&
            UpdateReminder.due(nowMs(), installedAtMs(context), prefs.updateAnsweredAtMs)
    }

    /** From the periodic job: notify when it is due, once a week until it is answered. */
    fun follow(context: Context, lifecycle: Lifecycle) {
        if (!due(context, lifecycle)) return clear(context)
        val prefs = Prefs(context)
        if (!Countdowns.allowed(context) || !UpdateReminder.due(nowMs(), prefs.updateNotifiedAtMs)) return
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, context.getString(R.string.update_channel), NotificationManager.IMPORTANCE_LOW)
        )
        manager.notify(NOTIFICATION_ID, notification(context))
        prefs.updateNotifiedAtMs = nowMs()
        trace.info("reminded to look for an update", "installed_ms_ago" to nowMs() - installedAtMs(context))
    }

    /** The user wants to be left alone for a week. */
    fun answered(context: Context) {
        Prefs(context).updateAnsweredAtMs = nowMs()
        clear(context)
        trace.debug("update reminder answered")
    }

    fun clear(context: Context) = context.getSystemService(NotificationManager::class.java).cancel(NOTIFICATION_ID)

    /** Opens the page of the newest release in the browser; false if there is none to open it. */
    fun openReleases(context: Context): Boolean = try {
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(RELEASES)))
        true
    } catch (e: ActivityNotFoundException) {
        trace.info("no browser for the release page", "then" to "the address is shown instead")
        false
    }

    private fun notification(context: Context): Notification {
        val open = PendingIntent.getActivity(
            context, 12,
            Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(context.getString(R.string.update_reminder_title))
            .setContentText(context.getString(R.string.update_notice_text, BuildConfig.VERSION_NAME))
            .setContentIntent(open)
            .setAutoCancel(true)
            .build()
    }
}
