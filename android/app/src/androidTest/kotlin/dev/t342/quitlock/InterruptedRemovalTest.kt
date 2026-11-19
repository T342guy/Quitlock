package dev.t342.quitlock

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import dev.t342.quitlock.core.Enrolment
import dev.t342.quitlock.core.Json

/**
 * A removal the process did not live to finish is finished by the next
 * upkeep. Gives up device owner, so like RemovalTest it runs on its own;
 * scripts/emulator-test.sh restores ownership before it.
 */
@RunWith(AndroidJUnit4::class)
class InterruptedRemovalTest {
    @Test
    fun upkeepFinishesARemovalLeftHalfDone() {
        assertTrue(Device.NOT_OWNER, Device.isOwner)
        Device.resetToUnarmed()
        val core = Device.core()
        val store = core.enforcer.store
        store.save(Enrolment(config = dev.t342.quitlock.core.CanonicalJson.parse(CONFIG.toByteArray()) as Json.Obj))
        assertEquals(Enforcer.Result.Ok, core.enforcer.arm())
        assertTrue(Device.dnsLocked)

        // Where an exit stops if the process dies right after disarming.
        store.removing = true
        store.armed = false

        assertNull(core.upkeep())
        assertFalse("still device owner", Device.isOwner)
        assertFalse(Device.dnsLocked)
        assertEquals(emptyList<String>(), Enforcer.RESTRICTIONS.filter(Device::restricted))
        assertFalse(store.removing)
        assertTrue(store.removed)
        assertNull("Private DNS released", store.removedDnsHost)
    }

    private companion object {
        const val CONFIG = """{"apps":{"allowlist":[],"blocklist":[],"browser_allowlist":[],"install_policy":"trusted_installers",""" +
            """"trusted_installers":[]},"chrome":{"disable_incognito":true,"force_safesearch":true,""" +
            """"url_allowlist":[],"url_blocklist":[]},"delay":{"tier":"short"},""" +
            """"dns":{"provider_host":"family-filter-dns.cleanbrowsing.org"},"schema":1}"""
    }
}
