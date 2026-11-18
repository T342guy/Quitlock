package dev.t342.quitlock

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
 * Session behaviour that can be tested with adb left on (as in a dev build).
 * Turning adb off and on is covered by AdbLockTest, which has to run detached.
 */
@RunWith(AndroidJUnit4::class)
class SessionTest {
    private lateinit var session: SessionManager

    private fun manager(limitMs: Long?) =
        SessionManager(Device.context, Device.core(manageAdb = false), limitMs).also { session = it }

    @Before
    fun setUp() = Device.resetToUnarmed()

    @After
    fun tearDown() {
        if (::session.isInitialized) session.close()
        Device.resetToUnarmed()
    }

    private fun connect(): LocalSocket =
        LocalSocket().apply { connect(LocalSocketAddress(session.socketName, LocalSocketAddress.Namespace.ABSTRACT)) }

    @Test
    fun opensAndClosesAndCanBeReopened() {
        manager(60_000)
        assertNull(session.remainingMs)
        assertFalse(SessionManager.isOpen)

        session.open(adb = true)
        assertNotNull(session.remainingMs)
        assertTrue(SessionManager.isOpen)
        session.open(adb = true) // A second tap changes nothing.

        session.close()
        session.close()
        assertNull(session.remainingMs)
        assertFalse(SessionManager.isOpen)

        session.open(adb = true)
        assertTrue(SessionManager.isOpen)
    }

    @Test
    fun aSessionWithoutAdbGetsTheLongerLimit() {
        manager(null)
        session.open(adb = false)
        val left = session.remainingMs!!
        assertTrue("$left", left > SessionManager.ADB_LIMIT_MS && left <= SessionManager.LIMIT_MS)
    }

    @Test
    fun timeLimitEndsTheSession() {
        manager(400)
        session.open(adb = true)
        assertTrue(SessionManager.isOpen)
        Thread.sleep(1500)
        assertFalse(SessionManager.isOpen)
        assertNull(session.remainingMs)
    }

    @Test
    fun aPeerThatIsNotAdbIsRefused() {
        manager(60_000)
        session.open(adb = true)
        // This test runs as the app's own UID, not as the shell user.
        connect().use { socket ->
            socket.soTimeout = 3000
            // Refused: the stream ends at once and no hello frame is sent.
            assertEquals(-1, socket.inputStream.read())
        }
        // A refused peer does not end the session for the real one.
        assertTrue(SessionManager.isOpen)
    }

    @Test
    fun nothingListensWhenNoSessionIsOpen() {
        manager(60_000)
        session.open(adb = true)
        session.close()
        try {
            connect().close()
            throw AssertionError("connected although the session is closed")
        } catch (e: java.io.IOException) {
            // Expected: connection refused.
        }
    }
}
