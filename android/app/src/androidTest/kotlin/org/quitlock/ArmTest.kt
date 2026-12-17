package org.quitlock

import android.os.UserManager
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.Defaults
import org.quitlock.core.Lifecycle

/** Needs device owner and network access (the Private DNS call checks the resolver). */
@RunWith(AndroidJUnit4::class)
class ArmTest {
    private lateinit var enforcer: Enforcer

    @Before
    fun setUp() {
        Device.resetToUnarmed()
        enforcer = Enforcer(Device.context)
    }

    @After
    fun tearDown() {
        Device.setOffline(false)
        if (Device.isOwner) Device.resetToUnarmed()
    }

    @Test
    fun ownerStartsUnarmedWithNothingEnforced() {
        assertEquals(Lifecycle.UNARMED, enforcer.lifecycle)
        assertFalse(Device.dnsLocked)
        assertEquals(emptyList<String>(), enforcer.selfCheck())
    }

    @Test
    fun armAppliesAndLocksDns() {
        assertEquals(Enforcer.Result.Ok, enforcer.arm())

        assertEquals(Lifecycle.ARMED, enforcer.lifecycle)
        assertEquals("hostname", Device.dnsMode)
        assertEquals(Defaults.DNS_HOST, Device.dnsHost)
        assertTrue(Device.dnsLocked)
        assertEquals(emptyList<String>(), enforcer.selfCheck())
    }

    @Test
    fun armedStateSurvivesANewEnforcer() {
        assertEquals(Enforcer.Result.Ok, enforcer.arm())
        assertEquals(Lifecycle.ARMED, Enforcer(Device.context).lifecycle)
    }

    @Test
    fun armingTwiceIsRefused() {
        assertEquals(Enforcer.Result.Ok, enforcer.arm())
        assertEquals(Enforcer.Result.Failed(Enforcer.Reason.ALREADY_ARMED), enforcer.arm())
    }

    @Test
    fun teardownIsRefusedWhileArmed() {
        assertEquals(Enforcer.Result.Ok, enforcer.arm())
        assertEquals(Enforcer.Result.Failed(Enforcer.Reason.ARMED), enforcer.teardown())
        assertTrue(Device.isOwner)
        assertTrue(Device.dnsLocked)
    }

    @Test
    fun selfCheckRestoresALiftedLock() {
        assertEquals(Enforcer.Result.Ok, enforcer.arm())
        Device.holdingPolicy {
            Device.dpm.clearUserRestriction(Device.admin, UserManager.DISALLOW_CONFIG_PRIVATE_DNS)
            assertFalse(Device.dnsLocked)
            assertEquals(1, enforcer.selfCheck().size)
        }
        assertTrue(Device.dnsLocked)
        assertEquals(emptyList<String>(), enforcer.selfCheck())
    }

    @Test
    fun selfCheckRestoresChangedDns() {
        assertEquals(Enforcer.Result.Ok, enforcer.arm())
        Device.holdingPolicy {
            Device.dpm.setGlobalSetting(Device.admin, "private_dns_mode", "opportunistic")
            assertEquals("opportunistic", Device.dnsMode)
            assertEquals(1, enforcer.selfCheck().size)
        }
        assertEquals("hostname", Device.dnsMode)
        assertEquals(Defaults.DNS_HOST, Device.dnsHost)
    }

    @Test
    fun armIsRefusedWhenTheResolverCannotBeReached() {
        Device.setOffline(true)
        val result = enforcer.arm()
        assertEquals(Enforcer.Result.Failed(Enforcer.Reason.DNS_NOT_SERVING), result)
        // A failed arm leaves nothing behind.
        assertEquals(Lifecycle.UNARMED, enforcer.lifecycle)
        assertFalse(Device.dnsLocked)
        assertEquals("opportunistic", Device.dnsMode)
    }

    @Test
    fun selfCheckRestoresDnsEvenWhenOffline() {
        assertEquals(Enforcer.Result.Ok, enforcer.arm())
        Device.setOffline(true)
        // The resolver cannot be tested now, and the filter must come back anyway.
        Device.holdingPolicy {
            Device.dpm.setGlobalSetting(Device.admin, "private_dns_mode", "opportunistic")
            assertEquals("opportunistic", Device.dnsMode)
            assertEquals(1, enforcer.selfCheck().size)
        }
        assertEquals("hostname", Device.dnsMode)
        assertEquals(Defaults.DNS_HOST, Device.dnsHost)
        assertTrue(Device.dnsLocked)
    }
}
