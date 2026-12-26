package org.quitlock

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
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
        assertEquals(Enforcer.Result.Ok, Device.arm(enforcer))
        // Set, so the removal has them to clear.
        enforcer.applyLabels()
        val wifi = WifiStore(Device.context)
        val wifiKey = wifi.publicKey()
        wifi.forgetComputers(1)
        assertTrue(Device.dnsLocked)
        // An app installed through the shell after arming is suspended.
        Device.shell("pm install -t /data/local/tmp/quitlock-testapps/hidden.apk")
        enforcer.selfCheck()
        assertTrue(suspended(HIDDEN))

        val hook = DevRemoval.hook
        assertNotNull("dev builds must have the removal hook", hook)
        assertEquals(Enforcer.Result.Ok, hook!!.removeNow(Device.context))

        assertFalse(Device.isOwner)
        assertEquals(Lifecycle.NOT_OWNER, enforcer.lifecycle)
        assertFalse(Device.dnsLocked)
        assertEquals("opportunistic", Device.dnsMode)
        assertNull("the Wi-Fi link's state is left", wifi.forgetMs)
        assertNotEquals(wifiKey, wifi.publicKey())
        assertFalse("app left suspended", suspended(HIDDEN))
        Device.shell("pm uninstall $HIDDEN")
        val left = (Enforcer.RESTRICTIONS + android.os.UserManager.DISALLOW_DEBUGGING_FEATURES).filter(Device::restricted)
        assertEquals("restrictions left behind", emptyList<String>(), left)

        // Running teardown again after it finished is harmless.
        assertEquals(Enforcer.Result.Ok, enforcer.teardown())
    }

    /** Read through the shell: after removal the app may no longer ask the device policy service. */
    private fun suspended(pkg: String) = "suspended=true" in Device.shell("dumpsys package $pkg")

    private companion object {
        const val HIDDEN = "org.quitlock.testapp.hidden"
    }
}
