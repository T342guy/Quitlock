package org.quitlock.core

/**
 * Changing one setting of a config as it is stored, for the screens that
 * edit a copy of it. Everything else stays as it was, keys this version does
 * not know included: going through [Config] would lose those.
 */
object ConfigEdit {
    private fun section(config: Json.Obj, name: String) = config[name] as? Json.Obj ?: Json.Obj(emptyMap())

    /** [config] with [key] in [section] set to [value]; null takes the key out. */
    fun set(config: Json.Obj, section: String, key: String, value: Json?): Json.Obj {
        val inner = section(config, section).fields
        return Json.Obj(config.fields + (section to Json.Obj(if (value == null) inner - key else inner + (key to value))))
    }

    /** The entries of the list [key] in [section]. */
    fun list(config: Json.Obj, section: String, key: String): Set<String> =
        (section(config, section)[key] as? Json.Arr)?.items.orEmpty().mapNotNull { (it as? Json.Str)?.value }.toSet()

    /** [config] with that list replaced by what [change] makes of it, sorted. */
    fun editList(config: Json.Obj, section: String, key: String, change: (Set<String>) -> Set<String>): Json.Obj =
        set(config, section, key, Json.Arr(change(list(config, section, key)).sorted().map(Json::Str)))
}
