package org.quitlock

import android.text.InputType
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.EditText
import android.widget.LinearLayout
import dev.t342.tracemark.logger
import org.quitlock.core.Config
import org.quitlock.core.ConfigDiff
import org.quitlock.core.ConfigEdit
import org.quitlock.core.DelayTier
import org.quitlock.core.Hostnames
import org.quitlock.core.InstallPolicy
import org.quitlock.core.Json
import org.quitlock.core.Lifecycle
import org.quitlock.core.Services
import org.quitlock.core.Setting

/** The developer log (docs/src/dev/debugging.md): the screens share one name. */
private val trace = logger("Screens")

/**
 * The Protection tab of Settings (docs/src/guide/phone-app.md, "Changing a
 * setting on the phone"): the config in force, a row for each setting, and
 * where to change it. A tap edits a copy, here and in [AppsActivity], and
 * marks what differs; the [barView] at the bottom then leads to
 * [ReviewActivity], which sends it. Nothing changes before that.
 * [saved] is the copy from before Android closed the screen.
 */
internal class ProtectionSettings(private val host: QuitLockActivity, column: LinearLayout, barView: LinearLayout, saved: Json.Obj?) {
    private val words = ConfigWords(host)

    /** The edited copy; null until the phone has been read. Only known keys are ever replaced in it. */
    var draft: Json.Obj? = saved
        private set

    /** The config in force, as stored (unknown keys and all), and parsed. */
    private var currentJson: Json.Obj? = null
    private var current = Config.DEFAULT
    private var armed = false
    private var barWanted = false

    /** The names of the apps on the lists, by package. */
    private var names = emptyMap<String, String>()

    private val nothingYet = host.card(column).apply { addView(host.text(host.getString(R.string.settings_protection_none), 15f, R.color.ink)) }
    private val body = LinearLayout(host).apply {
        orientation = LinearLayout.VERTICAL
        column.addView(this)
    }
    private val waiting = host.notice(body, Tone.WAITING, R.drawable.ic_hourglass, host.getString(R.string.propose_blocked_waiting))
    private val counting = host.notice(body, Tone.WAITING, R.drawable.ic_hourglass, host.getString(R.string.propose_blocked_counting))
    private val needsSecret = host.notice(body, Tone.WAITING, R.drawable.ic_alert, host.getString(R.string.propose_needs_secret))
    private val rows = mutableMapOf<Setting, SettingRow>()
    private val bar = ReviewBar(host, barView) { draft?.let { host.startActivity(ReviewActivity.of(host, it)) } }

    private class ListField(val section: String, val key: String, val setting: Setting, val hint: Int, val apps: Boolean)

    private val lists = listOf(
        ListField("apps", "blocklist", Setting.APP_BLOCKLIST, R.string.hint_package, apps = true),
        ListField("apps", "allowlist", Setting.APP_ALLOWLIST, R.string.hint_package, apps = true),
        ListField("apps", "browser_allowlist", Setting.BROWSER_ALLOWLIST, R.string.hint_package, apps = true),
        ListField("apps", "trusted_installers", Setting.TRUSTED_INSTALLERS, R.string.hint_package, apps = true),
        ListField("chrome", "url_blocklist", Setting.URL_BLOCKLIST, R.string.hint_url, apps = false),
        ListField("chrome", "url_allowlist", Setting.URL_ALLOWLIST, R.string.hint_url, apps = false),
    )

