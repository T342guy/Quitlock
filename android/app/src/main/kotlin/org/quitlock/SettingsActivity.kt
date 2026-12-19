package org.quitlock

import android.app.AlertDialog
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import android.widget.Switch
import android.widget.TextView
import org.quitlock.core.Config
import org.quitlock.core.Lifecycle
import org.quitlock.core.fingerprint
import java.io.IOException
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Settings (docs/src/guide/phone-app.md, "Settings"): how the app looks, a
 * copy of the history, the protection in force and where to propose a
 * change to it, and what this install is. Nothing here weakens protection:
 * a proposed change goes through the same rules as one from the computer.
 */
class SettingsActivity : QuitLockActivity() {
    private lateinit var protection: LinearLayout
    private lateinit var about: LinearLayout
    private var dev: LinearLayout? = null
    private val words by lazy { ConfigWords(this) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val column = screen(getString(R.string.settings_title), back = true)

        val look = card(column)
        look.addView(sectionTitle(R.string.settings_look))
        choiceRow(
            look, R.string.settings_theme,
            listOf(R.string.theme_system, R.string.theme_light, R.string.theme_dark).map(::getString),
            Prefs.Theme.entries.indexOf(prefs.theme),
        ) { which ->
            prefs.theme = Prefs.Theme.entries[which]
            recreate()
        }
        val rows = Prefs.HISTORY_CHOICES
        choiceRow(look, R.string.settings_history_rows, rows.map { it.toString() }, rows.indexOf(prefs.historyRows)) { which ->
            prefs.historyRows = rows[which]
        }
        switchRow(look, R.string.settings_clock_24, null, prefs.clock24) { prefs.clock24 = it }

        val sessions = card(column)
        sessions.addView(sectionTitle(R.string.section_computer))
        switchRow(sessions, R.string.settings_screen_on, R.string.settings_screen_on_detail, prefs.keepScreenOn) { prefs.keepScreenOn = it }
        linkRow(sessions, R.string.settings_notification, R.string.settings_notification_detail) {
            LinkService.createChannel(this)
            val intent = Intent(Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS)
                .putExtra(Settings.EXTRA_APP_PACKAGE, packageName)
                .putExtra(Settings.EXTRA_CHANNEL_ID, LinkService.CHANNEL)
            try {
                startActivity(intent)
            } catch (e: android.content.ActivityNotFoundException) {
                message(getString(R.string.settings_notification_missing))
            }
        }

        val countdowns = card(column)
        countdowns.addView(sectionTitle(R.string.settings_countdowns))
        linkRow(countdowns, R.string.settings_countdown_notice, R.string.settings_countdown_notice_detail) {
            Countdowns.createChannel(this)
            // Until notifications are allowed, the app's own notification
            // settings, where they can be; then the channel's.
            val intent = if (Countdowns.allowed(this)) {
                Intent(Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_CHANNEL_ID, Countdowns.CHANNEL)
            } else {
                Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
            }.putExtra(Settings.EXTRA_APP_PACKAGE, packageName)
            try {
                startActivity(intent)
            } catch (e: android.content.ActivityNotFoundException) {
                message(getString(R.string.settings_notification_missing))
            }
        }

        protection = card(column)
        about = card(column)

        val history = card(column)
        history.addView(sectionTitle(R.string.settings_export))
        history.addView(text(getString(R.string.settings_export_detail), 13f, R.color.text_muted).apply { setPadding(0, dp(6), 0, 0) })
        button(history, R.string.settings_export_log, Style.SECONDARY) {
            save("quitlock-history-${stamp()}.jsonl", "application/octet-stream") { Events.lines(this).joinToString("") { it + "\n" } }
        }
        button(history, R.string.settings_export_status, Style.SECONDARY) {
            save("quitlock-status-${stamp()}.txt", "text/plain") { statusReport() }
        }
        button(history, R.string.settings_export_dump, Style.SECONDARY) {
            save("quitlock-log-${stamp()}.txt", "text/plain") { Logs.report(this) ?: throw IOException("no log dump") }
        }

        // Dev builds only: filled in by show(), since what it offers depends on the state.
        if (DevTools.hook != null) dev = card(column, accent = R.color.danger)
    }

