package org.quitlock.core

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * Milestone 0: checks that the shared vectors are readable from the Kotlin
 * side and only use result codes this side knows. The verifier that must
 * reproduce each expected result arrives in milestone 2.
 */
class SharedVectorsTest {
    private val dir = File(checkNotNull(System.getProperty("quitlock.vectors")) { "quitlock.vectors not set" })

    private fun load(name: String): JsonObject =
        Json.parseToJsonElement(File(dir, name).readText()).jsonObject

    private val hex = Regex("([0-9a-f]{2})+")

    @Test
    fun bundlesAreWellFormedAndUseKnownCodes() {
        val root = load("bundles.json")
        assertEquals(1, root.getValue("vector_format").jsonPrimitive.content.toInt())
        val vectors = root.getValue("vectors").jsonArray.map { it.jsonObject }
        assertTrue(vectors.isNotEmpty())

        val names = vectors.map { it.getValue("name").jsonPrimitive.content }
        assertEquals(names.size, names.toSet().size, "duplicate vector name")

        for (vector in vectors) {
            val name = vector.getValue("name").jsonPrimitive.content
            assertTrue(hex.matches(vector.getValue("bundle_hex").jsonPrimitive.content), name)
            assertNotNull(vector["device"], name)
            assertNotNull(vector["now_ms"], name)

            val expect = vector.getValue("expect").jsonObject
            when (val result = expect.getValue("result").jsonPrimitive.content) {
                "accept" -> assertTrue("code" !in expect, name)
                "reject" -> {
                    val code = ResultCode.fromWire(expect.getValue("code").jsonPrimitive.content)
                    assertNotNull(code, "$name: unknown result code")
                    assertTrue(code != ResultCode.OK, name)
                }
                else -> error("$name: unknown result '$result'")
            }
        }
    }

    @Test
    fun keysAreListedWithHexFields() {
        val keys = load("keys.json").getValue("keys").jsonArray.map { it.jsonObject }
        assertTrue(keys.isNotEmpty())
        for (key in keys) {
            assertEquals(64, key.getValue("public_key").jsonPrimitive.content.length)
            assertEquals(64, key.getValue("key_id").jsonPrimitive.content.length)
        }
    }
}
