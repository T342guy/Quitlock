package org.quitlock

import android.content.Intent
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.Bytes
import org.quitlock.core.Config
import org.quitlock.core.Enrolment
import org.quitlock.core.Json
import org.quitlock.core.PendingKind

/**
 * The main screen of an armed phone with a countdown: it can always be
 * cancelled there (docs/src/design/invariants.md, "Cancel always works"),
 * and only by saying so.
 */
@RunWith(AndroidJUnit4::class)
class HomeScreenTest {
    private val core get() = Core.get(Device.context)

    @Before
    fun setUp() {
        Device.resetToUnarmed()
        core.enforcer.store.save(
            Enrolment(
                deviceId = Bytes(ByteArray(16) { 4 }),
                ownerKeys = listOf(TestSigner("home screen test owner").publicKey),
                config = Config.DEFAULT.toJson(),
            )
        )
        assertEquals(Enforcer.Result.Ok, Device.arm(core.enforcer))
        assertNotNull(core.engine.start(PendingKind.EXIT, Json.Obj(emptyMap()), 12L * 60 * 60 * 1000))
    }

    @After
    fun tearDown() {
        core.processor.cancelPending()
        Device.restore()
    }

    @Test
    fun aCountdownIsCancelledFromTheScreen() {
        val cancel = OnScreen.string(R.string.button_cancel_pending)
        val keep = OnScreen.string(R.string.keep)
        val intent = Intent(Device.context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        ActivityScenario.launch<MainActivity>(intent).use {
            OnScreen.waitFor(OnScreen.string(R.string.state_armed), OnScreen.string(R.string.pending_title), OnScreen.string(R.string.pending_exit), cancel)

            OnScreen.tapButton(cancel)
            OnScreen.waitFor(OnScreen.string(R.string.cancel_pending_title), keep)
            OnScreen.tapButton(keep)
            OnScreen.waitUntilGone(keep)
            assertNotNull("kept: it still counts down", core.engine.current())

            OnScreen.tapButton(cancel)
            OnScreen.waitFor(keep)
            // The sheet's own button, which is the newest one with these words.
            OnScreen.tapButton(cancel)
            OnScreen.waitFor(OnScreen.string(R.string.pending_cancelled))
            assertNull("cancelled at once, with no key", core.engine.current())
            assertEquals("still armed", org.quitlock.core.Lifecycle.ARMED, core.enforcer.lifecycle)
        }
    }
}
