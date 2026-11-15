package org.quitlock.app

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.Lifecycle
import org.quitlock.core.PendingKind

/**
 * The keyless exit, start to finish. It gives up device owner, so like
 * RemovalTest it runs on its own; scripts/emulator-test.sh restores
 * ownership before it.
 */
@RunWith(AndroidJUnit4::class)
class ExitTest {
    @Test
    fun keylessExitRemovesEverythingOnlyAfterTheDelay() {
        assertTrue(Device.NOT_OWNER, Device.isOwner)
        Device.resetToUnarmed()
        val clock = Device.TestClock()
        val core = Device.core(clock = clock)
        assertEquals(Enforcer.Result.Ok, core.enforcer.arm())

        // No keys are enrolled at all: the exit must still be available.
        val pending = assertNotNullAnd(core.processor.requestKeylessExit())
        // Default config, solo: tier long, 24 hours.
        assertEquals(24L * 60 * 60 * 1000, pending.totalMs)

        clock.pass(pending.totalMs - 1)
        assertNull(core.upkeep())
        assertTrue(Device.isOwner)
        assertEquals(Lifecycle.ARMED, core.enforcer.lifecycle)
        assertTrue(Device.dnsLocked)

        clock.pass(1)
        assertEquals(PendingKind.KEYLESS_EXIT, core.upkeep()?.kind)
        assertFalse(Device.isOwner)
        assertEquals(Lifecycle.NOT_OWNER, core.enforcer.lifecycle)
        assertFalse(Device.dnsLocked)
        assertEquals("opportunistic", Device.dnsMode)
        assertEquals(emptyList<String>(), Enforcer.RESTRICTIONS.filter(Device::restricted))
        assertNull(core.engine.current())
    }

    private fun <T : Any> assertNotNullAnd(value: T?): T {
        assertNotNull(value)
        return value!!
    }
}
