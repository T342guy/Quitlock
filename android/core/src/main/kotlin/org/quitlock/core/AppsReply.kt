package org.quitlock.core

/**
 * The answers to the `apps` and `app_icons` requests
 * (docs/src/protocol/sessions.md, "The apps"): what the computer's own Choose
 * apps window shows. Made when the computer asks, and kept nowhere.
 */
object AppsReply {
    /** Even with the longest names, this many apps fit in one frame. No phone comes near it. */
    const val MAX_APPS = 1300

    /** This many icons of [MAX_ICON_BYTES] fit in one frame. */
    const val MAX_ICONS = 12

    /** An icon this many pixels square is never larger as a PNG than [MAX_ICON_BYTES]. */
    const val ICON_PIXELS = 96
    const val MAX_ICON_BYTES = 40 * 1024

    /** The apps, sorted by package so the answer does not depend on the order they were found in. */
    fun apps(apps: List<InstalledApp>): Json.Obj {
        // Those kept from running first, only for deciding what to leave out.
        val sent = apps.sortedWith(compareBy({ it.why == null }, { it.packageName })).take(MAX_APPS).sortedBy { it.packageName }
        return Json.Obj(mapOf("apps" to Json.Arr(sent.map(::app))))
    }

    private fun app(app: InstalledApp): Json {
        val fields = linkedMapOf<String, Json>(
            "package" to Json.Str(app.packageName),
            "source" to Json.Str(app.source),
            "browser" to Json.Bool(app.browser),
            "blockable" to Json.Bool(app.blockable),
        )
        app.title?.let { fields["title"] = Json.Str(it) }
        app.why?.let { fields["why"] = Json.Str(it.wire) }
        if (app.needs.isNotEmpty()) fields["needs"] = Json.Arr(app.needs.map { Json.Str(it.wire) })
        return Json.Obj(fields)
    }

    /** The packages an `app_icons` request names, or null if it is not a proper one. */
    fun iconsAsked(request: Json.Obj): List<String>? {
        val items = (request["packages"] as? Json.Arr)?.items ?: return null
        if (items.size > MAX_ICONS) return null
        return items.map { (it as? Json.Str)?.value ?: return null }
    }

    /** The icons found, each a PNG. One that is missing or too large is left out: the computer then shows a letter. */
    fun icons(pictures: Map<String, ByteArray>): Json.Obj = Json.Obj(
        mapOf(
            "icons" to Json.Arr(
                pictures.filterValues { it.size <= MAX_ICON_BYTES }.map { (name, png) ->
                    Json.Obj(mapOf("package" to Json.Str(name), "png" to Json.Str(Bytes(png).toHex())))
                }
            )
        )
    )
}
