package org.quitlock

import android.content.Intent
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.Bytes
import org.quitlock.core.Config
import org.quitlock.core.Enrolment
import org.quitlock.core.Lifecycle
import org.quitlock.core.SecretCheck
import org.quitlock.core.SecretHasher
import org.quitlock.core.SecretKind

/**
 * The phone's screen lock in place of the owner's phone PIN, through Android's
 * real dialog with a PIN of its own. What it may approve is tested without a
 * phone (android/core, ScreenLockProofTest); a finger on a real sensor is in
 * docs/src/dev/manual-checks.md.
 */
@RunWith(AndroidJUnit4::class)
class ScreenLockTest {
    private val core get() = Core.get(Device.context)
    private val isOn get() = core.processor.people().ownerScreenLock
    private val armed get() = core.enforcer.lifecycle == Lifecycle.ARMED
    private val arm = OnScreen.string(R.string.button_arm)

    /** The phone's PIN now, so that it can always be taken away again. */
    private var phonePin: String? = null

    @Before
    fun setUp() {
        Device.resetToUnarmed()
        assumeTrue("the phone has a screen lock this test did not set", !ScreenLock.isSet(Device.context))
        setPhonePin(FIRST)
        core.enforcer.store.save(
            Enrolment(
                deviceId = Bytes(ByteArray(16) { 9 }),
                ownerKeys = listOf(TestSigner("screen lock test owner").publicKey),
                // Weak on purpose: only the way through the screen is tested.
                ownerSecret = SecretHasher(memoryKib = 1024, iterations = 1).create(SecretKind.PIN, OWNER_PIN),
                config = Config.DEFAULT.toJson(),
            )
        )
    }

    @After
    fun tearDown() {
        clearPhonePin()
        Device.restore()
    }

    @Test
    fun turningItOnTakesThePhonePin() {
        openExtras().use {
            for ((pin, on) in listOf("111111" to false, OWNER_PIN to true)) {
                OnScreen.tapRow(TURN_ON)
                OnScreen.waitFor(OnScreen.string(R.string.screen_lock_message))
                OnScreen.tapButton(OnScreen.string(R.string.screen_lock_action))
                type(TURN_ON, pin)
                if (on) OnScreen.until("on") { isOn }
                else {
                    OnScreen.until("told that it is wrong") { OnScreen.hasStart(OnScreen.string(R.string.secret_wrong)) }
                    OnScreen.tapButton(OnScreen.string(android.R.string.ok))
                    OnScreen.waitUntilGone(OnScreen.string(android.R.string.ok))
                }
                assertEquals(on, isOn)
            }
            // The switch shows it once the phone has been read again; a tap before that would ask to turn it on.
            OnScreen.until("the switch is on") { OnScreen.switchedOn(TURN_ON) }
            OnScreen.tapRow(TURN_ON)
            OnScreen.until("off") { !isOn }
        }
    }

    /** Someone looking for it finds it, and is told what it needs. */
    @Test
    fun withoutAPhonePinItSaysWhereThatComesFrom() {
        val store = core.enforcer.store
        store.save(store.load().copy(ownerSecret = null))
        openExtras().use {
            OnScreen.tapRow(TURN_ON)
            OnScreen.waitFor(OnScreen.string(R.string.owner_secret_how_message))
            assertFalse(isOn)
        }
    }

    @Test
    fun itArmsThePhone() {
        turnOn()
        open(ArmActivity::class.java).use {
            OnScreen.waitFor(OnScreen.string(R.string.review_asks_screen_lock))
            OnScreen.tapButton(arm)
            awaitDialog()
            assertFalse("before it is confirmed", armed)
            enterPhonePin(FIRST)
            OnScreen.waitFor(OnScreen.string(R.string.arm_done))
            assertTrue(armed)
        }
    }

    /** The PIN always works, whatever happens to Android's dialog. */
    @Test
    fun cancelledItAsksForThePhonePin() {
        turnOn()
        open(ArmActivity::class.java).use {
            OnScreen.waitFor(arm)
            OnScreen.tapButton(arm)
            awaitDialog()
            leaveDialog()
            assertFalse(armed)
            type(OnScreen.string(R.string.arm_heading), OWNER_PIN)
            OnScreen.waitFor(OnScreen.string(R.string.arm_done))
            assertTrue(armed)
        }
    }

