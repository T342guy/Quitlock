/* What a server answers a phone (docs/src/protocol/group-server.md, "Replies"). */
package org.quitlock.circle.protocol

import org.quitlock.core.Body
import org.quitlock.core.Bytes
import org.quitlock.core.CanonicalJson
import org.quitlock.core.Envelope
import org.quitlock.core.Json
import org.quitlock.core.Payload

/** A leader as the phone shows them. The key is what counts; the rest is for reading. */
data class Leader(
    val id: String,
    val nickname: String,
    val title: String,
    val role: GroupRole,
    /** Null until they have made their key. */
    val publicKey: Bytes?,
) {
    val fullName: String get() = Names.full(nickname, title, role)

    fun toJson() = jsonOf(
        "id" to json(id), "nickname" to json(nickname), "public_key" to json(publicKey?.toHex()),
        "role" to json(role.wire), "title" to json(title),
    )

    companion object {
        /** Null for a leader whose name has nothing the phone would show, whatever the server let through. */
        fun parse(json: Json.Obj): Leader? = Leader(
            id = json.text("id") ?: return null,
            nickname = json.text("nickname")?.let { Names.nickname(Names.shown(it, Names.MAX_NICKNAME)) } ?: return null,
            title = json.text("title")?.let { Names.title(Names.shown(it, Names.MAX_TITLE)) } ?: return null,
            role = GroupRole.of(json.text("role")) ?: return null,
            publicKey = json.bytes("public_key", 32),
        )
    }
}

/** Something the group sent, which the member accepts or declines on the phone. Nothing happens until then. */
data class Item(
    val id: String,
    val kind: Kind,
    /** The [Leader.id] of who sent it, or null when the member did, on the web. */
    val from: String?,
    /** The change, for [Kind.ADD_LEADER] and [Kind.SUGGESTION]. */
    val bundle: Bytes? = null,
    /** A few words from whoever sent it. */
    val note: String = "",
) {
    enum class Kind(val wire: String) {
        /** A `key_add` that makes a leader a partner on this phone. */
        ADD_LEADER("add_leader"),

        /** A `config` change. */
        SUGGESTION("suggestion"),

        /** Please send the app log. */
        LOG_REQUEST("log_request"),
    }

    /** What [bundle] asks QuitLock to do, for showing it, or null if there is none or it cannot be read. */
    fun body(): Body? {
        val payload = bundle?.let { Envelope.decode(it.toByteArray()) }?.payload ?: return null
        return (Payload.parse(payload) as? Payload.Companion.Parsed.Ok)?.payload?.body
    }

    fun toJson() = jsonOf(
        "bundle" to json(bundle?.toHex()), "from" to json(from), "id" to json(id),
        "kind" to json(kind.wire), "note" to json(note),
    )

    companion object {
        private const val MAX_NOTE = 300

        fun parse(json: Json.Obj): Item? = Item(
            id = json.text("id") ?: return null,
            kind = Kind.entries.firstOrNull { it.wire == json.text("kind") } ?: return null,
            from = json.text("from"),
            bundle = json.blob("bundle")?.let(::Bytes),
            note = Names.shown(json.text("note").orEmpty(), MAX_NOTE),
        )
    }
}

/** Why a server would not do what a phone asked. */
enum class Refusal(val wire: String) {
    /** This server does not know the phone: it was declined or removed, or never joined. */
    UNKNOWN_PHONE("unknown_phone"),
    ALIAS_TAKEN("alias_taken"),
    ALIAS_INVALID("alias_invalid"),

    /** The group is not taking new phones now. */
    CLOSED("closed"),

    /** Too many phones are asking, or this one asks too often. */
    TOO_MANY("too_many"),

    /** An old message, or the phone's clock is far behind. */
    STALE("stale"),

    /** Meant for another server, so the address was typed differently from what the server is set to. */
    WRONG_SERVER("wrong_server"),
}

sealed interface ServerReply {
    val wire: String
    fun fields(): Array<Pair<String, Json?>>

    fun encode(): ByteArray = CanonicalJson.encode(jsonOf("reply" to json(wire), "v" to json(PhoneRequest.VERSION), *fields()))

    data class Refused(val why: Refusal) : ServerReply {
        override val wire get() = "refused"
        override fun fields(): Array<Pair<String, Json?>> = arrayOf("why" to json(why.wire))
    }

    /** The phone has asked to join, and a leader has yet to accept. */
    data class Asked(val group: String) : ServerReply {
        override val wire get() = "asked"
        override fun fields(): Array<Pair<String, Json?>> = arrayOf("group" to json(group))
    }

    /** A member's sync. */
    data class Synced(
        val group: String,
        /** What the group calls this phone now. */
        val alias: String,
        val leaders: List<Leader>,
        /** Everything still unanswered. */
        val items: List<Item>,
        /** The waiting change with the leaders' new signatures, or null when there are none. */
        val signatures: Bytes?,
        /** The first history entry the server lacks. */
        val historyFrom: Long,
    ) : ServerReply {
        override val wire get() = "synced"
        override fun fields(): Array<Pair<String, Json?>> = arrayOf(
            "alias" to json(alias), "group" to json(group), "history_from" to json(historyFrom),
            "items" to json(items.map(Item::toJson)), "leaders" to json(leaders.map(Leader::toJson)),
            "signatures" to json(signatures?.toHex()),
        )
    }

    data class SignInCode(val alias: String, val code: String, val expires: Long) : ServerReply {
        override val wire get() = "sign_in_code"
        override fun fields(): Array<Pair<String, Json?>> =
            arrayOf("alias" to json(alias), "code" to json(code), "expires" to json(expires))
    }

    /** Done, with nothing more to say. */
    data object Done : ServerReply {
        override val wire get() = "done"
        override fun fields(): Array<Pair<String, Json?>> = emptyArray()
    }

    companion object {
        // More than a server has any use for, and little enough for a phone to keep.
        private const val MAX_LEADERS = 100
        private const val MAX_ITEMS = 50
        private const val MAX_CODE = 40

        private fun Json.Obj.shown(key: String, max: Int): String? = text(key)?.let { Names.shown(it, max) }

        /** The reply in [bytes], or null if it is not one this version reads. */
        fun parse(bytes: ByteArray): ServerReply? {
            val root = CanonicalJson.parse(bytes) as? Json.Obj ?: return null
            if (root.number("v") != PhoneRequest.VERSION) return null
            return when (root.text("reply")) {
                "refused" -> Refusal.entries.firstOrNull { it.wire == root.text("why") }?.let(::Refused)
                "asked" -> Asked(root.shown("group", Names.MAX_TITLE) ?: return null)
                "synced" -> Synced(
                    group = root.shown("group", Names.MAX_TITLE) ?: return null,
                    alias = root.shown("alias", Names.MAX_NICKNAME) ?: return null,
                    // One this version cannot read is left out rather than failing the sync.
                    leaders = root.list("leaders").orEmpty().take(MAX_LEADERS).mapNotNull { (it as? Json.Obj)?.let(Leader::parse) },
                    items = root.list("items").orEmpty().take(MAX_ITEMS).mapNotNull { (it as? Json.Obj)?.let(Item::parse) }.distinctBy { it.id },
                    signatures = root.blob("signatures")?.let(::Bytes),
                    historyFrom = root.number("history_from") ?: return null,
                )
                "sign_in_code" -> SignInCode(
                    root.shown("alias", Names.MAX_NICKNAME) ?: return null, root.shown("code", MAX_CODE) ?: return null,
                    root.number("expires") ?: return null,
                )
                "done" -> Done
                else -> null
            }
        }
    }
}
