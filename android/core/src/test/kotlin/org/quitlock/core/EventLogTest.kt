package org.quitlock.core

import dev.t342.tracemark.Level
import dev.t342.tracemark.assertLogged
import dev.t342.tracemark.captureLogs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class EventLogTest {
    private class MemoryLog : LogStore {
        val lines = mutableListOf<String>()
        override fun lines() = lines.toList()
        override fun append(line: String) {
            lines += line
        }
        override fun keepLast(count: Int) {
            while (lines.size > count) lines.removeAt(0)
        }
    }

    private var now = 1_800_000_000_000L

    private fun entry(line: String) = CanonicalJson.parse(line.toByteArray()) as Json.Obj

    @Test
    fun entriesAreChainedAndVerify() {
        val store = MemoryLog()
        val log = EventLog(store) { now++ }
        log.record("arm", emptyMap())
        log.record("bundle", mapOf("type" to Json.Str("config"), "code" to Json.Str("ok")))
        log.record("pending_done", mapOf("kind" to Json.Str("config")))

        assertEquals(3, store.lines.size)
        assertEquals("0".repeat(64), (entry(store.lines[0])["prev"] as Json.Str).value)
        assertEquals(sha256(store.lines[0].toByteArray()).toHex(), (entry(store.lines[1])["prev"] as Json.Str).value)
        assertEquals(listOf(0L, 1L, 2L), store.lines.map { (entry(it)["i"] as Json.Num).value })
        assertNull(EventLog.verify(store.lines))
        // Each line is canonical, so it hashes the same wherever it is re-read.
        store.lines.forEach { assertEquals(it, String(CanonicalJson.encode(entry(it)))) }
    }

    @Test
    fun aNewInstanceContinuesTheChain() {
        val store = MemoryLog()
        EventLog(store) { now++ }.record("arm", emptyMap())
        EventLog(store) { now++ }.record("teardown", emptyMap())
        assertEquals(1L, (entry(store.lines[1])["i"] as Json.Num).value)
        assertNull(EventLog.verify(store.lines))
    }

    @Test
    fun aTornLastLineDoesNotRestartTheNumbering() {
        val store = MemoryLog()
        EventLog(store) { now++ }.record("arm", emptyMap())
        EventLog(store) { now++ }.record("teardown", emptyMap())
        store.lines += store.lines[1].take(20) // A power cut part-way through a write.
        EventLog(store) { now++ }.record("arm", emptyMap())
        val last = entry(store.lines.last())
        assertEquals(2L, (last["i"] as Json.Num).value)
        assertEquals(sha256(store.lines[1].toByteArray()).toHex(), (last["prev"] as Json.Str).value)
        assertEquals(2, EventLog.verify(store.lines))
    }

    @Test
    fun editsRemovalsAndReorderingAreFound() {
        val store = MemoryLog()
        val log = EventLog(store) { now++ }
        repeat(5) { log.record("session_open", mapOf("n" to Json.Num(it.toLong()))) }
        val good = store.lines.toList()

        assertEquals(2, EventLog.verify(good.toMutableList().apply { this[1] = this[1].replace("\"n\":1", "\"n\":9") }))
        assertEquals(2, EventLog.verify(good.toMutableList().apply { removeAt(2) }))
        assertEquals(1, EventLog.verify(listOf(good[0], good[2], good[1])))
        // A first entry that is not entry 0 starts a valid tail (older entries were trimmed).
        assertNull(EventLog.verify(good.drop(2)))
        assertEquals(0, EventLog.verify(listOf("not json")))
    }

    @Test
    fun theLogIsTrimmedButStaysAChain() {
        val store = MemoryLog()
        val log = EventLog(store) { now++ }
        repeat(EventLog.MAX_ENTRIES + EventLog.TRIM_EVERY.toInt()) { log.record("x", emptyMap()) }
        assertEquals(EventLog.MAX_ENTRIES, store.lines.size)
        assertNull(EventLog.verify(store.lines))
        assertEquals(EventLog.TRIM_EVERY, (entry(store.lines[0])["i"] as Json.Num).value)
    }

    @Test
    fun pagesCoverEverythingOnce() {
        val store = MemoryLog()
        val log = EventLog(store) { now++ }
        repeat(50) { log.record("bundle", mapOf("pad" to Json.Str("x".repeat(100)))) }
        val seen = mutableListOf<String>()
        var from: Long? = 0
        var pages = 0
        while (from != null) {
            val page = log.page(from, maxBytes = 1000)
            seen += page.lines
            from = page.next
            pages++
        }
        assertEquals(store.lines, seen)
        assertTrue(pages > 5)
        assertEquals(0, log.page(1000).lines.size)
        assertEquals(10L, log.page(10).first)
    }

    @Test
    fun everyEntryIsMirroredToTheDeveloperLog() {
        val log = EventLog(MemoryLog()) { now++ }
        val config = Json.Obj(mapOf("dns_host" to Json.Str("dns.example")))
        val records = captureLogs {
            log.record("bundle", mapOf("type" to Json.Str("config"), "code" to Json.Str("ok")))
            log.record("tamper", mapOf("what" to Json.Arr(listOf(Json.Str("proxy")))))
            log.record("config", mapOf("config" to config))
            log.record("update", mapOf("step" to Json.Str("installed"), "version" to Json.Str("1.0.1")))
            log.record("update", mapOf("step" to Json.Str("outside"), "version" to Json.Str("1.0.2")))
        }
        val bundle = records.assertLogged(Level.Info, "history: bundle")
        assertEquals(mapOf("i" to 0L, "type" to "config", "code" to "ok"), bundle.fields.toMap())
        records.assertLogged(Level.Warn, "history: tamper", "what" to "[\"proxy\"]")
        // A whole config only at Debug, not in the Info line.
        assertEquals(mapOf<String, Any?>("i" to 2L), records.assertLogged(Level.Info, "history: config").fields.toMap())
        records.assertLogged(Level.Debug, "history: config in force")
        // An app replaced outside QuitLock's own update stands out; its own does not.
        records.assertLogged(Level.Info, "history: update", "step" to "installed")
        records.assertLogged(Level.Warn, "history: update", "step" to "outside")
    }
}
