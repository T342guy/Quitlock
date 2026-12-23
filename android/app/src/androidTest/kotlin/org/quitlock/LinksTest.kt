package org.quitlock

import android.net.LocalSocket
import android.net.LocalSocketAddress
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

/**
 * Connecting with nothing to tap, and the debugging window, as far as they
 * can be tested with adb left on (as in a dev build). Turning adb off and on
 * is covered by AdbLockTest, which has to run detached.
 */
@RunWith(AndroidJUnit4::class)
class LinksTest {
    private var window: DebugWindow? = null

    @Before
    fun setUp() = Device.resetToUnarmed()

    @After
    fun tearDown() {
        window?.close()
        Device.resetToUnarmed()
    }

    private fun connect(): LocalSocket = LocalSocket().apply {
        connect(LocalSocketAddress(Device.context.packageName + ".session", LocalSocketAddress.Namespace.ABSTRACT))
    }

    @Test
    fun aWakeUpListensAndAPeerThatIsNotAdbIsRefused() {
        val links = Links.get(Device.context)
        links.wake()
        assertTrue(links.busy)
        // This test runs as the app's own UID, not as the shell user.
        connect().use { socket ->
            socket.soTimeout = 3000
            // Refused: the stream ends at once and no hello frame is sent.
            assertEquals(-1, socket.inputStream.read())
        }
        // Still listening for the real one.
        assertTrue(links.busy)
        connect().close()
    }

    @Test
    fun noWindowOpensWhereQuitLockLeavesAdbAlone() {
        // Unarmed: adb is not QuitLock's to turn on.
        window = DebugWindow(Device.context, Device.core(manageAdb = true), 60_000)
        assertFalse(window!!.available)
        assertFalse(window!!.open())
        assertFalse(DebugWindow.isOpen)
    }

    @Test
    fun aWindowOpensClosesAndCanBeReopened() {
        val core = Device.core()
        assertEquals(Enforcer.Result.Ok, Device.arm(core.enforcer))
        window = DebugWindow(Device.context, core, 60_000, evenWithAdbUnmanaged = true)
        val w = window!!
        assertNull(w.remainingMs)

        assertTrue(w.open())
        assertNotNull(w.remainingMs)
        assertTrue(DebugWindow.isOpen)
        assertFalse("a second tap changes nothing", w.open())

        w.close()
        w.close()
        assertNull(w.remainingMs)
        assertFalse(DebugWindow.isOpen)

        assertTrue(w.open())
        assertTrue(DebugWindow.isOpen)
    }

    @Test
    fun theTimeLimitClosesTheWindow() {
        val core = Device.core()
        assertEquals(Enforcer.Result.Ok, Device.arm(core.enforcer))
        window = DebugWindow(Device.context, core, 400, evenWithAdbUnmanaged = true)
        assertTrue(window!!.open())
        Thread.sleep(1500)
        assertFalse(DebugWindow.isOpen)
        assertNull(window!!.remainingMs)
    }
}
