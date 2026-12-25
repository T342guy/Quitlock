package org.quitlock

import android.content.Intent
import android.graphics.BitmapFactory
import android.os.Build
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.AppsReply
import org.quitlock.core.Bytes
import org.quitlock.core.CanonicalJson
import org.quitlock.core.Config
import org.quitlock.core.Enrolment
import org.quitlock.core.Frame
import org.quitlock.core.FrameType
import org.quitlock.core.Json
import org.quitlock.core.SecretHasher
import org.quitlock.core.SecretKind
import org.quitlock.core.SessionEnd
import org.quitlock.core.SessionServer
import java.io.ByteArrayOutputStream

/**
 * "Choose apps" and the review on an armed phone (docs/src/guide/phone-app.md,
 * "Choosing apps"): an app is found by its name, nothing changes before the
 * change is approved, blocking applies at once, and allowing waits out the
 * delay.
 */
@RunWith(AndroidJUnit4::class)
class ChooseAppsTest {
    private val core get() = Core.get(Device.context)

    private fun install(app: String) {
        val out = Device.shell("pm install -t $DIR$app.apk")
        check("Success" in out) { "installing $app: $out" }
    }

    private fun suspended(name: String) = Device.dpm.isPackageSuspended(Device.admin, name)

    private fun config() = Config.parse(core.enforcer.store.load().config!!)!!

    @Before
    fun setUp() {
        Device.resetToUnarmed()
        APPS.forEach { Device.shell("pm uninstall $it") }
        install("plain")
        core.enforcer.store.save(
            Enrolment(
                deviceId = Bytes(ByteArray(16) { 5 }),
                ownerKeys = listOf(TestSigner("choose apps test owner").publicKey),
                // Weak on purpose: only the way through the screen is tested.
                ownerSecret = SecretHasher(memoryKib = 1024, iterations = 1).create(SecretKind.PIN, PIN),
                config = Config.DEFAULT.toJson(),
            )
        )
        assertEquals(Enforcer.Result.Ok, Device.arm(core.enforcer))
        // Installed after arming, from an untrusted source: suspended.
        install("hidden")
        core.enforcer.selfCheck()
        assertFalse("there since before arming", suspended(PLAIN))
        assertTrue("installed from the shell", suspended(HIDDEN))
    }

    @After
    fun tearDown() {
        core.processor.cancelPending()
        Device.restore()
        APPS.forEach { Device.shell("pm uninstall $it") }
    }

