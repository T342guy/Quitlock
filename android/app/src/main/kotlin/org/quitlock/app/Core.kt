package org.quitlock.app

import android.content.Context
import android.os.SystemClock
import android.provider.Settings
import org.quitlock.core.BundleProcessor
import org.quitlock.core.Clock
import org.quitlock.core.DelayEngine
import org.quitlock.core.DelayTier
import org.quitlock.core.Effects
import org.quitlock.core.Pending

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
        },
    )

    /** The delay a keyless action would have to wait right now. */
    val keylessDelayMs: Long
        get() = DelayEngine.keylessDelayMs(enforcer.config.delayTier, enforcer.store.load().partnerKey != null)

    val tier: DelayTier get() = enforcer.config.delayTier

    /**
     * Routine upkeep: apply a pending action whose delay has passed, then
     * verify policy. Called on app open, on a timer while the screen shows,
     * at boot and when a session ends. Returns the action applied, if any.
     */
    fun upkeep(): Pending? {
        val applied = processor.runDue()
        enforcer.selfCheck()
        return applied
    }

    companion object {
        @Volatile
        private var instance: Core? = null

        fun get(context: Context): Core =
            instance ?: synchronized(this) {
                instance ?: Core(context, Enforcer(context), DeviceClock(context.applicationContext)).also { instance = it }
            }
    }
}
