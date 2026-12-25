package org.quitlock

import android.app.AlertDialog
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import dev.t342.tracemark.logger
import org.quitlock.core.Approval
import org.quitlock.core.Config
import org.quitlock.core.ConfigDiff
import org.quitlock.core.DelayTier
import org.quitlock.core.Hostnames
import org.quitlock.core.InstallPolicy
import org.quitlock.core.Json
import org.quitlock.core.Lifecycle
import org.quitlock.core.ResultCode
import org.quitlock.core.Role
import org.quitlock.core.SecretKind
import org.quitlock.core.Services
import org.quitlock.core.Setting

/** The developer log (docs/src/dev/debugging.md): the screens share one name. */
private val trace = logger("Screens")

/**
 * Propose a config change on the phone (docs/src/guide/phone-app.md,
 * "Changing a setting on the phone"). The owner edits a copy of the config
 * in force, reviews every change, and approves it with their phone PIN
 * or password. From there it is handled exactly like a change
 * from the computer: tightening applies at once; loosening waits out the
 * delay, and in partner mode needs the partner too.
 */
class ConfigActivity : QuitLockActivity() {
    private val words by lazy { ConfigWords(this) }
    private val approvals by lazy { Approvals(this) }

    /** The config in force, as stored (unknown keys and all), and parsed. */
    private lateinit var currentJson: Json.Obj
    private lateinit var current: Config

    /** The edited copy. Only known keys are ever replaced in it. */
    private lateinit var draft: Json.Obj

    private var ownerSecret: SecretKind? = null
    private var partnerSecret = false
    private var partnerKeys = 0
    private var partnered = false
    private var armed = false
    private var counting = false
    private var waiting = false

