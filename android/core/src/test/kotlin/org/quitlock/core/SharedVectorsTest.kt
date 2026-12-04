package org.quitlock.core

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json as KxJson

/**
 * Runs every shared vector through the verifier. The Rust CLI generates these
 * bundles, so passing here means the two sides agree byte for byte.
 */
class SharedVectorsTest {
    private val dir = File(checkNotNull(System.getProperty("quitlock.vectors")) { "quitlock.vectors not set" })

    private fun load(name: String): JsonObject =
        KxJson.parseToJsonElement(File(dir, name).readText()).jsonObject

    private fun unhex(text: String) = ByteArray(text.length / 2) { text.substring(it * 2, it * 2 + 2).toInt(16).toByte() }

    private fun JsonElement.orNull(): JsonElement? = if (this is JsonNull) null else this

    /** The vector file is ordinary JSON; convert its config to the core model. */
    private fun convert(element: JsonElement): Json = when (element) {
        is JsonObject -> Json.Obj(element.mapValues { convert(it.value) })
        is JsonArray -> Json.Arr(element.map(::convert))
        is JsonPrimitive -> when {
            element.isString -> Json.Str(element.content)
            element.content == "true" || element.content == "false" -> Json.Bool(element.boolean)
            else -> Json.Num(element.long)
        }
    }

    private fun deviceState(device: JsonObject) = DeviceState(
        lifecycle = when (val state = device.getValue("state").jsonPrimitive.content) {
            "unarmed" -> Lifecycle.UNARMED
            "armed" -> Lifecycle.ARMED
            else -> error("unknown state $state")
        },
        deviceId = device.getValue("device_id").orNull()?.let { Bytes(unhex(it.jsonPrimitive.content)) },
        ownerKeys = device.getValue("owner_keys").jsonArray.map { Bytes(unhex(it.jsonPrimitive.content)) },
        partnerKeys = device["partner_keys"]?.orNull()?.jsonArray?.map { Bytes(unhex(it.jsonPrimitive.content)) }.orEmpty(),
        rule = device["rule"]?.orNull()?.let { Rule.parse(convert(it)) },
        lastSeq = device.getValue("last_seq").jsonPrimitive.long,
        pendingAction = device.getValue("pending_action").jsonPrimitive.boolean,
        config = device.getValue("config").orNull()?.let { convert(it) as Json.Obj },
        awaitingReEnrolment = device.getValue("awaiting_re_enrolment").jsonPrimitive.boolean,
        ownerPhoneSecret = device.flag("owner_phone_secret"),
        partnerPhoneSecret = device.flag("partner_phone_secret"),
        partnerReady = device.flag("partner_ready"),
        waiting = device["waiting"]?.orNull()?.jsonObject?.let { w ->
            Waiting(
                Bytes(unhex(w.getValue("bundle_hex").jsonPrimitive.content)),
                w.getValue("phone_approvals").jsonArray.associate { r ->
                    Role.entries.first { it.wire == r.jsonPrimitive.content } to PhoneApproval.SECRET
                },
            )
        },
    )

    private fun JsonObject.flag(name: String) = this[name]?.orNull()?.jsonPrimitive?.boolean ?: false

    @Test
    fun everyVectorGivesTheExpectedResult() {
        val root = load("bundles.json")
        assertEquals(1, root.getValue("vector_format").jsonPrimitive.long)
        val vectors = root.getValue("vectors").jsonArray.map { it.jsonObject }
        assertTrue(vectors.size >= 40, "expected the full vector set, found ${vectors.size}")

        val verifier = Verifier()
        val failures = mutableListOf<String>()
        for (vector in vectors) {
            val name = vector.getValue("name").jsonPrimitive.content
            val verdict = verifier.check(
                unhex(vector.getValue("bundle_hex").jsonPrimitive.content),
                deviceState(vector.getValue("device").jsonObject),
                vector.getValue("now_ms").jsonPrimitive.long,
            )
            val expect = vector.getValue("expect").jsonObject
            val wanted = when (expect.getValue("result").jsonPrimitive.content) {
                "accept" -> "accept" + (expect["effect"]?.let { ":" + it.jsonPrimitive.content } ?: "")
                else -> checkNotNull(ResultCode.fromWire(expect.getValue("code").jsonPrimitive.content)) {
                    "$name: unknown result code"
                }.wire
            }
            val got = when (verdict) {
                is Verdict.Rejected -> verdict.code.wire
                is Verdict.Accepted ->
                    if (":" in wanted) "accept:" + when {
                        verdict.waits -> "waiting"
                        verdict.delayed -> "delayed"
                        else -> "immediate"
                    } else "accept"
            }
            if (got != wanted) failures += "$name: expected $wanted, got $got"
        }
        assertEquals(emptyList(), failures)
    }

    @Test
    fun keyIdsMatchTheListedPublicKeys() {
        val keys = load("keys.json").getValue("keys").jsonArray.map { it.jsonObject }
        assertTrue(keys.isNotEmpty())
        for (key in keys) {
            val public = Bytes(unhex(key.getValue("public_key").jsonPrimitive.content))
            assertEquals(key.getValue("key_id").jsonPrimitive.content, keyId(public).toHex())
        }
    }
}
