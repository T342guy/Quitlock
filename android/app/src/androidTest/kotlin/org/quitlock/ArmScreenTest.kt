package org.quitlock

import android.content.Intent
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.lifecycle.ActivityLifecycleCallback
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.Bytes
import org.quitlock.core.Config
import org.quitlock.core.Enrolment
import org.quitlock.core.Json
import org.quitlock.core.SecretHasher
import org.quitlock.core.SecretKind

/**
 * Arming from its own screen
 * (docs/src/guide/getting-started.md, "Step 7: Arm QuitLock"): only after ARM
 * is typed or the owner's phone PIN is right, and when it cannot be done the
 * screen says why and nothing is enforced.
 */
@RunWith(AndroidJUnit4::class)
class ArmScreenTest {
    private val core get() = Core.get(Device.context)
    private val arm = OnScreen.string(R.string.button_arm)

    private fun enrol(pin: String? = null, config: Json.Obj = Config.DEFAULT.toJson()) = core.enforcer.store.save(
        Enrolment(
            deviceId = Bytes(ByteArray(16) { 6 }),
            ownerKeys = listOf(TestSigner("arm screen test owner").publicKey),
            // Weak on purpose: only the way through the screen is tested.
            ownerSecret = pin?.let { SecretHasher(memoryKib = 1024, iterations = 1).create(SecretKind.PIN, it) },
            config = config,
        )
    )

    private fun open() =
        ActivityScenario.launch<ArmActivity>(Intent(Device.context, ArmActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))

    private val armed get() = core.enforcer.lifecycle == org.quitlock.core.Lifecycle.ARMED

    @Before
    fun setUp() = Device.resetToUnarmed()

    @After
    fun tearDown() = Device.restore()

    @Test
    fun typingArmArmsThePhone() {
        enrol()
        open().use { screen ->
            OnScreen.waitFor(OnScreen.string(R.string.state_unarmed), arm)
            assertFalse("before ARM is typed", OnScreen.usable(arm))
            OnScreen.type("arn")
            assertFalse("a typing mistake", OnScreen.usable(arm))
            OnScreen.type("arm")
            OnScreen.scrollToEnd()
            OnScreen.tapButton(arm)
            OnScreen.waitFor(OnScreen.string(R.string.arm_done))
            assertEquals("the screen says so only once it is", true, armed)
            OnScreen.until("back at the padlock, to see it close") { OnScreen.atTop() }
            // It leaves by itself, for the main screen.
            OnScreen.until("closed") { screen.state == Lifecycle.State.DESTROYED }
        }
    }

    /** Nobody who has just armed is told, even for a moment, that they have not. */
    @Test
    fun theMainScreenSaysSoAtOnce() {
        enrol()
        var first: List<String>? = null
        val back = ActivityLifecycleCallback { activity, stage ->
            if (activity is MainActivity && stage == Stage.RESUMED && first == null) first = OnScreen.wordsIn(activity)
        }
        val intent = Intent(Device.context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        ActivityScenario.launch<MainActivity>(intent).use { screen ->
            OnScreen.waitFor(OnScreen.string(R.string.state_unarmed))
            screen.moveToState(Lifecycle.State.CREATED)
            assertEquals(Enforcer.Result.Ok, Device.arm(core.enforcer))
            val monitor = ActivityLifecycleMonitorRegistry.getInstance()
            InstrumentationRegistry.getInstrumentation().runOnMainSync { monitor.addLifecycleCallback(back) }
            screen.moveToState(Lifecycle.State.RESUMED)
            InstrumentationRegistry.getInstrumentation().runOnMainSync { monitor.removeLifecycleCallback(back) }
        }
        val words = first.orEmpty()
        assertTrue("$words", OnScreen.string(R.string.state_armed) in words && OnScreen.string(R.string.state_unarmed) !in words)
    }

    /** Someone who needs one of them has to know before arming: getting it back afterwards waits out the delay. */
    @Test
    fun everyAppThatWillBeSuspendedIsNamed() {
        val apps = mapOf("vpn" to "QuitLock test VPN", "tabs" to "QuitLock test tabs", "plain" to "QuitLock test app")
        try {
            for (app in apps.keys) Device.shell("pm install -t /data/local/tmp/quitlock-testapps/$app.apk").let { check("Success" in it) { it } }
            enrol()
            open().use { screen ->
                OnScreen.waitFor(OnScreen.string(R.string.arm_enforced))
                var words = ""
                screen.onActivity { words = OnScreen.wordsIn(it).joinToString("\n") }
                assertTrue(words, apps.getValue("vpn") in words)
                assertFalse("an ordinary app is left alone: $words", apps.getValue("plain") in words)
                // A plain dev build suspends no browser; tester mode and a release build do.
                assertEquals(words, TesterMode.releaseLike(Device.context), apps.getValue("tabs") in words)
            }
        } finally {
            for (app in apps.keys) Device.shell("pm uninstall org.quitlock.testapp.$app")
        }
    }

    @Test
    fun aWrongPhonePinDoesNotArm() {
        enrol(pin = PIN)
        open().use {
            OnScreen.waitFor(arm)
            OnScreen.tapButton(arm)
            enter("111111")
            OnScreen.until("told that it is wrong") { OnScreen.hasStart(OnScreen.string(R.string.secret_wrong)) }
            assertFalse(armed)
            OnScreen.tapButton(OnScreen.string(android.R.string.ok))

            OnScreen.until("ready for another try") { OnScreen.usable(arm) }
            OnScreen.tapButton(arm)
            enter(PIN)
            OnScreen.waitFor(OnScreen.string(R.string.arm_done))
            assertEquals(true, armed)
        }
    }

    @Test
    fun whenItFailsTheScreenSaysWhy() {
        // A host that never resolves: the DNS filter cannot be checked.
        val dns = Json.Obj(mapOf("provider_host" to Json.Str("quitlock-test.invalid")))
        enrol(config = Json.Obj(Config.DEFAULT.toJson().fields + ("dns" to dns)))
        open().use {
            OnScreen.waitFor(arm)
            OnScreen.type("ARM")
            OnScreen.tapButton(arm)
            val failed = OnScreen.string(R.string.arm_failed).substringBefore("%")
            OnScreen.until("told why") { OnScreen.hasStart(failed) }
            assertEquals("still open", true, OnScreen.has(OnScreen.string(R.string.state_unarmed)))
            assertFalse("nothing is enforced", armed || Device.dnsLocked)
        }
    }

    private fun enter(pin: String) {
        OnScreen.waitFor(OnScreen.string(R.string.arm_heading), OnScreen.string(R.string.cancel))
        OnScreen.type(pin)
        OnScreen.tapButton(OnScreen.string(android.R.string.ok))
    }

    private companion object {
        const val PIN = "482915"
    }
}
