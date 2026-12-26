package org.quitlock

import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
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
 * Propose a config change on the phone (docs/src/guide/phone-app.md,
 * "Changing a setting on the phone"). The owner edits a copy of the config
 * in force here and in [AppsActivity], then reviews and approves it in
 * [ReviewActivity]. Nothing changes before that.
 */
class ConfigActivity : QuitLockActivity() {
    private val words by lazy { ConfigWords(this) }

    /** The config in force, as stored (unknown keys and all), and parsed. */
    private lateinit var currentJson: Json.Obj
    private lateinit var current: Config

    /** The edited copy. Only known keys are ever replaced in it. */
    private lateinit var draft: Json.Obj

    private var hasSecret = false
    private var armed = false
    private var counting = false
    private var waiting = false

    /** The names of the apps on the lists, by package. */
    private var names = emptyMap<String, String>()

    private lateinit var body: LinearLayout
    private lateinit var bar: ReviewBar

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val scroll = ScrollView(this).apply { addView(body) }
        bar = ReviewBar(this, framed(getString(R.string.propose_change), scroll)) { startActivity(ReviewActivity.of(this, draft)) }
        ConfigDraft.saved(savedInstanceState)?.let { draft = it }
    }

    override fun onResume() {
        super.onResume()
        load()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        if (::draft.isInitialized) ConfigDraft.save(outState, draft)
    }

    private class Loaded(val lifecycle: Lifecycle, val enrolment: org.quitlock.core.Enrolment, val counting: Boolean, val names: Map<String, String>)

    private fun load() {
        val edited = if (::draft.isInitialized) Config.parse(draft) else null
        background({
            val enrolment = core.enforcer.store.load()
            val config = enrolment.config?.let(Config::parse)
            val listed = listOfNotNull(config, edited).flatMap { APP_LISTS.flatMap { list -> list(it) } }.toSet()
            val names = config?.let { core.enforcer.apps.describe(listed, it).associate { app -> app.packageName to app.name } }.orEmpty()
            Loaded(core.enforcer.lifecycle, enrolment, core.engine.current() != null, names)
        }) { loaded ->
            val json = loaded.enrolment.config
            val parsed = json?.let(Config::parse)
            if (loaded.lifecycle == Lifecycle.NOT_OWNER || json == null || parsed == null || loaded.enrolment.deviceId == null) {
                body.removeAllViews()
                body.addView(text(getString(R.string.settings_protection_none), 15f, R.color.ink))
                return@background
            }
            currentJson = json
            current = parsed
            hasSecret = loaded.enrolment.ownerSecret != null
            armed = loaded.lifecycle == Lifecycle.ARMED
            counting = loaded.counting
            waiting = loaded.enrolment.waiting != null
            names = names + loaded.names
            if (!::draft.isInitialized) draft = json
            build()
        }
    }

    // --- Editing the draft ------------------------------------------------

    private fun set(section: String, key: String, value: Json) {
        draft = ConfigEdit.set(draft, section, key, value)
        build()
    }

    // --- The form ---------------------------------------------------------

    private class ListField(val section: String, val key: String, val setting: Setting, val hint: Int, val apps: Boolean)

    private val lists = listOf(
        ListField("apps", "blocklist", Setting.APP_BLOCKLIST, R.string.hint_package, apps = true),
        ListField("apps", "allowlist", Setting.APP_ALLOWLIST, R.string.hint_package, apps = true),
        ListField("apps", "browser_allowlist", Setting.BROWSER_ALLOWLIST, R.string.hint_package, apps = true),
        ListField("apps", "trusted_installers", Setting.TRUSTED_INSTALLERS, R.string.hint_package, apps = true),
        ListField("chrome", "url_blocklist", Setting.URL_BLOCKLIST, R.string.hint_url, apps = false),
        ListField("chrome", "url_allowlist", Setting.URL_ALLOWLIST, R.string.hint_url, apps = false),
    )

    private fun build() {
        val proposed = Config.parse(draft) ?: current
        body.removeAllViews()
        body.addView(text(getString(R.string.propose_intro), 15f, R.color.ink_soft).apply { setPadding(dp(4), 0, dp(4), dp(12)) })
        // Say before any editing what the phone would refuse, or could not take from here.
        if (waiting || counting) {
            notice(body, Tone.WAITING, R.drawable.ic_hourglass, getString(if (waiting) R.string.propose_blocked_waiting else R.string.propose_blocked_counting))
        }
        if (!hasSecret) {
            notice(body, Tone.WAITING, R.drawable.ic_alert, getString(R.string.propose_needs_secret))
        }

        val main = card(body)
        main.addView(sectionTitle(R.string.config_main))
        valueRow(main, Setting.DELAY_TIER, tierText(proposed.delayTier)) {
            val tiers = DelayTier.entries
            choose(Setting.DELAY_TIER, tiers.map(::tierText), tiers.indexOf(proposed.delayTier)) { set("delay", "tier", Json.Str(tiers[it].wire)) }
        }
        valueRow(main, Setting.DNS_HOST, proposed.dnsHost) { editHost(proposed) }
        valueRow(main, Setting.DNS_FALLBACK, words.fallbackText(proposed.dnsFallback)) { editFallback(proposed) }
        valueRow(main, Setting.INSTALL_POLICY, words.policyName(proposed.installPolicy)) {
            val policies = InstallPolicy.entries
            choose(Setting.INSTALL_POLICY, policies.map(words::policyName), policies.indexOf(proposed.installPolicy)) {
                set("apps", "install_policy", Json.Str(policies[it].wire))
            }
        }
        valueRow(main, Setting.SAFESEARCH, words.onOff(proposed.forceSafeSearch)) {
            set("chrome", "force_safesearch", Json.Bool(!proposed.forceSafeSearch))
        }
        valueRow(main, Setting.NO_INCOGNITO, words.onOff(proposed.disableIncognito)) {
            set("chrome", "disable_incognito", Json.Bool(!proposed.disableIncognito))
        }
        valueRow(main, Setting.SAFE_SITES, words.onOff(proposed.safeSites)) {
            set("chrome", "safe_sites", Json.Bool(!proposed.safeSites))
        }
        valueRow(main, Setting.WIFI, words.onOff(proposed.wifi)) {
            set("connect", "wifi", Json.Bool(!proposed.wifi))
        }

        appsCard()
        serviceCard(proposed)
        for (field in lists) {
            val box = card(body)
            box.addView(sectionTitle(words.settingName(field.setting)))
            val entries = ConfigEdit.list(draft, field.section, field.key).sorted()
            if (entries.isEmpty()) box.addView(text(getString(R.string.list_empty), 15f, R.color.ink_soft).apply { setPadding(0, dp(6), 0, 0) })
            for (entry in entries) {
                val row = LinearLayout(this).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = Gravity.CENTER_VERTICAL
                }
                row.addView(entry(entry, if (field.apps) names[entry] else null), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
                row.addView(
                    iconButton(R.drawable.ic_close, R.string.remove_entry) {
                        draft = ConfigEdit.editList(draft, field.section, field.key) { it - entry }
                        build()
                    }.apply {
                        contentDescription = getString(R.string.remove_entry_named, entry)
                    }
                )
                box.addView(row)
            }
            button(box, R.string.add_entry, Style.RAISED) { addEntry(field) }
        }

        val changes = ConfigDiff.of(current, proposed)
        if (changes.isNotEmpty()) button(body, R.string.propose_reset, Style.RAISED) {
            draft = currentJson
            build()
        }
        bar.show(
            changes.size,
            when {
                !armed -> getString(R.string.review_unarmed)
                changes.all { it.tightening } -> getString(R.string.review_at_once)
                else -> getString(R.string.review_waits, hours(current.delayTier))
            },
        )
    }

    /** One entry of a list; an app that is installed shows its name, with its package under it. */
    private fun entry(value: String, name: String?) = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        if (name != null && name != value) {
            addView(text(name, 15f, R.color.ink).apply { typeface = Fonts.semibold(this@ConfigActivity) })
            addView(text(value, 13f, R.color.ink_muted))
        } else {
            addView(text(value, 15f, R.color.ink))
        }
    }

    /** The way to block and allow apps by name; the lists below take packages, for an app that is not on this phone. */
    private fun appsCard() {
        val box = card(body)
        box.addView(sectionTitle(R.string.apps_choose_title))
        box.addView(text(getString(R.string.apps_choose_intro), 15f, R.color.ink_soft).apply { setPadding(0, dp(6), 0, 0) })
        button(box, R.string.apps_choose, Style.RAISED) {
            startForResult(AppsActivity.of(this, draft)) { _, data ->
                ConfigDraft.of(data)?.let { draft = it }
            }
        }
    }

    /** Block a service's app and web sites in one step ([Services]): they go on the lists below, to review and send. */
    private fun serviceCard(proposed: Config) {
        val box = card(body)
        box.addView(sectionTitle(R.string.block_service))
        box.addView(text(getString(R.string.block_service_intro), 15f, R.color.ink_soft).apply { setPadding(0, dp(6), 0, 0) })
        val left = Services.KNOWN.filterNot { Services.isBlocked(proposed, it) }
        if (left.isEmpty()) {
            val names = Services.KNOWN.joinToString { it.name }
            box.addView(text(getString(R.string.block_service_none_left, names), 15f, R.color.ink).apply { setPadding(0, dp(8), 0, 0) })
            return
        }
        button(box, R.string.block_service_choose, Style.RAISED) {
            Sheet(this, getString(R.string.block_service)).choices(left.map { it.name }) { blockService(left[it]) }.show()
        }
    }

    private fun blockService(service: Services.Service) {
        val next = Services.block(draft, service)
        // The same check the phone makes on any config: a full list takes no more.
        if (Config.parse(next) == null) {
            trace.warn("a service could not be added: the config would not be valid", "then" to "the draft stays as it was")
            message(getString(R.string.config_bad_entry))
            return
        }
        // Not which one: it is the user's own choice until the phone acts on it.
        trace.info("a service added to the blocked lists, to review", "apps" to service.packages.size, "sites" to service.sites.size)
        draft = next
        build()
    }

    private fun valueRow(parent: LinearLayout, setting: Setting, value: String, onClick: () -> Unit) {
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            minimumHeight = dp(52)
            setPadding(0, dp(8), 0, dp(8))
            tappable(14, onClick = onClick)
        }
        row.addView(text(words.settingName(setting), 13f, R.color.ink_muted))
        row.addView(text(value, 16f, R.color.ink))
        parent.addView(row, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    }

    private fun choose(setting: Setting, options: List<String>, selected: Int, onChosen: (Int) -> Unit) {
        Sheet(this, words.settingName(setting)).choices(options, selected) { if (it != selected) onChosen(it) }.show()
    }

    /** A sheet with one line to fill in; [accept] returns an error to show, or null to close. */
    private fun ask(title: String, initial: String, hint: Int, accept: (String) -> String?) {
        val input = EditText(this).apply {
            setText(initial)
            setHint(hint)
            isSingleLine = true
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
            setSelection(initial.length)
            asField()
        }
        val error = text("", 14f, R.color.loosening_text).apply { shown(false) }
        val sheet = Sheet(this, title).add(input).add(error)
        sheet.button(android.R.string.ok, Style.HELD, stays = true) {
            val problem = accept(input.text.toString().trim())
            if (problem == null) {
                sheet.close()
            } else {
                error.text = problem
                error.shown(true)
            }
        }
        sheet.button(R.string.cancel, Style.RAISED)
        sheet.show(input)
    }

    private fun editHost(proposed: Config) {
        ask(words.settingName(Setting.DNS_HOST), proposed.dnsHost, R.string.hint_host) { host ->
            if (!Hostnames.isValid(host)) return@ask getString(R.string.config_bad_host)
            // The phone refuses a config whose two filters share a provider.
            val fallback = proposed.dnsFallback
            if (fallback != null && Hostnames.sameProvider(host, fallback)) return@ask getString(R.string.config_same_provider_as_fallback)
            set("dns", "provider_host", Json.Str(host.lowercase()))
            null
        }
    }

    /** The fallback filter: a host on another provider than the DNS filter, or empty for none. */
    private fun editFallback(proposed: Config) {
        ask(words.settingName(Setting.DNS_FALLBACK), proposed.dnsFallback.orEmpty(), R.string.hint_fallback) { host ->
            if (host.isEmpty()) {
                draft = ConfigEdit.set(draft, "dns", "fallback_host", null)
                build()
                return@ask null
            }
            if (!Hostnames.isValid(host)) return@ask getString(R.string.config_bad_host)
            if (Hostnames.sameProvider(proposed.dnsHost, host)) return@ask getString(R.string.config_same_provider)
            set("dns", "fallback_host", Json.Str(host.lowercase()))
            null
        }
    }

    private fun addEntry(field: ListField) {
        ask(words.settingName(field.setting), "", field.hint) { entry ->
            if (entry.isEmpty()) return@ask getString(R.string.config_bad_entry)
            val next = ConfigEdit.editList(draft, field.section, field.key) { it + entry }
            // The same check the phone makes on any config.
            if (Config.parse(next) == null) return@ask getString(if (field.apps) R.string.config_bad_package else R.string.config_bad_entry)
            draft = next
            build()
            null
        }
    }

    companion object {
        /** What the lists this editor shows as apps hold, to look their names up. */
        private val APP_LISTS = listOf(Config::appBlocklist, Config::appAllowlist, Config::browserAllowlist, Config::trustedInstallers)
    }
}