    private lateinit var body: LinearLayout

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val column = screen(getString(R.string.propose_change), back = true)
        body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        column.addView(body)
        // Edits survive Android rebuilding the screen.
        savedInstanceState?.getString(STATE_DRAFT)?.let { saved ->
            (org.quitlock.core.CanonicalJson.parse(saved.toByteArray(Charsets.UTF_8)) as? Json.Obj)?.let { draft = it }
        }
        load()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        if (::draft.isInitialized) {
            outState.putString(STATE_DRAFT, String(org.quitlock.core.CanonicalJson.encode(draft), Charsets.UTF_8))
        }
    }

    private class Loaded(val lifecycle: Lifecycle, val enrolment: org.quitlock.core.Enrolment, val counting: Boolean)

    private fun load() {
        background({ Loaded(core.enforcer.lifecycle, core.enforcer.store.load(), core.engine.current() != null) }) { loaded ->
            val json = loaded.enrolment.config
            val parsed = json?.let(Config::parse)
            if (loaded.lifecycle == Lifecycle.NOT_OWNER || json == null || parsed == null || loaded.enrolment.deviceId == null) {
                body.removeAllViews()
                body.addView(text(getString(R.string.settings_protection_none), 15f, R.color.text))
                return@background
            }
            currentJson = json
            current = parsed
            ownerSecret = loaded.enrolment.ownerSecret?.kind
            partnerSecret = loaded.enrolment.partnerSecret != null
            partnerKeys = loaded.enrolment.partnerKeys.size
            partnered = loaded.enrolment.hasPartner
            armed = loaded.lifecycle == Lifecycle.ARMED
            counting = loaded.counting
            waiting = loaded.enrolment.waiting != null
            if (!::draft.isInitialized) {
                draft = json
                intent.getStringExtra(EXTRA_ALLOW_APP)?.let { app ->
                    val browser = intent.getBooleanExtra(EXTRA_BROWSER, false)
                    draft = edit(draft, "apps", if (browser) "browser_allowlist" else "allowlist") { list -> Json.Arr(addTo(list, app)) }
                }
            }
            build()
        }
    }

    // --- Editing the draft ------------------------------------------------

    private fun section(config: Json.Obj, name: String) = config[name] as? Json.Obj ?: Json.Obj(emptyMap())

    /** [config] with [key] in [section] replaced by what [change] makes of the old value. */
    private fun edit(config: Json.Obj, section: String, key: String, change: (Json?) -> Json): Json.Obj {
        val inner = section(config, section)
        return Json.Obj(config.fields + (section to Json.Obj(inner.fields + (key to change(inner[key])))))
    }

    private fun strings(value: Json?): List<String> = (value as? Json.Arr)?.items.orEmpty().mapNotNull { (it as? Json.Str)?.value }

    private fun addTo(list: Json?, entry: String): List<Json> = (strings(list) + entry).distinct().sorted().map(Json::Str)

    private fun set(section: String, key: String, value: Json) {
        draft = edit(draft, section, key) { value }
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
        body.addView(text(getString(R.string.propose_intro), 14f, R.color.text_muted).apply { setPadding(dp(4), 0, dp(4), dp(12)) })
        // Say before any editing what the phone would refuse, or could not take from here.
        if (waiting || counting) {
            card(body, accent = R.color.pending).addView(
                text(getString(if (waiting) R.string.propose_blocked_waiting else R.string.propose_blocked_counting), 14f, R.color.text)
            )
        }
        if (ownerSecret == null) {
            card(body, accent = R.color.pending).addView(text(getString(R.string.propose_needs_secret), 14f, R.color.text))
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

        serviceCard(proposed)
        for (field in lists) {
            val box = card(body)
            box.addView(sectionTitle(words.settingName(field.setting)))
            val entries = strings(section(draft, field.section)[field.key])
            if (entries.isEmpty()) box.addView(text(getString(R.string.list_empty), 14f, R.color.text_muted).apply { setPadding(0, dp(6), 0, 0) })
            for (entry in entries) {
                val row = LinearLayout(this).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = Gravity.CENTER_VERTICAL
                }
                row.addView(text(entry, 14f, R.color.text), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
                row.addView(
                    iconButton(R.drawable.ic_close, R.string.remove_entry) {
                        draft = edit(draft, field.section, field.key) { list -> Json.Arr(strings(list).filter { it != entry }.map(Json::Str)) }
                        build()
                    }.apply {
                        contentDescription = getString(R.string.remove_entry_named, entry)
                    }
                )
                box.addView(row)
            }
            button(box, R.string.add_entry, Style.SECONDARY) { addEntry(field) }
        }

        val changes = ConfigDiff.of(current, proposed)
        val review = card(body, accent = if (changes.isEmpty()) null else R.color.accent)
        review.addView(sectionTitle(R.string.config_review))
        review.addView(
            text(if (changes.isEmpty()) getString(R.string.waiting_no_changes) else words.lines(changes), 14f, R.color.text)
                .apply { setPadding(0, dp(6), 0, 0) }
        )
        if (changes.isNotEmpty()) {
            review.addView(text(outcome(changes.all { it.tightening }), 13f, R.color.text_muted).apply { setPadding(0, dp(8), 0, 0) })
        }
        button(review, R.string.propose_send, Style.PRIMARY, ::propose)
            .usable(changes.isNotEmpty() && !busy && ownerSecret != null && !refused(changes.all { it.tightening }))
        if (changes.isNotEmpty()) button(review, R.string.propose_reset, Style.SECONDARY) {
            draft = currentJson
            build()
        }
    }

    /** Block a service's app and web sites in one step ([Services]): they go on the lists below, to review and send. */
    private fun serviceCard(proposed: Config) {
        val box = card(body)
        box.addView(sectionTitle(R.string.block_service))
        box.addView(text(getString(R.string.block_service_intro), 14f, R.color.text_muted).apply { setPadding(0, dp(6), 0, 0) })
        val left = Services.KNOWN.filterNot { Services.isBlocked(proposed, it) }
        if (left.isEmpty()) {
            val names = Services.KNOWN.joinToString { it.name }
            box.addView(text(getString(R.string.block_service_none_left, names), 14f, R.color.text).apply { setPadding(0, dp(8), 0, 0) })
            return
        }
        button(box, R.string.block_service_choose, Style.SECONDARY) {
            AlertDialog.Builder(this)
                .setTitle(R.string.block_service)
                .setItems(left.map { it.name }.toTypedArray()) { _, which -> blockService(left[which]) }
                .setNegativeButton(R.string.cancel, null)
                .show()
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

    /** What the phone would refuse anyway: anything while a change waits, loosening while one counts down. */
    private fun refused(tightening: Boolean) = waiting || (counting && armed && !tightening)

    private fun outcome(tightening: Boolean): String = when {
        waiting -> getString(R.string.propose_blocked_waiting)
        counting && armed && !tightening -> getString(R.string.propose_refused_counting)
        !armed -> getString(R.string.waiting_unarmed)
        tightening -> getString(R.string.propose_applies_now)
        partnered -> getString(R.string.propose_waits_partner, duration(current.delayTier.millis))
        else -> getString(R.string.propose_waits, duration(current.delayTier.millis))
    }

    private fun valueRow(parent: LinearLayout, setting: Setting, value: String, onClick: () -> Unit) {
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            minimumHeight = dp(52)
            setPadding(0, dp(8), 0, dp(8))
            isClickable = true
            isFocusable = true
            background = android.graphics.drawable.RippleDrawable(
                android.content.res.ColorStateList.valueOf(getColor(R.color.ripple)), null, rounded(R.color.surface, 10),
            )
            setOnClickListener { onClick() }
        }
        row.addView(text(words.settingName(setting), 13f, R.color.text_muted))
        row.addView(text(value, 15f, R.color.text))
        parent.addView(row, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    }

    private fun choose(setting: Setting, options: List<String>, selected: Int, onChosen: (Int) -> Unit) {
        AlertDialog.Builder(this)
            .setTitle(words.settingName(setting))
            .setSingleChoiceItems(options.toTypedArray(), selected) { dialog, which ->
                dialog.dismiss()
                if (which != selected) onChosen(which)
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    /** A one-line text dialog; [accept] returns an error to show, or null to close. */
    private fun ask(title: String, initial: String, hint: Int, accept: (String) -> String?) {
        val input = EditText(this).apply {
            setText(initial)
            setHint(hint)
            isSingleLine = true
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
            setSelection(initial.length)
        }
        val error = TextView(this).apply {
            textSize = 13f
            setTextColor(getColor(R.color.danger))
            shown(false)
        }
        val frame = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(22), 0, dp(22), 0)
            addView(input, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            addView(error)
        }
        val dialog = AlertDialog.Builder(this)
            .setTitle(title)
            .setView(frame)
            .setPositiveButton(android.R.string.ok, null)
            .setNegativeButton(R.string.cancel, null)
            .create()
        showWithKeyboard(dialog, input)
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
            val problem = accept(input.text.toString().trim())
            if (problem == null) {
                dialog.dismiss()
            } else {
                error.text = problem
                error.shown(true)
            }
        }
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
                val dns = section(draft, "dns")
                draft = Json.Obj(draft.fields + ("dns" to Json.Obj(dns.fields - "fallback_host")))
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
            val next = edit(draft, field.section, field.key) { list -> Json.Arr(addTo(list, entry)) }
            // The same check the phone makes on any config.
            if (Config.parse(next) == null) return@ask getString(if (field.apps) R.string.config_bad_package else R.string.config_bad_entry)
            draft = next
            build()
            null
        }
    }

    // --- Sending ------------------------------------------------------------

    private fun propose() {
        val kind = ownerSecret
        if (kind == null) {
            AlertDialog.Builder(this)
                .setTitle(R.string.propose_change)
                .setMessage(R.string.propose_needs_secret)
                .setPositiveButton(android.R.string.ok, null)
                .show()
            return
        }
        val proposed = draft
        approvals.prove(Role.OWNER, kind, getString(R.string.propose_change)) { proof ->
            background({ core.processor.proposeConfigOnPhone(proposed, proof) }, markBusy = true) { result ->
                when {
                    result is Approval.Done && result.result.code == ResultCode.OK -> {
                        core.upkeepSoon()
                        // Done: what is in force, waiting or counting down shows on the main screen.
                        AlertDialog.Builder(this)
                            .setMessage(done(result.result))
                            .setPositiveButton(android.R.string.ok, null)
                            .setOnDismissListener {
                                startActivity(Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP))
                                finish()
                            }
                            .show()
                    }
                    result == Approval.NotNeeded -> message(getString(R.string.waiting_no_changes))
                    else -> approvals.report(result)
                }
            }
        }
    }

    /** What became of a proposal; for one waiting for the partners, how they approve it. */
    private fun done(result: org.quitlock.core.BundleResult): String = when {
        !result.waiting || Role.PARTNER !in result.needs -> describe(result)
        partnerSecret -> getString(R.string.propose_done_partner_here)
        partnerKeys > 1 -> getString(R.string.propose_done_partners_computer)
        else -> getString(R.string.propose_done_partner_computer)
    }

    override fun busyChanged() {
        if (::draft.isInitialized) build()
    }

    companion object {
        private const val STATE_DRAFT = "quitlock.config_draft"
        private const val EXTRA_ALLOW_APP = "allow_app"
        private const val EXTRA_BROWSER = "browser"

        /** The editor, with [app] already added to the allowlist (or the browser allowlist). */
        fun allowApp(context: Context, app: String, browser: Boolean): Intent =
            Intent(context, ConfigActivity::class.java).putExtra(EXTRA_ALLOW_APP, app).putExtra(EXTRA_BROWSER, browser)
    }
}