    override fun onResume() {
        super.onResume()
        // The protection in force can change while this screen is closed.
        reload()
    }

    private fun reload() {
        background({ Loaded(core.enforcer.lifecycle, core.enforcer.store.load()) }) { show(it) }
    }

    private class Loaded(val lifecycle: Lifecycle, val enrolment: org.quitlock.core.Enrolment)

    private fun show(loaded: Loaded) {
        val enrolment = loaded.enrolment
        val config = enrolment.config?.let(Config::parse)

        protection.removeAllViews()
        protection.addView(sectionTitle(R.string.settings_protection))
        if (loaded.lifecycle == Lifecycle.NOT_OWNER || config == null) {
            protection.addView(text(getString(R.string.settings_protection_none), 14f, R.color.text_muted).apply { setPadding(0, dp(6), 0, 0) })
        } else {
            words.facts(config).forEach { (label, value) -> protection.addView(factRow(label, value)) }
            protection.addView(text(getString(R.string.settings_protection_detail), 13f, R.color.text_muted).apply { setPadding(0, dp(8), 0, 0) })
            button(protection, R.string.propose_change, Style.SECONDARY) {
                startActivity(Intent(this, ConfigActivity::class.java))
            }
        }

        dev?.let { showDev(it, loaded.lifecycle) }

        about.removeAllViews()
        about.addView(sectionTitle(R.string.settings_about))
        about.addView(factRow(getString(R.string.label_version), BuildConfig.VERSION_NAME + " (" + BuildConfig.VERSION_CODE + ")"))
        about.addView(factRow(getString(R.string.about_build), getString(
                    when {
                        BuildKind.current == BuildKind.RELEASE -> R.string.about_build_release
                        TesterMode.on(this) -> R.string.about_build_dev_tester
                        else -> R.string.about_build_dev
                    }
                )))
        about.addView(factRow(getString(R.string.about_package), packageName))
        enrolment.deviceId?.let { about.addView(factRow(getString(R.string.about_device_id), it.toHex())) }
        if (enrolment.ownerKeys.isNotEmpty()) {
            about.addView(factRow(getString(R.string.about_owner_keys), enrolment.ownerKeys.joinToString("\n") { fingerprint(it) }))
        }
        if (enrolment.partnerKeys.isNotEmpty()) {
            about.addView(factRow(getString(R.string.about_partner_key), enrolment.partnerKeys.joinToString("\n") { fingerprint(it) }))
        }
        about.addView(text(getString(R.string.about_text), 13f, R.color.text_muted).apply { setPadding(0, dp(8), 0, 0) })
    }

    // --- Dev builds ---------------------------------------------------------

    /**
     * The developer section (docs/src/dev/building.md, "Tester mode"): the
     * tools screen, tester mode, and disarming or removing at once. These are
     * here in either mode: in tester mode the Leave screen works as in a
     * release. Tester mode can be switched while armed; adb follows at once.
     */
    private fun showDev(dev: LinearLayout, lifecycle: Lifecycle) {
        val tools = DevTools.hook ?: return
        val hook = DevRemoval.hook ?: return
        dev.removeAllViews()
        dev.addView(sectionTitle(R.string.dev_tools))
        dev.addView(text(getString(R.string.dev_tools_detail), 13f, R.color.text_muted).apply { setPadding(0, dp(6), 0, 0) })
        button(dev, R.string.dev_tools_open, Style.DANGER) { tools.open(this) }

        val tester = TesterMode.on(this)
        dev.addView(factRow(getString(R.string.dev_tester_mode), words.onOff(tester)).apply { setPadding(0, dp(14), 0, dp(4)) })
        dev.addView(text(getString(if (tester) R.string.dev_tester_mode_on_detail else R.string.dev_tester_mode_off_detail), 13f, R.color.text_muted))
        button(dev, if (tester) R.string.dev_tester_mode_turn_off else R.string.dev_tester_mode_turn_on, Style.SECONDARY) {
            switchTesterMode(!tester)
        }

        if (lifecycle == Lifecycle.ARMED) {
            button(dev, R.string.dev_disarm_now, Style.DANGER) {
                confirm(R.string.dev_disarm_title, R.string.dev_disarm_message, R.string.dev_disarm_now) {
                    devWork({ hook.disarmNow(this) }) { message(getString(R.string.dev_disarm_done)) }
                }
            }
        }
        if (lifecycle != Lifecycle.NOT_OWNER) {
            button(dev, R.string.dev_remove_now, Style.DANGER) {
                confirm(R.string.remove_title, R.string.dev_remove_message, R.string.button_remove) {
                    devWork({ if (core.enforcer.lifecycle == Lifecycle.ARMED) hook.removeNow(this) else core.teardown() }) {
                        offerUninstall()
                        finish()
                    }
                }
            }
        }
    }

