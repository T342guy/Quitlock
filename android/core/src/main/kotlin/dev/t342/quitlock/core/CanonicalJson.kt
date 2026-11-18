package dev.t342.quitlock.core

import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.CodingErrorAction

/** A value of the canonical JSON subset (docs/src/protocol/bundles.md, "Canonical JSON"). */
sealed interface Json {
    data class Obj(val fields: Map<String, Json>) : Json {
        operator fun get(key: String): Json? = fields[key]
    }
    data class Arr(val items: List<Json>) : Json
    data class Str(val value: String) : Json
    data class Num(val value: Long) : Json
    data class Bool(val value: Boolean) : Json
}

/**
 * Parser that accepts exactly the canonical encoding and nothing else. It is
 * hand-written on purpose: a general JSON library would accept inputs
 * (duplicate keys, other spacing, escapes) that another parser reads differently.
 */
object CanonicalJson {
    const val MAX_INT = (1L shl 53) - 1
    const val MAX_DEPTH = 16
    private const val MAX_KEY_LENGTH = 64

    private class Invalid : Exception() {
        // No stack trace: this is ordinary control flow for hostile input.
        override fun fillInStackTrace(): Throwable = this
    }

    /**
     * The one canonical encoding of [value]. Throws IllegalArgumentException
     * for a value that has none (bad key, control character, integer out of range).
     */
    fun encode(value: Json): ByteArray {
        val out = StringBuilder()
        write(value, out, 0)
        return out.toString().toByteArray(Charsets.UTF_8)
    }

    private fun write(value: Json, out: StringBuilder, depth: Int) {
        when (value) {
            is Json.Obj -> {
                require(depth < MAX_DEPTH) { "nested too deeply" }
                out.append('{')
                // Keys are ASCII, so sorting Strings sorts bytes.
                value.fields.keys.sorted().forEachIndexed { i, key ->
                    require(key.isNotEmpty() && key.length <= MAX_KEY_LENGTH && key.all(::isKeyChar)) { "bad key" }
                    if (i > 0) out.append(',')
                    out.append('"').append(key).append("\":")
                    write(value.fields.getValue(key), out, depth + 1)
                }
                out.append('}')
            }
            is Json.Arr -> {
                require(depth < MAX_DEPTH) { "nested too deeply" }
                out.append('[')
                value.items.forEachIndexed { i, item ->
                    if (i > 0) out.append(',')
                    write(item, out, depth + 1)
                }
                out.append(']')
            }
            is Json.Str -> {
                out.append('"')
                for (c in value.value) {
                    require(c >= ' ') { "control character in string" }
                    if (c == '"' || c == '\\') out.append('\\')
                    out.append(c)
                }
                out.append('"')
            }
            is Json.Num -> {
                require(value.value in 0..MAX_INT) { "integer out of range" }
                out.append(value.value)
            }
            is Json.Bool -> out.append(value.value)
        }
    }

    private fun isKeyChar(c: Char) = c in 'a'..'z' || c in '0'..'9' || c == '_'

    /** The parsed value, or null if [bytes] is not canonical JSON. */
    fun parse(bytes: ByteArray): Json? {
        val text = try {
            Charsets.UTF_8.newDecoder()
                .onMalformedInput(CodingErrorAction.REPORT)
                .onUnmappableCharacter(CodingErrorAction.REPORT)
                .decode(ByteBuffer.wrap(bytes))
                .toString()
        } catch (e: CharacterCodingException) {
            return null
        }
        return try {
            val parser = Parser(text)
            val value = parser.value(0)
            if (parser.pos == text.length) value else null
        } catch (e: Invalid) {
            null
        }
    }

    private class Parser(private val text: String) {
        var pos = 0

        private fun peek(): Char = if (pos < text.length) text[pos] else throw Invalid()

        private fun expect(c: Char) {
            if (peek() != c) throw Invalid()
            pos++
        }

        private fun literal(word: String, value: Json): Json {
            if (!text.startsWith(word, pos)) throw Invalid()
            pos += word.length
            return value
        }

        fun value(depth: Int): Json = when (peek()) {
            '{' -> obj(depth)
            '[' -> arr(depth)
            '"' -> Json.Str(string())
            't' -> literal("true", Json.Bool(true))
            'f' -> literal("false", Json.Bool(false))
            in '0'..'9' -> num()
            else -> throw Invalid()
        }

        private fun obj(depth: Int): Json {
            if (depth >= MAX_DEPTH) throw Invalid()
            pos++
            val fields = LinkedHashMap<String, Json>()
            if (peek() == '}') {
                pos++
                return Json.Obj(fields)
            }
            var last: String? = null
            while (true) {
                val key = string()
                if (key.isEmpty() || key.length > MAX_KEY_LENGTH) throw Invalid()
                if (!key.all(::isKeyChar)) throw Invalid()
                // Keys are ASCII, so String order is byte order. Strictly
                // ascending also rules out duplicates.
                if (last != null && last >= key) throw Invalid()
                last = key
                expect(':')
                fields[key] = value(depth + 1)
                when (peek()) {
                    ',' -> pos++
                    '}' -> {
                        pos++
                        return Json.Obj(fields)
                    }
                    else -> throw Invalid()
                }
            }
        }

        private fun arr(depth: Int): Json {
            if (depth >= MAX_DEPTH) throw Invalid()
            pos++
            val items = ArrayList<Json>()
            if (peek() == ']') {
                pos++
                return Json.Arr(items)
            }
            while (true) {
                items += value(depth + 1)
                when (peek()) {
                    ',' -> pos++
                    ']' -> {
                        pos++
                        return Json.Arr(items)
                    }
                    else -> throw Invalid()
                }
            }
        }

        private fun string(): String {
            expect('"')
            val out = StringBuilder()
            while (true) {
                val c = peek()
                pos++
                when {
                    c == '"' -> return out.toString()
                    c == '\\' -> {
                        val escaped = peek()
                        if (escaped != '"' && escaped != '\\') throw Invalid()
                        out.append(escaped)
                        pos++
                    }
                    c < ' ' -> throw Invalid()
                    else -> out.append(c)
                }
            }
        }

        private fun num(): Json {
            val start = pos
            while (pos < text.length && text[pos] in '0'..'9') pos++
            val digits = text.substring(start, pos)
            if (digits.length > 1 && digits[0] == '0') throw Invalid()
            // 2^53 - 1 has 16 digits; anything longer is out of range.
            if (digits.length > 16) throw Invalid()
            val value = digits.toLong()
            if (value > MAX_INT) throw Invalid()
            return Json.Num(value)
        }
    }
}
