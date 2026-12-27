package org.quitlock

import android.content.Intent
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.Bytes
import org.quitlock.core.Config
import org.quitlock.core.Enrolment
import org.quitlock.core.Services

/**
 * "Block a service" in Settings, Protection (docs/src/guide/everyday.md,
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
        val lists = mapOf(R.string.setting_app_blocklist to service.packages, R.string.setting_url_blocklist to service.sites)
        val intent = Intent(Device.context, SettingsActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        ActivityScenario.launch<SettingsActivity>(intent).use {
            OnScreen.openTab(R.string.settings_tab_protection)
            val choose = OnScreen.string(R.string.block_service)
            OnScreen.waitFor(choose)
            assertFalse("nothing is edited yet", OnScreen.has(OnScreen.string(R.string.setting_changed)))
            OnScreen.tapRow(choose)
            // Every service is offered.
            OnScreen.waitFor(*Services.KNOWN.map { it.name }.toTypedArray())
            OnScreen.tapRow(service.name)
            val entries = service.packages.size + service.sites.size
            OnScreen.waitFor(Device.context.resources.getQuantityString(R.plurals.review_changes, entries, entries), OnScreen.string(R.string.setting_changed))
            for ((list, added) in lists) {
                OnScreen.tapRow(OnScreen.string(list))
                OnScreen.waitFor(*added.toTypedArray())
                OnScreen.tapButton(OnScreen.string(R.string.done))
                OnScreen.waitUntilGone(OnScreen.string(R.string.done))
            }
            // The review belongs to this tab alone, and waits there.
            OnScreen.openTab(R.string.settings_tab_app)
            OnScreen.waitUntilGone(Device.context.resources.getQuantityString(R.plurals.review_changes, entries, entries))
        }
        val inForce = Core.get(Device.context).enforcer.store.load().config
        assertEquals("nothing changes until it is approved", Config.DEFAULT, Config.parse(inForce!!))
    }
}
