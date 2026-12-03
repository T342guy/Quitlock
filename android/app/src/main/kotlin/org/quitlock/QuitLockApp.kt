package org.quitlock

import android.app.Application

/**
 * Starts before anything else in the process. It only installs the crash
 * record ([Crashes]): nothing that could itself fail belongs here, since a
 * failure here would stop every screen and every connection.
 */
class QuitLockApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Crashes.install(this)
    }
}
