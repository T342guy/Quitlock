/* What a phone sends a server (docs/src/protocol/group-server.md, "Requests"). */
package org.quitlock.circle.protocol

import org.quitlock.core.Bytes
import org.quitlock.core.CanonicalJson
import org.quitlock.core.Json

/**
 * One request, inside a [SignedMessage]. [server] is the name of the server it
 * is for, and [seq] rises with each one, so a message cannot be used again.
 */
data class PhoneRequest(val server: String, val deviceId: Bytes, val seq: Long, val ask: Ask) {

    fun encode(): ByteArray = CanonicalJson.encode(
        jsonOf(
            "body" to ask.toJson(),
            "device_id" to json(deviceId.toHex()),
            "op" to json(ask.op),
            "seq" to json(seq),
            "server" to json(server),
            "v" to json(VERSION),
        )
    )

    companion object {
        const val VERSION = 1L

        /** The request in [payload], or null if it is not one this version reads. */
        fun parse(payload: ByteArray): PhoneRequest? {
            val root = CanonicalJson.parse(payload) as? Json.Obj ?: return null
            if (root.number("v") != VERSION) return null
            val body = root.obj("body") ?: return null
            val ask = when (root.text("op")) {
                "join" -> Ask.Join.parse(body)
                "sync" -> Ask.Sync.parse(body)
                "send_log" -> Ask.SendLog(body.texts("lines"))
                "sign_in_code" -> Ask.SignInCode
                "leave" -> Ask.Leave
                else -> null
            } ?: return null
            return PhoneRequest(
                server = root.text("server") ?: return null,
                deviceId = root.bytes("device_id", 16) ?: return null,
                seq = root.number("seq") ?: return null,
                ask = ask,
            )
        }
    }
}

/** What a phone asks of the server. */
sealed interface Ask {
    val op: String
    fun toJson(): Json.Obj

    /** Let this phone into the group. [alias] is what the group will call it, and its name for signing in. */
    data class Join(val alias: String, val device: Device) : Ask {
        override val op get() = "join"
        override fun toJson() = jsonOf("alias" to json(alias), "device" to device.toJson())

        companion object {
            fun parse(body: Json.Obj): Join? =
                Join(body.text("alias") ?: return null, Device.parse(body.obj("device") ?: return null))
        }
    }

    /** Here is how the phone is; what is new? */
    data class Sync(
        val overview: Overview,
        /** New history lines, exactly as the phone stored them, so their chain can be checked. */
        val history: List<String> = emptyList(),
        /** The envelope of the change waiting on the phone, for leaders to sign, or null. */
        val waiting: Bytes? = null,
        val answers: List<Answer> = emptyList(),
        /** The phone's clock, Unix milliseconds. */
        val now: Long,
    ) : Ask {
        override val op get() = "sync"
        override fun toJson() = jsonOf(
            "answers" to json(answers.map(Answer::toJson)),
            "history" to json(history.map(Json::Str)),
            "now" to json(now),
            "overview" to overview.toJson(),
            "waiting" to json(waiting?.toHex()),
        )

        companion object {
            fun parse(body: Json.Obj): Sync? = Sync(
                overview = Overview.parse(body.obj("overview") ?: return null) ?: return null,
                history = body.texts("history"),
                waiting = body.blob("waiting")?.let(::Bytes),
                answers = body.list("answers").orEmpty().map { Answer.parse(it as? Json.Obj ?: return null) ?: return null },
                now = body.number("now") ?: return null,
            )
        }
    }

    /** The app log, sent because the member chose to. One string a line, since canonical JSON holds no line breaks. */
    data class SendLog(val lines: List<String>) : Ask {
        override val op get() = "send_log"
        override fun toJson() = jsonOf("lines" to json(lines.map(Json::Str)))
    }

    /** A one-time code to set a web password with: the first one, or after forgetting it. */
    data object SignInCode : Ask {
        override val op get() = "sign_in_code"
        override fun toJson() = jsonOf()
    }

    /** Leave the group. The server deletes what it holds of this phone. */
    data object Leave : Ask {
        override val op get() = "leave"
        override fun toJson() = jsonOf()
    }
}

/** What the member did with something the group sent. */
data class Answer(val item: String, val step: Step, val code: String = "") {
    enum class Step(val wire: String) {
        /** Accepted; [code] says what followed: `immediate`, `delayed` or `waiting`. */
        ACCEPTED("accepted"),
        DECLINED("declined"),

        /** The phone could not use it; [code] is QuitLock's result code. */
        FAILED("failed"),
    }

    fun toJson() = jsonOf("code" to json(code), "item" to json(item), "step" to json(step.wire))

    companion object {
        fun parse(json: Json.Obj): Answer? = Answer(
            json.text("item") ?: return null,
            Step.entries.firstOrNull { it.wire == json.text("step") } ?: return null,
            json.text("code").orEmpty(),
        )
    }
}