    private fun open(allowing: Boolean) =
        ActivityScenario.launch<AppsActivity>(AppsActivity.of(Device.context, allowing = allowing).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))

    private fun review(count: Int) = Device.context.resources.getQuantityString(R.plurals.review_changes, count, count)

    /** From the list to the end: review what is chosen, approve it with the phone PIN. */
    private fun send(vararg shown: String) {
        OnScreen.tapButton(review(1))
        OnScreen.waitFor(*shown, OnScreen.string(R.string.propose_send))
        OnScreen.tapButton(OnScreen.string(R.string.propose_send))
        OnScreen.waitFor(OnScreen.string(R.string.propose_change))
        OnScreen.type(PIN)
        OnScreen.tapButton(OnScreen.string(android.R.string.ok))
    }

    @Test
    fun anAppIsBlockedByNameAtOnce() {
        open(allowing = false).use {
            OnScreen.waitFor(OnScreen.string(R.string.apps_choose_title))
            OnScreen.type(PLAIN_NAME)
            OnScreen.waitFor(PLAIN_NAME)
            assertFalse("a suspended app is offered on the other tab", OnScreen.has(HIDDEN_NAME))
            OnScreen.tapRow(PLAIN_NAME)
            OnScreen.waitFor(review(1), OnScreen.string(R.string.review_at_once))
            assertFalse("nothing changes until it is approved", suspended(PLAIN))
            assertEquals(Config.DEFAULT, config())

            send(Device.context.getString(R.string.review_block, PLAIN_NAME), PLAIN, OnScreen.string(R.string.review_now))
            OnScreen.until("blocked") { suspended(PLAIN) }
            assertEquals(setOf(PLAIN), config().appBlocklist)
            assertNull("tightening waits for nothing", core.engine.current())
        }
    }

    @Test
    fun allowingAnAppWaitsOutTheDelay() {
        open(allowing = true).use {
            OnScreen.waitFor(HIDDEN_NAME)
            OnScreen.tapRow(HIDDEN_NAME)
            OnScreen.waitFor(review(1))
            send(Device.context.getString(R.string.review_allow, HIDDEN_NAME), OnScreen.string(R.string.review_loosens))
            OnScreen.until("counting down") { core.engine.current() != null }
            assertTrue("suspended until the delay is over", suspended(HIDDEN))
            assertEquals(Config.DEFAULT, config())
        }
    }

    @Test
    fun choosingLeavesNoTraceInTheLog() {
        fun lines() = Logs.report().lines().count { PLAIN in it || PLAIN_NAME in it }
        val before = lines()
        open(allowing = false).use {
            OnScreen.waitFor(OnScreen.string(R.string.apps_choose_title))
            OnScreen.type(PLAIN_NAME)
            OnScreen.waitFor(PLAIN_NAME)
            OnScreen.tapRow(PLAIN_NAME)
            OnScreen.waitFor(review(1))
            OnScreen.tapButton(review(1))
            OnScreen.waitFor(PLAIN)
        }
        assertEquals("an app QuitLock did not act on is in the log", before, lines())
    }

    @Test
    fun whatIsInstalledIsDescribed() {
        val apps = core.enforcer.apps.choosable(config()).associateBy { it.packageName }
        assertEquals(PLAIN_NAME, apps[PLAIN]?.title)
        assertNull("runs", apps[PLAIN]?.why)
        // Android 10 does not say that the shell installed it, only that no store did.
        val source = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) R.string.source_computer else R.string.source_unknown
        assertEquals(OnScreen.string(source), apps[PLAIN]?.source)
        assertNotNull("cannot be opened, but is suspended", apps[HIDDEN]?.why)
        assertNull("QuitLock is not offered", apps[Device.context.packageName])
    }

    /** What a computer is answered when it sends [requests], the hello first. */
    private fun answers(vararg requests: String): List<Json.Obj> {
        val sent = ByteArrayOutputStream()
        requests.forEach { Frame.write(sent, FrameType.REQUEST, it.toByteArray()) }
        Frame.write(sent, FrameType.BYE)
        val got = ByteArrayOutputStream()
        val end = SessionServer(Links.get(Device.context).backend).serve(sent.toByteArray().inputStream(), got)
        assertEquals(SessionEnd.BYE, end)
        val input = got.toByteArray().inputStream()
        return generateSequence { Frame.read(input) }.map { CanonicalJson.parse(it.body) as Json.Obj }.toList()
    }

    private fun Json.Obj.entry(list: String, name: String): Json.Obj? =
        (this[list] as Json.Arr).items.map { it as Json.Obj }.find { (it["package"] as Json.Str).value == name }

    private fun Json.Obj.text(key: String) = (this[key] as? Json.Str)?.value

    @Test
    fun aComputerThatAsksIsToldTheApps() {
        val self = Device.context.packageName
        val history = Events.lines(Device.context)
        val (hello, apps, icons, status) = answers(
            """{"op":"apps"}""",
            """{"op":"app_icons","packages":["$PLAIN","$HIDDEN","not.installed"]}""",
            """{"op":"status"}""",
        )
        assertEquals("a computer asks only a phone that says it can", Json.Bool(true), hello["apps"])

        assertEquals(PLAIN_NAME, apps.entry("apps", PLAIN)?.text("title"))
        assertNull(apps.entry("apps", PLAIN)?.text("why"))
        assertNotNull(apps.entry("apps", HIDDEN)?.text("why"))
        assertNull("QuitLock is not offered", apps.entry("apps", self))

        val hex = icons.entry("icons", PLAIN)!!.text("png")!!
        val png = Bytes.fromHex(hex, hex.length / 2)!!.toByteArray()
        val picture = BitmapFactory.decodeByteArray(png, 0, png.size)
        assertEquals(AppsReply.ICON_PIXELS to AppsReply.ICON_PIXELS, picture.width to picture.height)
        assertNull(icons.entry("icons", "not.installed"))

        assertEquals("the status names what is suspended", HIDDEN_NAME, status.entry("suspended", HIDDEN)?.text("label"))
        assertNull("and nothing else", status.entry("suspended", PLAIN))
        assertEquals("asking leaves nothing in the history", history, Events.lines(Device.context))
    }

    private companion object {
        const val DIR = "/data/local/tmp/quitlock-testapps/"
        const val PLAIN = "org.quitlock.testapp.plain"
        const val PLAIN_NAME = "QuitLock test app"
        const val HIDDEN = "org.quitlock.testapp.hidden"
        const val HIDDEN_NAME = "QuitLock hidden test app"
        const val PIN = "482915"
        val APPS = listOf(PLAIN, HIDDEN)
    }
}