    init {
        body.addView(host.text(host.getString(R.string.propose_intro), 15f, R.color.ink_soft).apply { setPadding(host.dp(12), host.dp(4), host.dp(12), host.dp(12)) })

        val main = host.settingsIsland(body)
        value(main, Setting.DELAY_TIER) { proposed ->
            val tiers = DelayTier.entries
            choose(Setting.DELAY_TIER, tiers.map(host::tierText), tiers.indexOf(proposed.delayTier)) { set("delay", "tier", Json.Str(tiers[it].wire)) }
        }
        value(main, Setting.DNS_HOST, ::editHost)
        value(main, Setting.DNS_FALLBACK, ::editFallback)
        flag(main, Setting.SAFESEARCH, "chrome", "force_safesearch", Config::forceSafeSearch)
        flag(main, Setting.NO_INCOGNITO, "chrome", "disable_incognito", Config::disableIncognito)
        flag(main, Setting.SAFE_SITES, "chrome", "safe_sites", Config::safeSites)
        flag(main, Setting.WIFI, "connect", "wifi", Config::wifi)

        val apps = host.settingsIsland(body, R.string.settings_apps)
        SettingRow(host, apps, R.string.apps_choose_title) { chooseApps() }
        value(apps, Setting.INSTALL_POLICY) { proposed ->
            val policies = InstallPolicy.entries
            choose(Setting.INSTALL_POLICY, policies.map(words::policyName), policies.indexOf(proposed.installPolicy)) {
                set("apps", "install_policy", Json.Str(policies[it].wire))
            }
        }
        lists.filter { it.apps }.forEach { list(apps, it) }

        val sites = host.settingsIsland(body, R.string.settings_sites)
        SettingRow(host, sites, R.string.block_service) { chooseService() }
        lists.filterNot { it.apps }.forEach { list(sites, it) }
    }

    private val reset = host.button(body, R.string.propose_reset, QuitLockActivity.Style.RAISED) { edit(currentJson) }

    /** A setting with a sheet of its own to choose or type in. */
    private fun value(parent: LinearLayout, setting: Setting, onTap: (Config) -> Unit) {
        rows[setting] = SettingRow(host, parent, words.settingTitle(setting)) { onTap(proposed()) }
    }

    /** On or off, which a tap turns round. In words and not a switch, since a switch would look done. */
    private fun flag(parent: LinearLayout, setting: Setting, section: String, key: String, now: (Config) -> Boolean) {
        rows[setting] = SettingRow(host, parent, words.settingTitle(setting), SettingRow.End.NOTHING) { set(section, key, Json.Bool(!now(proposed()))) }
    }

    private fun list(parent: LinearLayout, field: ListField) {
        rows[field.setting] = SettingRow(host, parent, words.settingTitle(field.setting)) { openList(field) }
    }

    // --- Showing ------------------------------------------------------------

    fun show(snap: SettingsSnapshot): Unit = with(host) {
        nothingYet.shown(!snap.ready)
        body.shown(snap.ready)
        val config = snap.config
        if (!snap.ready || config == null) return
        current = config
        currentJson = snap.enrolment.config
        armed = snap.lifecycle == Lifecycle.ARMED
        names = names + snap.names
        // Say before any editing what the phone would refuse, or could not take from here.
        val waits = snap.enrolment.waiting != null
        waiting.shown(waits)
        counting.shown(snap.counting && !waits)
        needsSecret.shown(snap.enrolment.ownerSecret == null)
        edit(draft ?: currentJson)
    }

    /** The bar belongs to this tab, and shows only while there is something to review. */
    fun showBar(wanted: Boolean) {
        barWanted = wanted
        render()
    }

    private fun proposed() = draft?.let(Config::parse) ?: current

    private fun edit(next: Json.Obj?) {
        draft = next
        render()
    }

    private fun set(section: String, key: String, value: Json?) = edit(draft?.let { ConfigEdit.set(it, section, key, value) })

    private fun render() = with(host) {
        val proposed = proposed()
        val changes = if (currentJson == null) emptyList() else ConfigDiff.of(current, proposed)
        val edited = changes.map { it.setting }.toSet()
        for ((setting, row) in rows) {
            row.detail = detail(setting, proposed)
            row.changed = setting in edited
        }
        reset.shown(changes.isNotEmpty())
        bar.show(
            if (barWanted) changes.size else 0,
            when {
                !armed -> getString(R.string.review_unarmed)
                changes.all { it.tightening } -> getString(R.string.review_at_once)
                else -> getString(R.string.review_waits, hours(current.delayTier))
            },
        )
    }

