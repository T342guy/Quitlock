package org.quitlock.app

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.Build

/**
 * The periodic job (spec section 5.5): applies a pending action that came
 * due, runs the self-check and judges newly installed apps, even when
 * nobody opens the app. Android runs periodic jobs at most every 15 minutes.
 */
class UpkeepJob : JobService() {
    override fun onStartJob(params: JobParameters): Boolean {
        Thread({
            try {
                Core.get(this).upkeep()
            } finally {
                jobFinished(params, false)
            }
        }, "quitlock-job").start()
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean = true

    companion object {
        private const val ID = 1
        private const val PERIOD_MS = 15L * 60 * 1000

        /** Idempotent. The job survives reboots (it is persisted). */
        fun schedule(context: Context) {
            val scheduler = context.getSystemService(JobScheduler::class.java)
            if (scheduler.getPendingJob(ID) != null) return
            scheduler.schedule(
                JobInfo.Builder(ID, ComponentName(context, UpkeepJob::class.java))
                    .setPeriodic(PERIOD_MS)
                    .setPersisted(true)
                    .build()
            )
        }
    }
}

/**
 * Hears about installs while the app's process is alive, so a new app is
 * judged within moments. Android does not deliver these broadcasts to
 * receivers declared in the manifest, so this only works while the process
 * runs; the periodic job covers the rest (docs/VERIFIED.md, item 3).
 */
object PackageWatcher {
    @Volatile
    private var registered = false

    fun register(context: Context, core: Core) {
        if (registered) return
        registered = true
        val filter = IntentFilter().apply {
            addAction(Intent.ACTION_PACKAGE_ADDED)
            addAction(Intent.ACTION_PACKAGE_CHANGED) // an app enabled again
            addDataScheme("package")
        }
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) = core.upkeepSoon()
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            context.registerReceiver(receiver, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            context.registerReceiver(receiver, filter)
        }
    }
}
