package org.quitlock.app

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.Lifecycle

/**
 * Gives up device owner, so it must run last and on its own:
 * scripts/emulator-test.sh runs it after everything else.
 */
@RunWith(AndroidJUnit4::class)
class RemovalTest {
    @Test
    fun devRemovalWhileArmedLeavesNothingBehind() {
        assertTrue(Device.NOT_OWNER, Device.isOwner)
        Device.resetToUnarmed()
        val enforcer = Enforcer(Device.context)
        assertEquals(Enforcer.Result.Ok, enforcer.arm())
        assertTrue(Device.dnsLocked)

        val hook = DevRemoval.hook
        assertNotNull("dev builds must have the removal hook", hook)
        assertEquals(Enforcer.Result.Ok, hook!!.removeNow(Device.context))

        assertFalse(Device.isOwner)
        assertEquals(Lifecycle.NOT_OWNER, enforcer.lifecycle)
        assertFalse(Device.dnsLocked)
        assertEquals("opportunistic", Device.dnsMode)
        val left = (Enforcer.RESTRICTIONS + android.os.UserManager.DISALLOW_DEBUGGING_FEATURES).filter(Device::restricted)
        assertEquals("restrictions left behind", emptyList<String>(), left)

        // Running teardown again after it finished is harmless.
        assertEquals(Enforcer.Result.Ok, enforcer.teardown())
    }
}