    private fun detail(setting: Setting, config: Config): String = when (setting) {
        Setting.DELAY_TIER -> host.tierText(config.delayTier)
        Setting.DNS_HOST -> config.dnsHost
        Setting.DNS_FALLBACK -> words.fallbackText(config.dnsFallback)
        Setting.INSTALL_POLICY -> words.policyName(config.installPolicy)
        Setting.SAFESEARCH -> words.onOff(config.forceSafeSearch)
        Setting.NO_INCOGNITO -> words.onOff(config.disableIncognito)
        Setting.SAFE_SITES -> words.onOff(config.safeSites)
        Setting.WIFI -> words.onOff(config.wifi)
        else -> lists.firstOrNull { it.setting == setting }?.let { few(entries(it)) }.orEmpty()
    }

    private fun entries(field: ListField): List<String> = draft?.let { ConfigEdit.list(it, field.section, field.key).sorted() }.orEmpty()

    /** The first entries by name, and how many more there are. */
    private fun few(entries: List<String>): String {
        if (entries.isEmpty()) return host.getString(R.string.list_empty)
        val first = entries.take(FEW).joinToString { names[it] ?: it }
        return if (entries.size <= FEW) first else host.getString(R.string.list_more, first, entries.size - FEW)
    }

    // --- Changing a setting ---------------------------------------------------

    private fun choose(setting: Setting, options: List<String>, selected: Int, onChosen: (Int) -> Unit) {
        Sheet(host, words.settingName(setting)).choices(options, selected) { if (it != selected) onChosen(it) }.show()
    }

    /** A sheet with one line to fill in; [accept] returns an error to show, or null to close. [closed] runs however it closes. */
    private fun ask(title: String, initial: String, hint: Int, closed: () -> Unit = {}, accept: (String) -> String?) = with(host) {
        val input = EditText(this).apply {
            setText(initial)
            setHint(hint)
            isSingleLine = true
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
            setSelection(initial.length)
            asField()
        }
        val error = text("", 14f, R.color.loosening_text).apply { shown(false) }
        val sheet = Sheet(this, title).add(input).add(error).closed(closed)
        sheet.button(android.R.string.ok, QuitLockActivity.Style.HELD, stays = true) {
            val problem = accept(input.text.toString().trim())
            if (problem == null) {
                sheet.close()
            } else {
                error.text = problem
                error.shown(true)
            }
        }
        sheet.button(R.string.cancel, QuitLockActivity.Style.RAISED)
        sheet.show(input)
    }

    private fun editHost(proposed: Config) {
        ask(words.settingName(Setting.DNS_HOST), proposed.dnsHost, R.string.hint_host) { typed ->
            if (!Hostnames.isValid(typed)) return@ask host.getString(R.string.config_bad_host)
            // The phone refuses a config whose two filters share a provider.
            val fallback = proposed.dnsFallback
            if (fallback != null && Hostnames.sameProvider(typed, fallback)) return@ask host.getString(R.string.config_same_provider_as_fallback)
            set("dns", "provider_host", Json.Str(typed.lowercase()))
            null
        }
    }

    /** The fallback filter: a host on another provider than the DNS filter, or empty for none. */
    private fun editFallback(proposed: Config) {
        ask(words.settingName(Setting.DNS_FALLBACK), proposed.dnsFallback.orEmpty(), R.string.hint_fallback) { typed ->
            when {
                typed.isEmpty() -> set("dns", "fallback_host", null)
                !Hostnames.isValid(typed) -> return@ask host.getString(R.string.config_bad_host)
                Hostnames.sameProvider(proposed.dnsHost, typed) -> return@ask host.getString(R.string.config_same_provider)
                else -> set("dns", "fallback_host", Json.Str(typed.lowercase()))
            }
            null
        }
    }

    // --- Lists ----------------------------------------------------------------

