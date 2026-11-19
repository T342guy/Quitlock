package dev.t342.quitlock

import android.content.Context
import android.os.SystemClock
import android.provider.Settings
import dev.t342.quitlock.core.BundleProcessor
import dev.t342.quitlock.core.Bytes
import dev.t342.quitlock.core.Clock
import dev.t342.quitlock.core.DelayEngine
import dev.t342.quitlock.core.DelayTier
import dev.t342.quitlock.core.Effects
import dev.t342.quitlock.core.Pending

/** The phone's real clocks. */
class DeviceClock(private val context: Context) : Clock {
    override fun wallMs() = System.currentTimeMillis()

    /** Includes time spent asleep. */
    override fun elapsedMs() = SystemClock.elapsedRealtime()

    override fun bootCount() = Settings.Global.getInt(context.contentResolver, Settings.Global.BOOT_COUNT, 0).toLong()
}

/**
 * The pieces every entry point shares (screen, session, file import, boot):
 * one enforcer, one delay engine, one bundle processor. One instance per process.
 */
class Core internal constructor(
    context: Context,
    val enforcer: Enforcer,
    clock: Clock,
) {
    val engine = DelayEngine(enforcer.store, clock)

    val updater = Updater(context)

    val processor = BundleProcessor(
        store = enforcer.store,
        lifecycle = { enforcer.lifecycle },
        nowMs = clock::wallMs,
        engine = engine,
        effects = object : Effects {
            override fun enforce() = enforcer.applyConfigChange()
            override fun exit() {
                enforcer.exitAfterDelay()
            }
            override fun checkUpdate(apk: ByteArray) = updater.check(apk)
            override fun stageUpdate(apk: ByteArray) = updater.stage(apk)
            override fun installUpdate(sha256: Bytes) = updater.install(sha256)
            override fun discardUpdate() = updater.discard()
        },
        log = Events.get(context),
        clock = clock,
    )

    /** How long a re-pair waits in partner mode. In solo mode it is immediate. */
    val partnerRePairDelayMs: Long
        get() = DelayEngine.partnerRePairDelayMs(enforcer.config.delayTier)

    val tier: DelayTier get() = enforcer.config.delayTier

    /**
     * Routine upkeep: apply a pending action whose delay has passed, then
     * verify policy, then start an update install that waited for a session
     * to end. Called on app open, on a timer while the screen shows, at boot,
     * after an update and when a session ends. Returns the action applied, if any.
     */
    @Synchronized
    fun upkeep(): Pending? {
        val applied = processor.runDue()
        // A removal that did not finish (a failed step, or the process died part-way).
        enforcer.finishRemoval()
        if (enforcer.store.removed && enforcer.isDeviceOwner) {
            // Set up again since the last removal.
            enforcer.store.removed = false
            enforcer.store.removedDnsHost = null
        }
        enforcer.selfCheck()
        updater.commitIfFree()
        return applied
    }

    /**
     * Run [upkeep] off the caller's thread. Requests that arrive while one is
     * waiting to run are folded into it, so a burst of broadcasts costs one run.
     */
    fun upkeepSoon() {
        if (!queued.compareAndSet(false, true)) return
        background.execute {
            queued.set(false)
            upkeep()
        }
    }

    private val background = java.util.concurrent.Executors.newSingleThreadExecutor()
    private val queued = java.util.concurrent.atomic.AtomicBoolean(false)

    /**
     * Things only the one long-lived instance does: close a session window
     * left open by a process that died mid-session, listen for installs
     * while the process lives, and make sure the periodic job is scheduled.
     */
    private fun startWatching(context: Context) {
        if (!SessionManager.isOpen) {
            SessionManager.closeOrphan(context.applicationContext, enforcer.store)
            enforcer.apps.sessionsClosed(System.currentTimeMillis())
        }
        noteVersion(context)
        PackageWatcher.register(context.applicationContext, this)
        UpkeepJob.schedule(context.applicationContext)
    }

    /** An update installed since the last start is logged once, with the version it brought. */
    private fun noteVersion(context: Context) {
        val now = BuildConfig.VERSION_CODE.toLong()
        val before = enforcer.store.lastVersionCode
        if (before == now) return
        enforcer.store.lastVersionCode = now
        if (before != null) {
            Events.get(context).record(
                "update",
                mapOf("step" to dev.t342.quitlock.core.Json.Str("installed"), "version" to dev.t342.quitlock.core.Json.Str(BuildConfig.VERSION_NAME)),
            )
        }
    }

    companion object {
        @Volatile
        private var instance: Core? = null

        fun get(context: Context): Core =
            instance ?: synchronized(this) {
                instance ?: Core(context, Enforcer(context), DeviceClock(context.applicationContext)).also {
                    instance = it
                    it.startWatching(context)
                }
            }
    }
}
