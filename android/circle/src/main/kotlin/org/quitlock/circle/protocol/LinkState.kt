/* What a phone remembers of the group it joined (docs/src/protocol/group-server.md, "On the phone"). */
package org.quitlock.circle.protocol

import org.quitlock.core.Bytes
import org.quitlock.core.CanonicalJson
import org.quitlock.core.Json

/** A leader the phone knows, with the name they had before, so a rename is seen. */
data class KnownLeader(val leader: Leader, val formerly: String? = null)

/** Everything the link stores. [seed] is secret: private storage only, never in a backup or a log. */
data class LinkState(
    val server: ServerAddress,
    val alias: String,
    val seed: Bytes,
    /** False while a leader has yet to accept the phone. */
    val joined: Boolean = false,
    val seq: Long = 0,
    val group: String = "",
    val leaders: List<KnownLeader> = emptyList(),
    /** What the group sent and the member has not answered. */
    val inbox: List<Item> = emptyList(),
    /** Answers the server has not heard yet. */
    val answers: List<Answer> = emptyList(),
    /** The first history entry the server lacks. */
    val historyFrom: Long = 0,
    /** Unix milliseconds of the last sync that worked. */
    val lastSync: Long? = null,
    /** Why the last sync failed: [NOT_REACHED], [NOT_READ] or a [Refusal.wire]. Null if it did not. */
    val lastError: String? = null,
) {
    /** What the member reads out to a leader while joining. */
    val joinCode: String get() = joinCode(key.publicKey)
    internal val key: LinkKey get() = checkNotNull(LinkKey.fromSeed(seed.toByteArray())) { "the stored link key is damaged" }

    fun leader(id: String?): KnownLeader? = leaders.firstOrNull { it.leader.id == id }

    /** The leader whose key is [publicKey], or null. */
    fun leaderWith(publicKey: Bytes): KnownLeader? = leaders.firstOrNull { it.leader.publicKey == publicKey }

    /** For [LinkStore]: canonical JSON, which [decode] reads back. It holds the secret [seed]. */
    fun encode(): ByteArray = CanonicalJson.encode(
        jsonOf(
            "alias" to json(alias),
            "answers" to json(answers.map(Answer::toJson)),
            "group" to json(group),
            "history_from" to json(historyFrom),
            "inbox" to json(inbox.map(Item::toJson)),
            "joined" to Json.Bool(joined),
            "last_error" to json(lastError),
            "last_sync" to lastSync?.let(::json),
            "leaders" to json(leaders.map { jsonOf("formerly" to json(it.formerly), "leader" to it.leader.toJson()) }),
            "seed" to json(seed.toHex()),
            "seq" to json(seq),
            "server" to json(server.url),
            "v" to json(VERSION),
        )
    )

    /** Never the key, should this ever be logged by mistake. */
    override fun toString() = "LinkState(joined=$joined, inbox=${inbox.size}, answers=${answers.size})"

    companion object {
        /** [lastError]: the server did not answer. */
        const val NOT_REACHED = "the server could not be reached"

        /** [lastError]: it answered with something this version does not read. */
        const val NOT_READ = "the server's answer could not be read"

        private const val VERSION = 1L

        /**
         * The state in [bytes], or null if they are not one this version
         * reads. Without its key or its server there is no link to go on with,
         * and QuitLock's protection never depends on having one.
         */
        fun decode(bytes: ByteArray): LinkState? {
            val root = CanonicalJson.parse(bytes) as? Json.Obj ?: return null
            if (root.number("v") != VERSION) return null
            return LinkState(
                server = root.text("server")?.let(ServerAddress::parse) ?: return null,
                alias = root.text("alias") ?: return null,
                seed = root.bytes("seed", LinkKey.SEED_BYTES) ?: return null,
                joined = root.flag("joined") ?: return null,
                seq = root.number("seq") ?: return null,
                group = root.text("group").orEmpty(),
                leaders = root.list("leaders").orEmpty().mapNotNull {
                    val known = it as? Json.Obj ?: return@mapNotNull null
                    KnownLeader(known.obj("leader")?.let(Leader::parse) ?: return@mapNotNull null, known.text("formerly"))
                },
                inbox = root.list("inbox").orEmpty().mapNotNull { (it as? Json.Obj)?.let(Item::parse) },
                answers = root.list("answers").orEmpty().mapNotNull { (it as? Json.Obj)?.let(Answer::parse) },
                historyFrom = root.number("history_from") ?: 0,
                lastSync = root.number("last_sync"),
                lastError = root.text("last_error"),
            )
        }
    }
}

/** Durable storage for the link. Null means the phone is in no group. */
interface LinkStore {
    fun load(): LinkState?

    /** Atomic, and on disk when it returns. Throws if it could not be saved, so nothing is sent under a number that may be used again. */
    fun save(state: LinkState?)
}
