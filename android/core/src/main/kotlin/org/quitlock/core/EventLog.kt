package org.quitlock.core

import dev.t342.tracemark.Level
import dev.t342.tracemark.logger

/**
 * Every event-log entry is also written to the developer log
 * (docs/src/dev/debugging.md), so the log reads as one story. A config is
 * long, so it goes there whole at Debug only.
 */
private val trace = logger("core.EventLog")

/**
 * Where events go. The processor and the rest of the app write to this; the
 * real one is [EventLog]. [NONE] drops everything, for tests that do not look.
 */
fun interface EventSink {
    fun record(kind: String, data: Map<String, Json>)

    companion object {
        val NONE = EventSink { _, _ -> }
    }
}

/** Durable lines of text, oldest first. [append] must be durable when it returns. */
interface LogStore {
    fun lines(): List<String>
    fun append(line: String)

    /** Keep only the last [count] lines. */
    fun keepLast(count: Int)
}

/**
 * The event log (docs/src/protocol/event-log.md): what changed on the phone and when, append-only, each entry carrying
 * the SHA-256 of the one before it.
 *
 * An entry is one line of canonical JSON:
 * `{"data":{...},"i":7,"kind":"bundle","prev":"<64 hex>","t":1800000000000}`.
 * `i` counts from 0 and never repeats, `t` is the phone's wall clock, `prev`
 * is the SHA-256 of the previous line's bytes (64 zeros for entry 0).
 *
 * It records changes to QuitLock and nothing about browsing or app use
 * (docs/src/design/invariants.md, "No monitoring"): debugging windows,
 * bundles and their results, countdowns, re-pairs, configs applied, arm and
 * teardown, self-check problems and the apps the app rules suspended.
 *
 * The chain shows that entries were not edited, removed or reordered after
 * the fact by anything that did not rewrite every later entry too. It is not
 * a signature: the phone holds no private key.
 */
class EventLog(private val store: LogStore, private val nowMs: () -> Long) : EventSink {
    private var head: Head? = null

    private class Head(val index: Long, val hash: Bytes)

    @Synchronized
    override fun record(kind: String, data: Map<String, Json>) {
        val last = head ?: currentHead().also { head = it }
        val index = last?.index?.plus(1) ?: 0
        val entry = Json.Obj(
            mapOf(
                "i" to Json.Num(index),
                "t" to Json.Num(nowMs()),
                "kind" to Json.Str(kind),
                "prev" to Json.Str((last?.hash ?: ZERO).toHex()),
                "data" to Json.Obj(data),
            )
        )
        val bytes = CanonicalJson.encode(entry)
        store.append(String(bytes, Charsets.UTF_8))
        head = Head(index, sha256(bytes))
        if (index + 1 > MAX_ENTRIES && (index + 1) % TRIM_EVERY == 0L) store.keepLast(MAX_ENTRIES)
        mirror(index, kind, data)
    }

    /** The entry, for the developer log. Problems and failures at Warn, so they stand out. */
    private fun mirror(index: Long, kind: String, data: Map<String, Json>) {
        val warn = kind in WARN_KINDS ||
            (kind == "self_check" && (data["problems"] as? Json.Arr)?.items?.isNotEmpty() == true) ||
            (kind == "update" && data["step"] == Json.Str(VersionChange.OUTSIDE))
        val shown = data.filterKeys { it != "config" }.map { (key, value) -> key to readable(value) }
        trace.log(if (warn) Level.Warn else Level.Info, "history: $kind", "i" to index, *shown.toTypedArray())
        data["config"]?.let { trace.debug("history: config in force", "i" to index, "config" to readable(it)) }
    }

    /** A plain value as itself, anything else as its canonical JSON. */
    private fun readable(value: Json): Any = when (value) {
        is Json.Str -> value.value
        is Json.Num -> value.value
        is Json.Bool -> value.value
        else -> String(CanonicalJson.encode(value), Charsets.UTF_8)
    }

    /**
     * Entries with `i` at least [from], oldest first, as the exact stored
     * lines, at most about [maxBytes] in total. [Page.next] is the `i` to ask
     * for next, or null when there is nothing after this page.
     */
    @Synchronized
    fun page(from: Long, maxBytes: Int = PAGE_BYTES): Page {
        val lines = store.lines()
        val out = mutableListOf<String>()
        var size = 0
        var lastIndex: Long? = null
        for (line in lines) {
            val index = indexOf(line) ?: continue
            if (index < from) continue
            if (out.isNotEmpty() && size + line.length > maxBytes) {
                return Page(out, first = indexOf(out.first()), next = lastIndex!! + 1)
            }
            out += line
            size += line.length
            lastIndex = index
        }
        return Page(out, first = out.firstOrNull()?.let(::indexOf), next = null)
    }

    class Page(val lines: List<String>, val first: Long?, val next: Long?)

    /** The newest entries, for the phone's own screen. */
    @Synchronized
    fun latest(count: Int): List<Json.Obj> =
        store.lines().takeLast(count).mapNotNull { CanonicalJson.parse(it.toByteArray(Charsets.UTF_8)) as? Json.Obj }

    /**
     * The last whole entry. A line torn by a power cut part-way through a
     * write is passed over, so numbering goes on from the entry before it
     * and never starts again at 0; [verify] still shows where the torn line is.
     */
    private fun currentHead(): Head? {
        for (line in store.lines().asReversed()) {
            val index = indexOf(line) ?: continue
            return Head(index, sha256(line.toByteArray(Charsets.UTF_8)))
        }
        return null
    }

    private fun indexOf(line: String): Long? =
        ((CanonicalJson.parse(line.toByteArray(Charsets.UTF_8)) as? Json.Obj)?.get("i") as? Json.Num)?.value

    companion object {
        /** Kinds that mean something went wrong, shown at Warn in the developer log. */
        private val WARN_KINDS = setOf("tamper", "teardown_failed", "upkeep_error", "state", "removal_abandoned", "phone_secret_wrong")

        /** Older entries are dropped beyond this, so the log cannot fill the phone. */
        const val MAX_ENTRIES = 5000
        const val TRIM_EVERY = 500L

        /** Keeps a session response well under the 1 MiB frame limit. */
        const val PAGE_BYTES = 256 * 1024

        private val ZERO = Bytes(ByteArray(32))

        /**
         * Check that [lines] form an unbroken chain. Returns null if so, or
         * the position of the first line that does not follow from the one
         * before. The first line's `prev` is checked only when it is entry 0.
         */
        fun verify(lines: List<String>): Int? {
            var previous: Pair<Long, Bytes>? = null
            for ((position, line) in lines.withIndex()) {
                val entry = CanonicalJson.parse(line.toByteArray(Charsets.UTF_8)) as? Json.Obj ?: return position
                val index = (entry["i"] as? Json.Num)?.value ?: return position
                val prev = (entry["prev"] as? Json.Str)?.value?.let { Bytes.fromHex(it, 32) } ?: return position
                val expected = previous?.let { (i, hash) -> if (index != i + 1) return position else hash }
                    ?: if (index == 0L) ZERO else null
                if (expected != null && prev != expected) return position
                previous = index to sha256(line.toByteArray(Charsets.UTF_8))
            }
            return null
        }
    }
}
