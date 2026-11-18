package dev.t342.quitlock.core

import java.io.DataInputStream
import java.io.EOFException
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream

/** Session frame types (docs/src/protocol/sessions.md, "Frames"). */
enum class FrameType(val code: Int) {
    HELLO(0x01), REQUEST(0x02), RESPONSE(0x03), BUNDLE(0x04),
    APK_DATA(0x05), APK_END(0x06), RESULT(0x07), BYE(0x08);

    companion object {
        fun of(code: Int): FrameType? = entries.firstOrNull { it.code == code }
    }
}

class Frame(val type: FrameType, val body: ByteArray) {
    companion object {
        const val MAX_BODY = 1 shl 20

        /** Thrown for anything that must end the session: bad type, oversize, truncation. */
        class ProtocolError(message: String) : IOException(message)

        /** Read one frame, or null on a clean end of stream before any byte. */
        fun read(input: InputStream): Frame? {
            val first = input.read()
            if (first < 0) return null
            val type = FrameType.of(first) ?: throw ProtocolError("unknown frame type $first")
            val data = DataInputStream(input)
            try {
                val length = data.readInt()
                if (length < 0 || length > MAX_BODY) throw ProtocolError("frame too large")
                val body = ByteArray(length)
                data.readFully(body)
                return Frame(type, body)
            } catch (e: EOFException) {
                throw ProtocolError("truncated frame")
            }
        }

        fun write(output: OutputStream, type: FrameType, body: ByteArray = ByteArray(0)) {
            require(body.size <= MAX_BODY) { "frame too large" }
            val header = byteArrayOf(
                type.code.toByte(),
                (body.size ushr 24).toByte(), (body.size ushr 16).toByte(), (body.size ushr 8).toByte(), body.size.toByte(),
            )
            output.write(header + body)
            output.flush()
        }
    }
}
