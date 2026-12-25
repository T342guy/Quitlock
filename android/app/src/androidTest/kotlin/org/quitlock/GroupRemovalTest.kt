package org.quitlock

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.circle.protocol.Ask
import org.quitlock.circle.protocol.ServerReply
import org.quitlock.core.Bytes
import org.quitlock.core.Enrolment

/**
 * Removing QuitLock from a phone in a group whose server hangs: the removal
 * neither waits for the server nor leaves anything of the group behind, and
 * the server is still told. Gives up device owner, so it runs on its own.
 */
@RunWith(AndroidJUnit4::class)
class GroupRemovalTest {
    private val server = GroupServer()

    @After
    fun tearDown() = server.close()

    @Test
    fun theRemovalForgetsTheGroupAndDoesNotWaitForItsServer() {
        assertTrue(Device.NOT_OWNER, Device.isOwner)
        Device.resetToUnarmed()
        val core = Core.get(Device.context)
        val owner = TestSigner("group removal test owner")
        core.enforcer.store.save(Enrolment(deviceId = Bytes(ByteArray(16) { 6 }), ownerKeys = listOf(owner.publicKey)))
        CircleStore(Device.context) {}.save(null)
        val circle = Circle.get(Device.context)
        assertTrue(circle.join(server.address, "Sam") is ServerReply.Asked)

        server.raw = { Thread.sleep(60_000) }
        val start = System.nanoTime()
        assertEquals(Enforcer.Result.Ok, core.teardown())
        val took = (System.nanoTime() - start) / 1_000_000
        assertFalse(Device.isOwner)
        assertNull(circle.state)
        assertNull(core.enforcer.store.load().deviceId)
        assertTrue("the removal took $took ms, so it may have waited for the server", took < 20_000)

        // Told from a thread of its own.
        val until = System.currentTimeMillis() + 5_000
        while (server.asks.lastOrNull() != Ask.Leave && System.currentTimeMillis() < until) Thread.sleep(50)
        assertEquals(Ask.Leave, server.asks.last())
    }
}
