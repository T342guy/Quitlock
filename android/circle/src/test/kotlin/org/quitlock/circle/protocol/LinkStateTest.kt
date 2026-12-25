package org.quitlock.circle.protocol

import org.quitlock.core.Bytes
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull

class LinkStateTest {
    private val dana = Leader("p1", "Dana", "Youth pastor", GroupRole.LEADER, Bytes(ByteArray(32) { 9 }))
    private val state = LinkState(
        server = checkNotNull(ServerAddress.parse("group.example:8443")),
        alias = "Sam \"the\" \\ phone",
        seed = Bytes(ByteArray(32) { 5 }),
        joined = true,
        seq = 12,
        group = "Tuesday group",
        leaders = listOf(KnownLeader(dana, "Dan"), KnownLeader(dana.copy(id = "p2", publicKey = null))),
        inbox = listOf(Item("i1", Item.Kind.SUGGESTION, "p1", Bytes(byteArrayOf(1, 2)), "please"), Item("i2", Item.Kind.LOG_REQUEST, null)),
        answers = listOf(Answer("i0", Answer.Step.FAILED, "expired")),
        historyFrom = 40,
        lastSync = 1_800_000_000_000,
        lastError = LinkState.NOT_REACHED,
    )

    @Test
    fun itReadsBackAsItWas() {
        assertEquals(state, LinkState.decode(state.encode()))
        val asked = LinkState(state.server, "Sam", state.seed)
        assertEquals(asked, LinkState.decode(asked.encode()))
        assertEquals(state.joinCode, LinkState.decode(state.encode())?.joinCode)
    }

    @Test
    fun aDamagedOneIsNoneAndNeverThrows() {
        val bytes = state.encode()
        for (length in 0 until bytes.size) assertNull(LinkState.decode(bytes.copyOf(length)), "cut at $length")
        for (at in bytes.indices) LinkState.decode(bytes.copyOf().also { it[at] = (it[at].toInt() xor 4).toByte() })
        val text = String(bytes)
        assertNull(LinkState.decode(text.replace("\"v\":1", "\"v\":2").toByteArray()), "a later version's")
        assertNull(LinkState.decode(text.replace("https:", "http:").toByteArray()), "an address the phone would not call")
    }

    @Test
    fun itsKeyStaysOutOfText() {
        assertFalse(state.seed.toHex() in state.toString())
        assertNotNull(state.leaderWith(checkNotNull(dana.publicKey)))
    }
}