    /**
     * Dev builds: switch tester mode, and bring adb and browsers in line at once if armed.
     * Turning it off closes an open debugging window first, while adb is
     * still managed, so the window's own close does not lock adb again.
     */
    private fun switchTesterMode(on: Boolean) {
        background({
            if (!on) DebugWindow.peek()?.close()
            TesterMode.set(this, on)
            core.enforcer.testerModeChanged()
            Events.get(this).record("tester_mode", mapOf("step" to org.quitlock.core.Json.Str(if (on) "on" else "off")))
        }, markBusy = true) { reload() }
    }

    private fun confirm(title: Int, message: Int, action: Int, then: () -> Unit) {
        AlertDialog.Builder(this)
            .setTitle(title)
            .setMessage(message)
            .setPositiveButton(action) { _, _ -> then() }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    /** Dev builds: run a disarm or removal on the worker, then [done] or say why it failed. */
    private fun devWork(work: () -> Enforcer.Result, done: () -> Unit) {
        background({
            try {
                work()
            } catch (e: RuntimeException) {
                Enforcer.Result.Failed(Enforcer.Reason.UNEXPECTED, e.message ?: e.toString())
            }
        }, markBusy = true) { result ->
            when (result) {
                Enforcer.Result.Ok -> done()
                is Enforcer.Result.Failed -> message(getString(R.string.remove_failed, describe(result)))
            }
            reload()
        }
    }

    // --- Rows ---------------------------------------------------------------

    private fun row(parent: LinearLayout, title: Int, detail: String?, onClick: (() -> Unit)?): LinearLayout {
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(56)
            setPadding(0, dp(8), 0, dp(8))
            if (onClick != null) {
                isClickable = true
                isFocusable = true
                background = android.graphics.drawable.RippleDrawable(
                    android.content.res.ColorStateList.valueOf(getColor(R.color.ripple)), null, rounded(R.color.surface, 10),
                )
                setOnClickListener { onClick() }
            }
        }
        val words = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        words.addView(text(getString(title), 15f, R.color.text))
        if (detail != null) words.addView(text(detail, 13f, R.color.text_muted).apply { setPadding(0, dp(2), 0, 0) })
        row.addView(words, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        parent.addView(row, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        return row
    }

    private fun choiceRow(parent: LinearLayout, title: Int, options: List<String>, selected: Int, onChosen: (Int) -> Unit) {
        var current = selected.coerceAtLeast(0)
        lateinit var detail: TextView
        val row = row(parent, title, options[current]) {
            AlertDialog.Builder(this)
                .setTitle(title)
                .setSingleChoiceItems(options.toTypedArray(), current) { dialog, which ->
                    dialog.dismiss()
                    if (which == current) return@setSingleChoiceItems
                    current = which
                    detail.text = options[which]
                    onChosen(which)
                }
                .setNegativeButton(R.string.cancel, null)
                .show()
        }
        detail = (row.getChildAt(0) as LinearLayout).getChildAt(1) as TextView
    }

    @Suppress("UseSwitchCompatOrMaterialCode") // The platform switch: the app uses no UI library.
    private fun switchRow(parent: LinearLayout, title: Int, detail: Int?, on: Boolean, onChange: (Boolean) -> Unit) {
        val switch = Switch(this).apply {
            isChecked = on
            // The row is the control TalkBack sees.
            importantForAccessibility = android.view.View.IMPORTANT_FOR_ACCESSIBILITY_NO
            isClickable = false
            isFocusable = false
        }
        val row = row(parent, title, detail?.let(::getString)) {}
        row.addView(switch)
        // TalkBack says the state (API 30 and later can say it as a state).
        fun describe(checked: Boolean) {
            if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.R) {
                row.stateDescription = words.onOff(checked)
            } else {
                row.contentDescription = getString(title) + ", " + words.onOff(checked)
            }
        }
        row.setOnClickListener {
            switch.isChecked = !switch.isChecked
            onChange(switch.isChecked)
            describe(switch.isChecked)
        }
        describe(on)
    }

    private fun linkRow(parent: LinearLayout, title: Int, detail: Int, onClick: () -> Unit) {
        row(parent, title, getString(detail), onClick).addView(icon(R.drawable.ic_chevron, R.color.text_muted, 20).apply { (layoutParams as LinearLayout.LayoutParams).marginStart = dp(8) })
    }

    // --- Export -------------------------------------------------------------

    private fun stamp() = SimpleDateFormat("yyyyMMdd-HHmm", Locale.ROOT).format(Date())

    /** Ask where to save [name] (the system's own picker; no storage permission), then write what [content] makes there. */
    private fun save(name: String, type: String, content: () -> String) {
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType(type)
            .putExtra(Intent.EXTRA_TITLE, name)
        val started = startForResult(intent) { code, data ->
            val uri = data?.data
            if (code == RESULT_OK && uri != null) write(uri, content)
        }
        if (!started) message(getString(R.string.no_file_picker))
    }

    private fun write(uri: Uri, content: () -> String) {
        background({
            try {
                val out = contentResolver.openOutputStream(uri, "wt") ?: throw IOException()
                out.use { it.write(content().toByteArray(Charsets.UTF_8)) }
                true
            } catch (e: IOException) {
                false
            } catch (e: SecurityException) {
                false
            }
        }, markBusy = true) { ok -> message(getString(if (ok) R.string.settings_export_done else R.string.settings_export_failed)) }
    }

    /** A plain-text summary for someone helping: no secrets, nothing that is not shown on screen already. */
    private fun statusReport(): String {
        val enforcer = core.enforcer
        val enrolment = enforcer.store.load()
        val config = enforcer.config
        val pending = core.engine.current()
        // Read only: the self-check would re-apply policy and write to the history.
        val drift = enforcer.drift()
        return buildString {
            appendLine("QuitLock ${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE}${if (BuildKind.current != BuildKind.RELEASE) ", ${BuildKind.current.wire} build" else ""})")
            appendLine("Written: ${Date()}")
            appendLine("Android: ${android.os.Build.VERSION.RELEASE} (API ${android.os.Build.VERSION.SDK_INT}), ${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL}")
            appendLine("State: ${enforcer.lifecycle.name.lowercase()}; mode: ${enrolment.mode}")
            enrolment.deviceId?.let { appendLine("Device ID: ${it.toHex()}") }
            enrolment.ownerKeys.forEach { appendLine("Owner key: ${fingerprint(it)}") }
            enrolment.partnerKeys.forEach { appendLine("Partner key: ${fingerprint(it)}") }
            enrolment.ruleInForce?.let { appendLine("Partners' rule: delayed ${it.delayed}, at once ${it.atOnce}, tighten ${it.tighten}") }
            appendLine("Owner phone secret: ${enrolment.ownerSecret?.kind?.wire ?: "none"}; partner phone secret: ${enrolment.partnerSecret?.kind?.wire ?: "none"}")
            appendLine()
            appendLine("Config in force:")
            words.facts(config).forEach { (label, value) -> appendLine("  $label: ${value.replace("\n", ", ")}") }
            appendLine()
            appendLine("Counting down: " + (pending?.let { "${it.kind.wire}, ${duration(it.countdown.remainingMs)} left" } ?: "nothing"))
            appendLine("Waiting for approval: " + (enrolment.waiting?.let { "yes" } ?: "nothing"))
            appendLine("Last update error: ${enforcer.store.lastUpdateError ?: "none"}")
            appendLine("Battery optimization: ${if (Battery.exempt(this@SettingsActivity)) "exempt" else "not exempt"}")
            appendLine("Settings not as QuitLock left them: " + if (drift.isEmpty()) "none" else drift.joinToString(", "))
        }
    }
}