    /** Everything on a list, to take off again or add to by hand: an app by its package, for one that is not on this phone. */
    private fun openList(field: ListField) {
        val shown = LinearLayout(host).apply { orientation = LinearLayout.VERTICAL }
        fun fill() {
            shown.removeAllViews()
            val entries = entries(field)
            if (entries.isEmpty()) shown.addView(host.text(host.getString(R.string.list_empty), 15f, R.color.ink_soft))
            for (entry in entries) shown.addView(entry(entry, if (field.apps) names[entry] else null) {
                edit(draft?.let { ConfigEdit.editList(it, field.section, field.key) { list -> list - entry } })
                fill()
            })
        }
        fill()
        Sheet(host, words.settingName(field.setting)).add(shown).run {
            button(R.string.add_entry, QuitLockActivity.Style.RAISED) { addEntry(field) }
            button(R.string.done, QuitLockActivity.Style.RAISED)
            show()
        }
    }

    /** One entry of a list; an app that is installed shows its name, with its package under it. */
    private fun entry(value: String, name: String?, onRemove: () -> Unit) = with(host) {
        LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            addView(LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                if (name != null && name != value) {
                    addView(text(name, 15f, R.color.ink).apply { typeface = Fonts.semibold(context) })
                    addView(text(value, 13f, R.color.ink_muted))
                } else {
                    addView(text(value, 15f, R.color.ink))
                }
            }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            addView(iconButton(R.drawable.ic_close, R.string.remove_entry, onClick = onRemove).apply { contentDescription = getString(R.string.remove_entry_named, value) })
        }
    }

    private fun addEntry(field: ListField) {
        ask(words.settingName(field.setting), "", field.hint, closed = { openList(field) }) { entry ->
            if (entry.isEmpty()) return@ask host.getString(R.string.config_bad_entry)
            val next = draft?.let { ConfigEdit.editList(it, field.section, field.key) { list -> list + entry } }
            // The same check the phone makes on any config.
            if (next == null || Config.parse(next) == null) return@ask host.getString(if (field.apps) R.string.config_bad_package else R.string.config_bad_entry)
            edit(next)
            null
        }
    }

    // --- Apps and services by name ----------------------------------------------

    private fun chooseApps() {
        host.startForResult(AppsActivity.of(host, draft)) { _, data -> ConfigDraft.of(data)?.let(::edit) }
    }

    /** Block a service's app and web sites in one step ([Services]): they go on the lists, to review and send. */
    private fun chooseService() {
        val left = Services.KNOWN.filterNot { Services.isBlocked(proposed(), it) }
        if (left.isEmpty()) {
            host.message(host.getString(R.string.block_service_none_left, Services.KNOWN.joinToString { it.name }))
            return
        }
        Sheet(host, host.getString(R.string.block_service)).words(host.getString(R.string.block_service_intro))
            .choices(left.map { it.name }) { blockService(left[it]) }.show()
    }

    private fun blockService(service: Services.Service) {
        val next = draft?.let { Services.block(it, service) }
        // The same check the phone makes on any config: a full list takes no more.
        if (next == null || Config.parse(next) == null) {
            trace.warn("a service could not be added: the config would not be valid", "then" to "the draft stays as it was")
            host.message(host.getString(R.string.config_bad_entry))
            return
        }
        // Not which one: it is the user's own choice until the phone acts on it.
        trace.info("a service added to the blocked lists, to review", "apps" to service.packages.size, "sites" to service.sites.size)
        edit(next)
    }

    companion object {
        /** How many entries of a list its row names. */
        private const val FEW = 2

        /** What the lists shown as apps hold. */
        private val APP_LISTS = listOf(Config::appBlocklist, Config::appAllowlist, Config::browserAllowlist, Config::trustedInstallers)

        /** The names of the apps on the lists of [config] and of the edited [draft]. Off the main thread. */
        fun names(core: Core, config: Json.Obj?, draft: Json.Obj?): Map<String, String> {
            val inForce = config?.let(Config::parse) ?: return emptyMap()
            val listed = listOfNotNull(inForce, draft?.let(Config::parse)).flatMap { APP_LISTS.flatMap { list -> list(it) } }.toSet()
            return core.enforcer.apps.describe(listed, inForce).associate { it.packageName to it.name }
        }
    }
}
