package org.quitlock.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

class CanonicalJsonTest {
    private fun parse(text: String) = CanonicalJson.parse(text.toByteArray(Charsets.UTF_8))

    @Test
    fun parsesCanonicalInput() {
        val value = parse("""{"a":"q\"\\ é","b":[0,false],"c_1":{}}""")
        assertEquals(
            Json.Obj(
                linkedMapOf(
                    "a" to Json.Str("q\"\\ é"),
                    "b" to Json.Arr(listOf(Json.Num(0), Json.Bool(false))),
                    "c_1" to Json.Obj(emptyMap()),
                )
            ),
            value,
        )
        assertEquals(Json.Num(CanonicalJson.MAX_INT), parse("9007199254740991"))
        assertEquals(Json.Arr(emptyList()), parse("[]"))
        assertEquals(Json.Str("\u007f"), parse("\"\u007f\""))
        assertEquals(Json.Str("😀"), parse("\"😀\""))
    }

    /** The same list as the Rust tests in desktop/core/src/cjson.rs. Keep them in step. */
    @Test
    fun rejectsEverythingNonCanonical() {
        val bad = listOf(
            "", " {}", "{} ", "{ }", "{\"a\": 1}", "{\"a\":1 ,\"b\":2}", "{\"b\":1,\"a\":2}",
            "{\"a\":1,\"a\":2}", "{\"A\":1}", "{\"\":1}", "{\"a-b\":1}", "{\"a\":1,}", "[1,]", "[1 ,2]",
            "01", "-1", "1.0", "1e3", "9007199254740992", "99999999999999999999999999", "null", "True",
            "\"a\\n\"", "\"a\\u0041\"", "\"a\\/\"", "\"a\nb\"", "\"a", "{\"a\":1}{\"a\":1}",
            "{", "[", "{\"a\"", "{\"a\":", "[1", "\"a\\", "t", "{\"" + "k".repeat(65) + "\":1}",
        )
        for (input in bad) assertNull(parse(input), "accepted: $input")
    }

    @Test
    fun rejectsInvalidUtf8() {
        assertNull(CanonicalJson.parse(byteArrayOf('"'.code.toByte(), 0xff.toByte(), '"'.code.toByte())))
        // A lone UTF-16 surrogate encoded as UTF-8 is not valid UTF-8.
        assertNull(CanonicalJson.parse(byteArrayOf(0x22, 0xed.toByte(), 0xa0.toByte(), 0x80.toByte(), 0x22)))
        // Overlong encoding of '/'.
        assertNull(CanonicalJson.parse(byteArrayOf(0x22, 0xc0.toByte(), 0xaf.toByte(), 0x22)))
    }

    @Test
    fun enforcesDepthLimit() {
        val depth = CanonicalJson.MAX_DEPTH
        assertNotNull(parse("[".repeat(depth) + "]".repeat(depth)))
        assertNull(parse("[".repeat(depth + 1) + "]".repeat(depth + 1)))
    }
}
