package org.quitlock.core

/** The config's lists that let an app run (docs/src/design/config.md). [wire] is the list's name there. */
enum class AppList(val wire: String) {
    ALLOWED("allowlist"),
    BROWSERS("browser_allowlist"),
}

/**
 * An installed app as "Choose apps" lists it (docs/src/guide/phone-app.md,
 * "Choosing apps").
 *
 * [title] is the app's own name for itself, made safe to show by
 * [AppChoices.cleanTitle], or null if it has none. Any app can call itself
 * anything, so a screen where someone approves a change shows [packageName]
 * beside it. [source] is where it came from, in words. [why] is what keeps
 * it from running under the config it was looked up for, or null if it runs.
 * [needs] are the lists that have to name it for it to run, the blocklist
 * aside. [blockable] is false for an app the phone cannot do without
 * ([AppRules.kept]): blocking it would do nothing.
 */
data class InstalledApp(
    val packageName: String,
    val title: String?,
    val source: String,
    val browser: Boolean,
    val why: AppRules.Reason?,
    val needs: Set<AppList>,
    val blockable: Boolean,
) {
    /** What to call it: its title, or its package if it has none. */
    val name: String get() = title ?: packageName
}

/**
 * What choosing an app does to the config. A choice only edits the copy that
 * someone then reviews and approves, so the delay, the partners and the
 * classifier apply to it as to any other change.
 */
object AppChoices {
    private const val SECTION = "apps"
    private const val BLOCKED = "blocklist"
    private val LISTS = listOf(BLOCKED) + AppList.entries.map { it.wire }

    /**
     * The lists that have to name [packageName] for it to run under [config],
     * leaving the config's own blocklist aside. [reason] answers what keeps
     * it from running under a config ([AppRules.reason]). A browser from an
     * unknown source, for one, needs both.
     */
    fun needs(packageName: String, config: Config, reason: (Config) -> AppRules.Reason?): Set<AppList> {
        var trial = config.copy(appBlocklist = config.appBlocklist - packageName)
        val needs = linkedSetOf<AppList>()
        // Each round adds a list or ends, and there are only so many lists.
        while (true) {
            val list = when (reason(trial)) {
                null, AppRules.Reason.BLOCKLIST -> return needs
                AppRules.Reason.BROWSER -> AppList.BROWSERS
                AppRules.Reason.STANDARD_BLOCKLIST, AppRules.Reason.VPN,
                AppRules.Reason.UNTRUSTED_SOURCE, AppRules.Reason.NEEDS_APPROVAL -> AppList.ALLOWED
            }
            if (!needs.add(list)) return needs
            trial = when (list) {
                AppList.ALLOWED -> trial.copy(appAllowlist = trial.appAllowlist + packageName)
                AppList.BROWSERS -> trial.copy(browserAllowlist = trial.browserAllowlist + packageName)
            }
        }
    }

    /** [draft] with [packageName] blocked. It stays on the lists that allow it: the blocklist wins over them. */
    fun block(draft: Json.Obj, packageName: String): Json.Obj =
        ConfigEdit.editList(draft, SECTION, BLOCKED) { it + packageName }

    /** [draft] with [packageName] off the blocklist and on every list it needs to run ([needs]). */
    fun allow(draft: Json.Obj, packageName: String, needs: Set<AppList>): Json.Obj =
        needs.fold(ConfigEdit.editList(draft, SECTION, BLOCKED) { it - packageName }) { config, list ->
            ConfigEdit.editList(config, SECTION, list.wire) { it + packageName }
        }

    /** [draft] with [packageName] on the lists it is on in [current], and off the others: the choice taken back. */
    fun undo(draft: Json.Obj, current: Json.Obj, packageName: String): Json.Obj =
        LISTS.fold(draft) { config, list ->
            val was = packageName in ConfigEdit.list(current, SECTION, list)
            // A list already as it was is left alone, down to how it is written.
            if (was == (packageName in ConfigEdit.list(config, SECTION, list))) config
            else ConfigEdit.editList(config, SECTION, list) { if (was) it + packageName else it - packageName }
        }

    /** Whether [draft] blocks [packageName] and [current] does not. */
    fun blocks(draft: Json.Obj, current: Json.Obj, packageName: String): Boolean =
        packageName in ConfigEdit.list(draft, SECTION, BLOCKED) && packageName !in ConfigEdit.list(current, SECTION, BLOCKED)

    /** Whether [draft] allows [packageName] more than [current] does, and does not block it. */
    fun allows(draft: Json.Obj, current: Json.Obj, packageName: String): Boolean {
        fun on(config: Json.Obj, list: String) = packageName in ConfigEdit.list(config, SECTION, list)
        return !on(draft, BLOCKED) && (on(current, BLOCKED) || AppList.entries.any { on(draft, it.wire) && !on(current, it.wire) })
    }

    /**
     * An app's title, made safe to show in a list: on one line, no longer
     * than [MAX_TITLE], and without the invisible characters that could turn
     * the words around it. Null if nothing is left.
     */
    fun cleanTitle(title: String): String? {
        val visible = buildString {
            for (char in title) when (Character.getType(char).toByte()) {
                Character.CONTROL, Character.LINE_SEPARATOR, Character.PARAGRAPH_SEPARATOR, Character.SPACE_SEPARATOR -> append(' ')
                Character.FORMAT -> Unit
                else -> append(char)
            }
        }.trim().replace(Regex(" +"), " ")
        if (visible.length <= MAX_TITLE) return visible.ifEmpty { null }
        // Not between the two halves of one character, such as an emoji.
        val end = if (Character.isHighSurrogate(visible[MAX_TITLE - 2])) MAX_TITLE - 2 else MAX_TITLE - 1
        return visible.take(end).trimEnd() + "…"
    }

    const val MAX_TITLE = 60
}
