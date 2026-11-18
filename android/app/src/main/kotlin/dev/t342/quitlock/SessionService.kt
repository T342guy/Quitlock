package dev.t342.quitlock

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder

/**
 * Runs for exactly as long as a session is open, so Android treats the app
 * as in the foreground and, when the session turned adb on, an adb shell
 * cannot kill it with `am kill` while adb is on (docs/src/dev/platform-facts.md, item 16). It does no work of its own: the
 * session lives in [SessionManager].
 *
 * Its notification says that a session is open. On Android 13 and later the
 * app does not ask for permission to post notifications, so it may not show;
 * the service keeps the app alive either way.
 */
class SessionService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_DISCONNECT) {
            // From the notification. Closing takes the session's lock and may
            // wait on the system, so not on the main thread; the session then
            // stops this service itself.
            val app = applicationContext
            Thread({
                SessionManager.get(app).close()
                // Also when no session was open any more.
                stopSelf(startId)
            }, "quitlock-disconnect").start()
            return START_NOT_STICKY
        }
        createChannel(this)
        val notification = Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_session)
            .setContentTitle(
                getString(if (intent?.getBooleanExtra(EXTRA_ADB, true) != false) R.string.session_notice_adb else R.string.session_notice),
            )
            .setOngoing(true)
            .setContentIntent(
                PendingIntent.getActivity(
                    this, 0,
                    Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
                    PendingIntent.FLAG_IMMUTABLE,
                )
            )
            .addAction(
                Notification.Action.Builder(
                    null,
                    getString(R.string.button_disconnect),
                    PendingIntent.getService(
                        this, 1,
                        Intent(this, SessionService::class.java).setAction(ACTION_DISCONNECT),
                        PendingIntent.FLAG_IMMUTABLE,
                    ),
                ).build()
            )
            .build()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(NOTIFICATION_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
        // A session does not outlive the process, so neither should this.
        return START_NOT_STICKY
    }

    companion object {
        const val CHANNEL = "session"

        /** The session notification's channel; Settings links to its system settings. */
        fun createChannel(context: Context) {
            context.getSystemService(NotificationManager::class.java).createNotificationChannel(
                NotificationChannel(CHANNEL, context.getString(R.string.session_channel), NotificationManager.IMPORTANCE_LOW)
            )
        }
        private const val NOTIFICATION_ID = 1

        private const val EXTRA_ADB = "adb"
        private const val ACTION_DISCONNECT = "dev.t342.quitlock.DISCONNECT"

        /** [adb]: whether USB debugging is on for this session, which the notification says. */
        fun start(context: Context, adb: Boolean) {
            context.startForegroundService(Intent(context, SessionService::class.java).putExtra(EXTRA_ADB, adb))
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, SessionService::class.java))
        }
    }
}