    @Test
    fun itApprovesTheRemovalOfThePhonePinAndEndsWithIt() {
        turnOn()
        open(PeopleActivity::class.java).use {
            OnScreen.waitFor(OnScreen.string(R.string.owner_secret_remove))
            OnScreen.tapButton(OnScreen.string(R.string.owner_secret_remove))
            OnScreen.waitFor(OnScreen.string(R.string.secret_remove_message))
            OnScreen.tapButton(OnScreen.string(R.string.secret_remove))
            awaitDialog()
            enterPhonePin(FIRST)
            OnScreen.waitFor(OnScreen.string(R.string.owner_secret_how))
            assertNull(core.enforcer.store.load().ownerSecret)
            assertFalse(isOn)
        }
    }

    /** Whoever takes the lock away and sets their own is not the owner; changing it takes knowing it. */
    @Test
    fun itHoldsForAChangedLockButNotForANewOne() {
        turnOn()
        setPhonePin(SECOND)
        assertTrue("changed with the old PIN", ScreenLock.on(core))

        clearPhonePin()
        setPhonePin(FIRST)
        open(ArmActivity::class.java).use {
            OnScreen.waitFor(arm)
            OnScreen.tapButton(arm)
            OnScreen.waitFor(OnScreen.string(R.string.arm_heading), OnScreen.string(R.string.cancel))
            assertFalse("QuitLock's own panel, and the setting is off", isOn)
        }
        turnOn()
        assertTrue("turned on again with the new lock", ScreenLock.on(core))
    }

    @Test
    fun aPhoneWithoutAScreenLockCannotTurnItOn() {
        clearPhonePin()
        assertNull(ScreenLock.turnOn(core, OWNER_PIN))
        assertFalse(isOn)
        openExtras().use {
            OnScreen.tapRow(TURN_ON)
            OnScreen.waitFor(OnScreen.string(R.string.screen_lock_none))
        }
    }

    private fun turnOn() = assertEquals(SecretCheck.Right, ScreenLock.turnOn(core, OWNER_PIN))

    private fun <T : QuitLockActivity> open(screen: Class<T>) =
        ActivityScenario.launch<T>(Intent(Device.context, screen).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))

    /** Settings, Extras, once it has read the phone. */
    private fun openExtras() = open(SettingsActivity::class.java).also {
        OnScreen.openTab(R.string.settings_tab_extras)
        OnScreen.waitFor(TURN_ON, OnScreen.string(R.string.group_settings_detail))
    }

    /** On QuitLock's own panel, headed [title]. */
    private fun type(title: String, pin: String) {
        OnScreen.waitFor(title, OnScreen.string(R.string.cancel))
        OnScreen.type(pin)
        OnScreen.tapButton(OnScreen.string(android.R.string.ok))
    }

    // --- The phone's own PIN, and Android's dialog, which only the shell can reach ---

    private fun setPhonePin(pin: String) {
        Device.shell("locksettings set-pin ${phonePin?.let { "--old $it " }.orEmpty()}$pin")
        phonePin = pin
        assertTrue("the phone has a PIN", ScreenLock.isSet(Device.context))
    }

    private fun clearPhonePin() {
        phonePin?.let { Device.shell("locksettings clear --old $it") }
        phonePin = null
        assertFalse("the phone has no PIN left", ScreenLock.isSet(Device.context))
    }

    private fun quitLockInFront(): Boolean? = Device.shell("dumpsys window").lines()
        .firstOrNull { "mCurrentFocus=Window" in it }?.contains("org.quitlock")

    private fun awaitDialog() {
        OnScreen.until("asked by Android") { quitLockInFront() == false }
        Thread.sleep(1_000) // It slides in, and takes no typing before that.
    }

    private fun enterPhonePin(pin: String) {
        Device.shell("input text $pin")
        Device.shell("input keyevent ENTER")
    }

    /** Back, twice where the first one only closes the keyboard. */
    private fun leaveDialog() {
        repeat(3) {
            Device.shell("input keyevent BACK")
            repeat(20) {
                if (quitLockInFront() == true) return
                Thread.sleep(100)
            }
        }
        error("Android's dialog did not close")
    }

    private companion object {
        val TURN_ON = OnScreen.string(R.string.screen_lock_turn_on)
        const val OWNER_PIN = "482915"
        const val FIRST = "1234"
        const val SECOND = "5678"
    }
}
