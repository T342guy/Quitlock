package org.quitlock

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import dev.t342.tracemark.atMostEvery
import dev.t342.tracemark.logger
import kotlin.time.Duration.Companion.minutes

/** The developer log (docs/src/dev/debugging.md). */
private val trace = logger("LinkService")

/**
 * Keeps the app's process running while it serves a computer ([Links]),
 * holds a [DebugWindow] open, or, in a dev build, sends the live log
 * ([DevToolsHook.liveLogNotice]). A cached process can be frozen or killed,
 * which would leave the CLI without an answer, during a window adb on, or
 * the developer without a log (docs/src/dev/platform-facts.md, item 16).
 * It does no work of its own.
 *
 * Its notification says what is going on. On Android 13 and later it shows
 * only if the user allowed notifications, which the app asks for the sake of
 * countdowns ([Countdowns]); the service keeps the app alive either way.
 */
class LinkService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // Always first: a service started in the foreground must say so
        // promptly, even when it is about to stop again.
        createChannel(this)
        show()
        running = this
        trace.debug(
            "service start", "action" to intent?.action, "window_open" to DebugWindow.isOpen, "links_busy" to Links.peek()?.busy,
            "live_log" to (liveLog() != null),
        )
        if (intent?.action == ACTION_TURN_OFF) {
            trace.info("Turn off debugging tapped in the notification")
            // From the notification. Closing takes locks and waits on the
            // system, so not on the main thread; it updates this service itself.
            val app = applicationContext
            Crashes.thread("quitlock-turn-off") { DebugWindow.peek()?.close() ?: update(app) }.start()
        } else {
            refresh()
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        trace.debug("service destroyed")
        if (running === this) running = null
        requested = false
        super.onDestroy()
    }

    /** Show the current state, or stop when there is nothing left to keep alive. */
    private fun refresh() {
        if (!needed()) {
            trace.info("nothing left to keep alive: stopping the foreground service")
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
            running = null
            requested = false
            return
        }
        show()
    }

    /** Post or update the notification; calling startForeground again only updates it. */
    private fun show() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(NOTIFICATION_ID, notification(this), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } else {
            startForeground(NOTIFICATION_ID, notification(this))
        }
    }

    companion object {
        const val CHANNEL = "session"
        private const val NOTIFICATION_ID = 1
        private const val ACTION_TURN_OFF = "org.quitlock.TURN_OFF_DEBUGGING"

        private val main = Handler(Looper.getMainLooper())

        /** The running service. Touched on the main thread only. */
        private var running: LinkService? = null

        /** A start was asked for and has not arrived yet. Main thread only. */
        private var requested = false

        private fun needed() = DebugWindow.isOpen || Links.peek()?.busy == true || liveLog() != null

        /** Dev builds: the notice while the live log stream is on. Always null in a release build. */
        private fun liveLog(): String? = DevTools.hook?.liveLogNotice

        /** The notification channel; Settings links to its system settings. */
        fun createChannel(context: Context) {
            context.getSystemService(NotificationManager::class.java).createNotificationChannel(
                NotificationChannel(CHANNEL, context.getString(R.string.session_channel), NotificationManager.IMPORTANCE_LOW)
            )
        }

        /**
         * Start, refresh or stop the service to match [Links], [DebugWindow]
         * and the live log stream. Call after any change to one; safe from any thread.
         */
        fun update(context: Context) {
            val app = context.applicationContext
            main.post {
                val service = running
                when {
                    service != null -> service.refresh()
                    needed() && !requested -> {
                        requested = true
                        try {
                            trace.info(
                                "starting the foreground service", "window_open" to DebugWindow.isOpen,
                                "links_busy" to Links.peek()?.busy, "live_log" to (liveLog() != null),
                            )
                            app.startForegroundService(Intent(app, LinkService::class.java))
                        } catch (e: IllegalStateException) {
                            trace.atMostEvery(1.minutes, "fgs-refused")
                                ?.warn("foreground service start refused from the background; the process is less protected", cause = e)
                            // Not allowed from the background on this phone. A device
                            // owner is exempt, so this is a test or an unusual build;
                            // the work goes on, only less protected from being killed.
                            requested = false
                        }
                    }
                }
            }
        }

        private fun notification(context: Context): Notification {
            val window = DebugWindow.isOpen
            val links = Links.peek()
            val liveLog = liveLog()
            val title = when {
                window -> context.getString(R.string.link_notice_debugging)
                links?.connected == true -> context.getString(R.string.link_notice_connected)
                links?.busy != true && liveLog != null -> liveLog
                else -> context.getString(R.string.link_notice_ready)
            }
            val builder = Notification.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(title)
                .setOngoing(true)
                .setContentIntent(
                    PendingIntent.getActivity(
                        context, 0,
                        Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
                        PendingIntent.FLAG_IMMUTABLE,
                    )
                )
            if (window) {
                builder.addAction(
                    Notification.Action.Builder(
                        null,
                        context.getString(R.string.button_debugging_off),
                        PendingIntent.getService(
                            context, 1,
                            Intent(context, LinkService::class.java).setAction(ACTION_TURN_OFF),
                            PendingIntent.FLAG_IMMUTABLE,
                        ),
                    ).build()
                )
            }
            return builder.build()
        }
    }
}
