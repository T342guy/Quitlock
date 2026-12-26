package org.quitlock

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
import dev.t342.tracemark.logger

/** The developer log (docs/src/dev/debugging.md). */
private val trace = logger("UpkeepJob")

/**
 * The periodic job (docs/src/design/enforcement.md, "Self-check"): applies a pending action that came
 * due, runs the self-check and judges newly installed apps, even when
 * nobody opens the app. Then it reports to the group's server, if the phone
 * is in a group ([Circle]). Android runs periodic jobs at most every 15 minutes.
 */
class UpkeepJob : JobService() {
    override fun onStartJob(params: JobParameters): Boolean {
        // Upkeep records its own failures; what reaches Crashes.thread is
        // starting the app's pieces failing. Crashing would only make the
        // next run fail too.
        trace.debug("job started", "job_id" to params.jobId)
        Crashes.thread("quitlock-job") {
            try {
                val core = Core.get(this)
                core.upkeep(if (params.jobId == SESSION_END_ID) "job after a debugging window" else "periodic job")
                core.awaitDnsFallback()
                remind(core)
                // Last: it waits for the network, and nothing above may wait for it.
                Circle.get(this).sync("periodic job")
            } finally {
                jobFinished(params, false)
            }
        }.start()
        return true
    }

    /** The weekly reminder to look for an update, which must not stop what comes after it. */
    private fun remind(core: Core) = try {
        UpdateNotice.follow(this, core.enforcer.lifecycle)
    } catch (e: RuntimeException) {
        trace.warn("the update reminder failed", "then" to "tried again at the next run", cause = e)
    }

    override fun onStopJob(params: JobParameters): Boolean {
        trace.warn("job stopped by the system before it finished; it will be rescheduled", "job_id" to params.jobId)
        return true
    }

    companion object {
        private const val ID = 1
        private const val SESSION_END_ID = 2
        private const val PERIOD_MS = 15L * 60 * 1000

        /** Idempotent. The job survives reboots (it is persisted). */
        fun schedule(context: Context) {
            val scheduler = context.getSystemService(JobScheduler::class.java)
            if (scheduler.getPendingJob(ID) != null) return
            trace.info("scheduling the periodic job", "period_ms" to PERIOD_MS)
            scheduler.schedule(
                JobInfo.Builder(ID, ComponentName(context, UpkeepJob::class.java))
                    .setPeriodic(PERIOD_MS)
                    .setPersisted(true)
                    .build()
            )
        }

        /** Whether the periodic job is scheduled. An adb shell can cancel it. */
        fun scheduled(context: Context): Boolean =
            context.getSystemService(JobScheduler::class.java).getPendingJob(ID) != null

        /**
         * A one-off run just after a debugging window's time limit. If the
         * app's process died meanwhile, nothing in it is left to turn adb
         * off; this run does, without waiting for the periodic job.
         */
        fun scheduleAfterSession(context: Context, limitMs: Long) {
            trace.debug("scheduling a check after the debugging window", "after_ms" to limitMs + SESSION_SLACK_MS)
            context.getSystemService(JobScheduler::class.java).schedule(
                JobInfo.Builder(SESSION_END_ID, ComponentName(context, UpkeepJob::class.java))
                    .setMinimumLatency(limitMs + SESSION_SLACK_MS)
                    .setOverrideDeadline(limitMs + 2 * SESSION_SLACK_MS)
                    .setPersisted(true)
                    .build()
            )
        }

        private const val SESSION_SLACK_MS = 30_000L
    }
}

/**
 * Hears about installs while the app's process is alive, so a new app is
 * judged within moments. Android does not deliver these broadcasts to
 * receivers declared in the manifest, so this only works while the process
 * runs; the periodic job covers the rest (docs/src/dev/platform-facts.md, item 3).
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
            override fun onReceive(context: Context, intent: Intent) {
                trace.debug("package broadcast: checking apps soon", "action" to intent.action)
                core.upkeepSoon()
            }
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            context.registerReceiver(receiver, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            context.registerReceiver(receiver, filter)
        }
    }
}
