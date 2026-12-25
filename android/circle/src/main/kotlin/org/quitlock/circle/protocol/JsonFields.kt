/* Reading and writing canonical JSON fields, shared by the messages here. */
package org.quitlock.circle.protocol

import org.quitlock.core.Bytes
import org.quitlock.core.Json

fun Json.Obj.text(key: String): String? = (this[key] as? Json.Str)?.value
fun Json.Obj.number(key: String): Long? = (this[key] as? Json.Num)?.value
fun Json.Obj.flag(key: String): Boolean? = (this[key] as? Json.Bool)?.value
fun Json.Obj.obj(key: String): Json.Obj? = this[key] as? Json.Obj
fun Json.Obj.list(key: String): List<Json>? = (this[key] as? Json.Arr)?.items
fun Json.Obj.texts(key: String): List<String> = list(key).orEmpty().mapNotNull { (it as? Json.Str)?.value }
fun Json.Obj.bytes(key: String, length: Int): Bytes? = text(key)?.let { Bytes.fromHex(it, length) }

/** Bytes of any length written as lowercase hex, or null. */
fun Json.Obj.blob(key: String): ByteArray? {
    val hex = text(key) ?: return null
    if (hex.length % 2 != 0) return null
    return Bytes.fromHex(hex, hex.length / 2)?.toByteArray()
}

fun ByteArray.hex(): String = Bytes(this).toHex()

/** An object of the fields that are there; a null value leaves its field out. */
fun jsonOf(vararg fields: Pair<String, Json?>): Json.Obj =
    Json.Obj(fields.mapNotNull { (key, value) -> value?.let { key to it } }.toMap())

fun json(text: String?): Json.Str? = text?.let(Json::Str)
fun json(number: Long): Json.Num = Json.Num(number)
fun json(items: List<Json>): Json.Arr = Json.Arr(items)

/** [text] without what canonical JSON cannot hold (control characters), at most [max] long. */
fun plain(text: String, max: Int): String = text.filter { it >= ' ' }.take(max)
