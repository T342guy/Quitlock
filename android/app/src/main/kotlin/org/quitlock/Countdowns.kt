package org.quitlock

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import dev.t342.tracemark.logger
import org.quitlock.core.CountdownNotice
import org.quitlock.core.Pending

/** The developer log (docs/src/dev/debugging.md): the countdown notification posted and cleared. */
private val trace = logger("Countdowns")

/**
 * The countdown notification (docs/src/guide/phone-app.md, "Notifications").
 * While a loosening change counts down, an ongoing notification says what it
 * is and counts down to it, with **Cancel this change**, which opens the main
 * screen's confirmation. The countdown itself never depends on it: the delay
 * engine tells it of each save through [org.quitlock.core.WatchedPendingStore],
 * which drops whatever this throws.
 *
 * It shows only if the user allowed notifications (asked on Android 13 and
 * later). On the lock screen it names nothing.
 */
object Countdowns {
    const val CHANNEL = "countdowns"
    private const val NOTIFICATION_ID = 2

    /** What the notification shows now (null: none), so a checkpoint every second posts nothing new. */
    private var posted: CountdownNotice? = null

    /** The notification channel; Settings links to its system settings. */
    fun createChannel(context: Context) {
        context.getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CHANNEL, context.getString(R.string.countdown_channel), NotificationManager.IMPORTANCE_LOW)
        )
    }

    /** Whether QuitLock may post notifications: asked for on Android 13 and later, granted at install before. */
    fun allowed(context: Context): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

    /**
     * Show [pending], as of wall-clock time [wallNowMs], or clear the
     * notification when nothing counts down. Once notifications are allowed,
     * the next save (at most a few seconds while a QuitLock screen shows)
     * posts a countdown that is already running.
     */
    @Synchronized
    fun follow(context: Context, pending: Pending?, wallNowMs: Long) {
        val next = CountdownNotice.of(pending, wallNowMs)?.takeIf { allowed(context) }
        if (!CountdownNotice.changed(posted, next)) return
        val manager = context.getSystemService(NotificationManager::class.java)
        if (next == null) {
            manager.cancel(NOTIFICATION_ID)
            posted = null
            trace.debug("countdown notification cleared")
            return
        }
        createChannel(context)
        manager.notify(NOTIFICATION_ID, notification(context.applicationContext, next))
        // Only once it is shown, so a failure is tried again at the next save.
        posted = next
        trace.debug("countdown notification posted", "kind" to next.kind.wire, "remaining_ms" to next.remainingMs)
    }

    private fun notification(context: Context, notice: CountdownNotice): Notification {
        val open = PendingIntent.getActivity(
            context, 10,
            Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE,
        )
        val cancel = PendingIntent.getActivity(
            context, 11,
            Intent(context, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)
                .putExtra(MainActivity.EXTRA_CONFIRM_CANCEL, true),
            PendingIntent.FLAG_IMMUTABLE,
        )
        // What shows on a locked screen: that something counts down, and nothing more.
        val public = Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_hourglass)
            .setContentTitle(context.getString(R.string.countdown_notice_public))
            .build()
        return Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_hourglass)
            .setContentTitle(describePending(context, notice.kind, notice.data))
            .setContentText(context.getString(R.string.countdown_notice_text))
            .setShowWhen(true)
            .setWhen(notice.deadlineMs)
            .setUsesChronometer(true)
            .setChronometerCountDown(true)
            // Gone at the deadline, rather than counting on below zero until the change applies.
            .setTimeoutAfter(notice.remainingMs)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .setPublicVersion(public)
            .setContentIntent(open)
            .addAction(Notification.Action.Builder(null, context.getString(R.string.button_cancel_pending), cancel).build())
            .build()
    }
}
