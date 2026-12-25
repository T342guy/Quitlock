/* What a phone reports of itself: the overview page (docs/src/protocol/group-server.md, "The overview"). */
package org.quitlock.circle.protocol

import org.quitlock.core.Json

/** The phone as a device. No serial number, account or list of apps, ever. */
data class Device(
    val maker: String = "",
    val model: String = "",
    /** Such as "Android 17 (API 37)". */
    val system: String = "",
    /** Such as "security patch" to "2026-12-01", in the order to show them. */
    val details: List<Pair<String, String>> = emptyList(),
) {
    val name: String get() = listOf(maker, model).filter(String::isNotEmpty).joinToString(" ").ifEmpty { "Unknown phone" }

    fun toJson() = jsonOf(
        "details" to json(details.map { (name, value) -> jsonOf("name" to json(name), "value" to json(value)) }),
        "maker" to json(maker),
        "model" to json(model),
        "system" to json(system),
    )

    companion object {
        private const val MAX_DETAILS = 40

        fun parse(json: Json.Obj) = Device(
            json.text("maker").orEmpty(),
            json.text("model").orEmpty(),
            json.text("system").orEmpty(),
            json.list("details").orEmpty().take(MAX_DETAILS).mapNotNull {
                val detail = it as? Json.Obj ?: return@mapNotNull null
                (detail.text("name") ?: return@mapNotNull null) to detail.text("value").orEmpty()
            },
        )
    }
}

/** Everything on the overview page except names, which the server has, and history, which is sent apart. */
data class Overview(
    val appVersion: String,
    /** `release` or `dev`, as in QuitLock's hello. */
    val build: String,
    val device: Device,
    /** QuitLock's own answer to `{"op":"status"}` (docs/src/protocol/sessions.md, "Status response"). */
    val status: Json.Obj,
    /** The whole config in force, or null before one has been enrolled. */
    val config: Json.Obj? = null,
    /** Why the last sync failed, if it did. */
    val lastError: String? = null,
) {
    fun toJson() = jsonOf(
        "app_version" to json(appVersion),
        "build" to json(build),
        "config" to config,
        "device" to device.toJson(),
        "last_error" to json(lastError),
        "status" to status,
    )

    companion object {
        fun parse(json: Json.Obj): Overview? = Overview(
            appVersion = json.text("app_version") ?: return null,
            build = json.text("build") ?: return null,
            device = Device.parse(json.obj("device") ?: return null),
            status = json.obj("status") ?: return null,
            config = json.obj("config"),
            lastError = json.text("last_error"),
        )
    }
}
