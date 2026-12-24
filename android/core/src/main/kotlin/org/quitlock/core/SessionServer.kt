package org.quitlock.core

import dev.t342.tracemark.Level
import dev.t342.tracemark.logger
import java.io.InputStream
import java.io.OutputStream

/** What the phone side of a session needs from the rest of the app. */
interface SessionBackend {
    /** Fields of the hello frame (docs/src/protocol/sessions.md, "Hello"). */
    fun hello(): Json.Obj

    /**
     * Why the phone will not talk now (for example `locked`), or null when it
     * will. Asked before the hello and before each frame is answered; a
     * reason ends the connection with a BYE that carries it.
     */
    fun refusal(): String? = null

    /**
     * Answer a read-only request, or null if the operation is unknown.
     * [request] is the whole request object, for operations that take
     * arguments. Nothing in it is trusted.
     */
    fun request(op: String, request: Json.Obj): Json.Obj?

    /**
     * Offer a bundle to the single acceptance path. [apk] is the data that
     * followed an update bundle, otherwise null.
     */
    fun bundle(bytes: ByteArray, apk: ByteArray?): BundleResult
}

/** Outcome reported back to the computer (docs/src/protocol/sessions.md, "Result"). */
data class BundleResult(
    val code: ResultCode,
    val delayed: Boolean = false,
    val deadlineMs: Long? = null,
    /** Accepted, but waiting on the phone for the roles in [needs] (docs/src/protocol/verification.md, "Waiting changes"). */
    val waiting: Boolean = false,
    val needs: Set<Role> = emptySet(),
    /** While waiting: how many more partners must approve. */
    val partnersNeeded: Int = 0,
    /** A loosening action applied at once, by the partners' rule. For the log. */
    val atOnce: Boolean = false,
) {
    val effect: String get() = when {
        waiting -> "waiting"
        delayed -> "delayed"
        else -> "immediate"
    }

    fun toJson(): Json.Obj {
        val fields = linkedMapOf<String, Json>("code" to Json.Str(code.wire))
        if (code == ResultCode.OK) {
            fields["effect"] = Json.Str(effect)
            if (delayed && deadlineMs != null) fields["deadline"] = Json.Num(deadlineMs)
            if (waiting) fields["needs"] = Json.Arr(needs.sortedBy { it.wire }.map { Json.Str(it.wire) })
            if (waiting && partnersNeeded > 0) fields["partners_needed"] = Json.Num(partnersNeeded.toLong())
        }
        return Json.Obj(fields)
    }
}

/** Why [SessionServer.serve] returned. */
enum class SessionEnd {
    /** The computer said BYE. */
    BYE,

    /** The stream ended or broke. */
    CLOSED,

    /** The computer sent something that is not the session protocol. */
    PROTOCOL_ERROR,

    /** The phone ended it with a BYE and a reason ([SessionBackend.refusal], or an error). */
    REFUSED,
}

/**
 * Serves one session connection. Everything read from the stream is
 * untrusted: this class only frames and routes; bundles are judged by the
 * backend exactly as an imported file would be.
 */
/** The developer log (Tracemark): ops, results and why a connection ended. Never frame bodies. */
private val trace = logger("core.SessionServer")

class SessionServer(private val backend: SessionBackend) {

    /**
     * Runs until the peer says BYE, the stream ends, a protocol error, or
     * the phone refuses to go on. Never throws: whatever goes wrong on the
     * phone's side ends the connection with a BYE saying so, so the
     * computer is never left waiting for an answer.
     */
    fun serve(input: InputStream, output: OutputStream): SessionEnd {
        try {
            backend.refusal()?.let {
                Meters.connectionsRefused.inc()
                trace.info("connection refused", "reason" to it)
                return bye(output, it)
            }
            Frame.write(output, FrameType.HELLO, CanonicalJson.encode(backend.hello()))
            while (true) {
                val frame = Frame.read(input) ?: return SessionEnd.CLOSED
                if (frame.type != FrameType.BYE) backend.refusal()?.let { return bye(output, it) }
                when (frame.type) {
                    FrameType.REQUEST -> {
                        val request = CanonicalJson.parse(frame.body) as? Json.Obj ?: return SessionEnd.PROTOCOL_ERROR
                        val op = (request["op"] as? Json.Str)?.value ?: return SessionEnd.PROTOCOL_ERROR
                        // A span, so what the request logs says which one it was, and how long it took.
                        val answer = trace.span("request", "op" to op.take(32), level = Level.Debug) { backend.request(op, request) }
                            ?: return SessionEnd.PROTOCOL_ERROR
                        Meters.requests.inc()
                        Frame.write(output, FrameType.RESPONSE, CanonicalJson.encode(answer))
                    }
                    FrameType.BUNDLE -> {
                        val apk = if (isUpdate(frame.body)) readApk(input) ?: return SessionEnd.PROTOCOL_ERROR else null
                        val result = backend.bundle(frame.body, apk)
                        Frame.write(output, FrameType.RESULT, CanonicalJson.encode(result.toJson()))
                    }
                    FrameType.BYE -> return SessionEnd.BYE
                    // Frames only the app sends, or APK data with no update before it.
                    else -> return SessionEnd.PROTOCOL_ERROR
                }
            }
        } catch (e: Frame.Companion.ProtocolError) {
            trace.warn("protocol error, ending the connection", "error" to e.javaClass.simpleName)
            return SessionEnd.PROTOCOL_ERROR
        } catch (e: java.io.IOException) {
            // Broken or hostile stream: the session simply ends.
            trace.info("stream ended", "error" to e.javaClass.simpleName)
            return SessionEnd.CLOSED
        } catch (e: RuntimeException) {
            // A fault on the phone's side, not the computer's: say so rather than go quiet.
            trace.error("fault on the phone's side, ending the connection", cause = e)
            return bye(output, "error")
        } catch (e: StackOverflowError) {
            // Input nested too deeply for some parser: the same, and never a crash.
            trace.warn("input nested too deeply, ending the connection")
            return bye(output, "error")
        }
    }

    /** End the connection from the phone's side, saying why. */
    private fun bye(output: OutputStream, reason: String): SessionEnd {
        try {
            Frame.write(output, FrameType.BYE, CanonicalJson.encode(Json.Obj(mapOf("reason" to Json.Str(reason)))))
        } catch (e: Exception) {
            // The stream is gone too; nothing more to say.
        }
        return SessionEnd.REFUSED
    }

    /** Framing only: does this bundle announce APK data to follow? Nothing is trusted from it. */
    private fun isUpdate(bundle: ByteArray): Boolean {
        val envelope = Envelope.decode(bundle) ?: return false
        val parsed = Payload.parse(envelope.payload) as? Payload.Companion.Parsed.Ok ?: return false
        return parsed.payload.body is Body.Update
    }

    private fun readApk(input: InputStream): ByteArray? {
        val out = java.io.ByteArrayOutputStream()
        while (true) {
            val frame = Frame.read(input) ?: return null
            when (frame.type) {
                FrameType.APK_DATA -> {
                    if (frame.body.size > MAX_APK_CHUNK || out.size() + frame.body.size > MAX_APK) return null
                    out.write(frame.body)
                }
                FrameType.APK_END -> return out.toByteArray()
                else -> return null
            }
        }
    }

    companion object {
        const val MAX_APK_CHUNK = 64 * 1024

        /** The largest APK a phone accepts (docs/src/protocol/bundles.md, "update"). */
        const val MAX_APK = 64 * 1024 * 1024
    }
}
