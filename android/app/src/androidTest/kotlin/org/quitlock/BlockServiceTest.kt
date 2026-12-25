package org.quitlock

import android.content.Intent
import android.view.View
import android.view.ViewGroup
import android.view.inspector.WindowInspector
import android.widget.Button
import android.widget.ListView
import android.widget.TextView
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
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
import org.quitlock.core.Services

/**
 * "Block a service" in Propose a change (docs/src/guide/everyday.md,
 * "Blocking a service"): choosing one puts its app and its web sites on the
 * lists to review, and changes nothing in force by itself.
 */
@RunWith(AndroidJUnit4::class)
class BlockServiceTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()

    private fun viewsIn(view: View): List<View> =
        listOf(view) + if (view is ViewGroup) (0 until view.childCount).flatMap { viewsIn(view.getChildAt(it)) } else emptyList()

    private fun views(): List<View> = WindowInspector.getGlobalWindowViews().flatMap(::viewsIn)

    private fun texts(): List<String> = views().filterIsInstance<TextView>().map { it.text.toString() }

    private fun text(id: Int) = Device.context.getString(id)

    /** Polls until the screen, built in the background, shows what [shown] looks for. */
    private fun waitFor(what: String, shown: () -> Boolean) {
        val until = System.currentTimeMillis() + 10_000
        while (true) {
            instrumentation.waitForIdleSync()
            var done = false
            instrumentation.runOnMainSync { done = shown() }
            if (done) return
            assertTrue("not on screen: $what", System.currentTimeMillis() < until)
            Thread.sleep(100)
        }
    }

    @Before
    fun setUp() {
        Device.resetToUnarmed()
        Core.get(Device.context).enforcer.store.save(
            Enrolment(
                deviceId = Bytes(ByteArray(16) { 3 }),
                ownerKeys = listOf(TestSigner("block service test owner").publicKey),
                config = Config.DEFAULT.toJson(),
            )
        )
    }

    @After
    fun tearDown() {
        if (Device.isOwner) Device.resetToUnarmed()
    }

    @Test
    fun choosingAServiceAddsItToTheListsToReview() {
        val service = Services.KNOWN.first()
        val entries = service.packages + service.sites
        val intent = Intent(Device.context, ConfigActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        ActivityScenario.launch<ConfigActivity>(intent).use {
            val choose = text(R.string.block_service_choose)
            waitFor(choose) { views().any { it is Button && it.text == choose } }
            instrumentation.runOnMainSync {
                assertTrue("nothing is blocked to begin with", texts().none { it in entries })
                views().first { it is Button && it.text == choose }.performClick()
            }
            waitFor("the chooser") { views().any { it is ListView && it.childCount > 0 } }
            instrumentation.runOnMainSync {
                val list = views().filterIsInstance<ListView>().single()
                assertEquals("every service is offered", Services.KNOWN.size, list.adapter.count)
                list.performItemClick(list.getChildAt(0), 0, list.adapter.getItemId(0))
            }
            waitFor("the new entries: $entries") { texts().containsAll(entries) }
            instrumentation.runOnMainSync {
                assertFalse("the review lists the change", text(R.string.waiting_no_changes) in texts())
            }
        }
        val inForce = Core.get(Device.context).enforcer.store.load().config
        assertEquals("nothing changes until it is approved", Config.DEFAULT, Config.parse(inForce!!))
    }
}
