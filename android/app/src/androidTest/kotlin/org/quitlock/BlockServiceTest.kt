package org.quitlock

import android.content.Intent
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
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
            val choose = OnScreen.string(R.string.block_service_choose)
            OnScreen.waitFor(choose)
            assertTrue("nothing is blocked to begin with", entries.none { OnScreen.has(it) })
            OnScreen.tapButton(choose)
            // Every service is offered.
            OnScreen.waitFor(*Services.KNOWN.map { it.name }.toTypedArray())
            OnScreen.tapRow(service.name)
            OnScreen.waitFor(*entries.toTypedArray())
            val changes = Device.context.resources.getQuantityString(R.plurals.review_changes, entries.size, entries.size)
            OnScreen.waitFor(changes)
        }
        val inForce = Core.get(Device.context).enforcer.store.load().config
        assertEquals("nothing changes until it is approved", Config.DEFAULT, Config.parse(inForce!!))
    }
}
