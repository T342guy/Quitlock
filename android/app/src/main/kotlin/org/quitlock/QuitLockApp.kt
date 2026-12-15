package org.quitlock

import android.app.Application

/**
 * Starts before anything else in the process. It installs the crash record
 * ([Crashes]) first, then logging ([Logs]): nothing that could itself fail
 * belongs here, since a failure here would stop every screen and every
 * connection.
 */
class QuitLockApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Crashes.install(this)
        Logs.install(this)
        // Dev builds: resume a live log stream the developer had started.
        try {
            DevTools.hook?.onAppStart(this)
        } catch (ignored: Throwable) {
        }
    }
}
