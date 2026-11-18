package org.quitlock.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder

/**
 * Runs for exactly as long as a session is open, so Android treats the app
 * as in the foreground and, when the session turned adb on, an adb shell
 * cannot kill it with `am kill` while adb is on (docs/VERIFIED.md, item 16). It does no work of its own: the
 * session lives in [SessionManager].
 *
 * Its notification says that a session is open. On Android 13 and later the
 * app does not ask for permission to post notifications, so it may not show;
 * the service keeps the app alive either way.
 */
class SessionService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, getString(R.string.session_channel), NotificationManager.IMPORTANCE_LOW)
        )
        val notification = Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_session)
            .setContentTitle(
                getString(if (intent?.getBooleanExtra(EXTRA_ADB, true) != false) R.string.session_notice_adb else R.string.session_notice),
            )
            .setOngoing(true)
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
        private const val CHANNEL = "session"
        private const val NOTIFICATION_ID = 1

        private const val EXTRA_ADB = "adb"

        /** [adb]: whether USB debugging is on for this session, which the notification says. */
        fun start(context: Context, adb: Boolean) {
            context.startForegroundService(Intent(context, SessionService::class.java).putExtra(EXTRA_ADB, adb))
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, SessionService::class.java))
        }
    }
}
