package dev.t342.quitlock

import android.app.AlertDialog
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.hardware.usb.UsbManager
import android.net.Uri
import android.os.Bundle
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowManager
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import dev.t342.quitlock.core.AppRules
import dev.t342.quitlock.core.Config
import dev.t342.quitlock.core.Enrolment
import dev.t342.quitlock.core.Json
import dev.t342.quitlock.core.Lifecycle
import dev.t342.quitlock.core.Pending
import dev.t342.quitlock.core.PendingKind
import dev.t342.quitlock.core.RePair
import dev.t342.quitlock.core.SessionServer
import java.io.IOException
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * The main screen (docs/src/guide/phone-app.md). It always shows the
 * current state and any running countdown, and there is no way to hide it.
 */
class MainActivity : QuitLockActivity() {
    private val enforcer get() = core.enforcer

    private lateinit var statePill: TextView
    private lateinit var detailView: TextView
    private lateinit var factsView: LinearLayout
    private lateinit var checkView: TextView
    private lateinit var problemView: TextView
    private lateinit var armButton: Button

    private lateinit var pendingCard: LinearLayout
    private lateinit var pendingWhat: TextView
    private lateinit var pendingTime: TextView
    private lateinit var pendingBar: ProgressBar
    private lateinit var cancelButton: Button

    private lateinit var rePairCard: LinearLayout
    private lateinit var stopRePairButton: Button

    private lateinit var sessionTitle: TextView
    private lateinit var sessionHint: TextView
    private lateinit var connectButton: Button
    private lateinit var connectAdbButton: Button
    private lateinit var importButton: Button

    private lateinit var people: PeopleViews
    private lateinit var keysCard: LinearLayout
    private lateinit var rePairButton: Button
    private lateinit var leavingHint: TextView

    private lateinit var appsCard: LinearLayout
    private lateinit var appsList: LinearLayout
    private lateinit var historyList: LinearLayout
    private lateinit var removeButton: Button
    private lateinit var uninstallButton: Button

    /**
     * What the screen shows about the phone, read on the worker: reading it
     * takes several calls into the system, too slow for every second on the
     * main thread.
     */
    private class Snapshot(
        val lifecycle: Lifecycle,
        val enrolment: Enrolment,
        val config: Config,
        val canArm: Boolean,
        val keepsAdbOff: Boolean,
        val updateError: String?,
        /** A removal started and not yet finished. */
        val removing: Boolean,
        /** A removal gave up device owner; the app can be uninstalled. */
        val removed: Boolean,
        val removedDnsHost: String?,
        /** What the last background upkeep could not do. */
        val upkeepError: String?,
    )

    private lateinit var snap: Snapshot

    private fun snapshot(): Snapshot = Snapshot(
        lifecycle = enforcer.lifecycle,
        enrolment = enforcer.store.load(),
        config = enforcer.config,
        canArm = enforcer.canArm,
        keepsAdbOff = enforcer.keepsAdbOff,
        updateError = enforcer.store.lastUpdateError,
        removing = enforcer.store.removing,
        removed = enforcer.store.removed,
        removedDnsHost = enforcer.store.removedDnsHost,
        upkeepError = enforcer.store.upkeepError,
    )

    /** The pending action as last read by the background tick. */
    private var pending: Pending? = null
    private var ticking = false

    /** A change whose delay passed but which could not be applied: the last attempt's error. */
    private var dueProblem: String? = null

    /** What the facts and history last showed, so they are rebuilt only when it changes. */
    private var shownFacts: List<Pair<String, String>>? = null
    private var shownHistory: List<Json.Obj>? = null
    private var shownClock24: Boolean? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val column = screen(getString(R.string.app_name), back = false)
        if (BuildConfig.DEBUG) header.addView(pill(getString(R.string.dev_pill), R.color.danger, R.color.danger_soft))
        header.addView(iconButton("⚙", R.string.settings_title) { startActivity(Intent(this, SettingsActivity::class.java)) })
        if (BuildConfig.DEBUG) {
            column.addView(text(getString(R.string.dev_banner), 13f, R.color.danger).apply { setPadding(dp(4), 0, dp(4), dp(12)) })
        }

        // Status.
        val status = card(column)
        statePill = pill("", R.color.idle, R.color.idle_soft).apply { textSize = 15f }
        status.addView(statePill, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
        detailView = text("", 15f, R.color.text).apply { setPadding(0, dp(12), 0, 0) }
        status.addView(detailView)
        factsView = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(0, dp(8), 0, 0) }
        status.addView(factsView)
        // Hidden until the first self-check has a result, so it does not flash.
        checkView = text("", 14f, R.color.text_muted).apply { setPadding(0, dp(12), 0, 0); shown(false) }
        // The one problem the user can fix from here: the battery exemption.
        checkView.setOnClickListener {
            if (snap.lifecycle == Lifecycle.ARMED && !Battery.exempt(this)) askBatteryExemption { runSelfCheck() }
        }
        status.addView(checkView)
        problemView = text("", 14f, R.color.danger).apply { setPadding(0, dp(8), 0, 0); shown(false) }
        status.addView(problemView)
        armButton = button(status, R.string.button_arm, Style.PRIMARY, ::confirmArm)

        // Countdown.
        pendingCard = card(column, accent = R.color.pending)
        pendingCard.addView(text(getString(R.string.pending_title).uppercase(), 12f, R.color.pending, bold = true).apply { letterSpacing = 0.08f })
        pendingWhat = text("", 16f, R.color.text, bold = true).apply { setPadding(0, dp(6), 0, dp(10)) }
        pendingCard.addView(pendingWhat)
        pendingCard.addView(text(getString(R.string.pending_takes_effect), 13f, R.color.text_muted))
        pendingTime = text("", 34f, R.color.pending, bold = true).apply { typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD) }
        pendingCard.addView(pendingTime)
        pendingBar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 1000
            progressTintList = ColorStateList.valueOf(getColor(R.color.pending))
            progressBackgroundTintList = ColorStateList.valueOf(getColor(R.color.pending_soft))
            importantForAccessibility = android.view.View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }
        pendingCard.addView(pendingBar, LinearLayout.LayoutParams(MATCH_PARENT, dp(10)).apply { topMargin = dp(8) })
        cancelButton = button(pendingCard, R.string.button_cancel_pending, Style.SECONDARY, ::confirmCancel)

        // A change waiting for approval, and who can approve and how.
        people = PeopleViews(this, column)

        // Waiting for a re-pair.
        rePairCard = card(column, accent = R.color.accent)
        rePairCard.addView(text(getString(R.string.re_pair_waiting_title), 17f, R.color.accent, bold = true))
        rePairCard.addView(text(getString(R.string.re_pair_waiting), 14f, R.color.text).apply { setPadding(0, dp(8), 0, 0) })
        stopRePairButton = button(rePairCard, R.string.button_stop_re_pair, Style.SECONDARY) {
            background({ core.processor.cancelRePair() }, markBusy = true) {}
        }

        // Computer.
        val computer = card(column)
        computer.addView(sectionTitle(R.string.section_computer))
        sessionTitle = text("", 16f, R.color.text, bold = true).apply { setPadding(0, dp(6), 0, 0) }
        computer.addView(sessionTitle)
        sessionHint = text("", 14f, R.color.text_muted).apply { setPadding(0, dp(4), 0, 0) }
        computer.addView(sessionHint)
        connectButton = button(computer, R.string.button_connect, Style.PRIMARY) { toggleSession(adb = false) }
        connectAdbButton = button(computer, R.string.button_connect_adb, Style.SECONDARY) { toggleSession(adb = true) }
        importButton = button(computer, R.string.button_import, Style.SECONDARY, ::pickBundle)

        // Keys and leaving.
        keysCard = card(column)
        keysCard.addView(sectionTitle(R.string.section_keys))
        leavingHint = text(getString(R.string.leaving_hint), 14f, R.color.text_muted).apply { setPadding(0, dp(6), 0, 0) }
        keysCard.addView(leavingHint)
        people.requestExitButton = button(keysCard, R.string.request_exit, Style.SECONDARY) { people.requestExit() }
        rePairButton = button(keysCard, R.string.button_re_pair, Style.SECONDARY, ::confirmRePair)

        // Suspended apps. Hidden until the first self-check has a result.
        appsCard = card(column).apply { shown(false) }
        appsCard.addView(sectionTitle(R.string.apps_suspended_title))
        appsList = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        appsCard.addView(appsList)
        appsCard.addView(text(getString(R.string.apps_suspended), 13f, R.color.text_muted).apply { setPadding(0, dp(8), 0, 0) })

        // History.
        val history = card(column)
        history.addView(sectionTitle(R.string.section_history))
        historyList = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(0, dp(4), 0, 0) }
        history.addView(historyList)
        history.addView(text(getString(R.string.history_more), 12f, R.color.text_muted).apply { setPadding(0, dp(10), 0, 0) })

        removeButton = button(column, R.string.button_remove, Style.DANGER, ::confirmRemove)
        uninstallButton = button(status, R.string.button_uninstall, Style.PRIMARY, ::offerUninstall)

        // Read once here, so the first frame is right; from then on, on the worker.
        snap = snapshot()
        render()
        accessoryIntent(intent)
    }

    // --- Refresh ----------------------------------------------------------

    /**
     * The state can change while the screen is showing, for example when the
     * computer makes the app device owner, so the display is refreshed on a timer.
     */
    private val refresh = object : Runnable {
        override fun run() {
            render()
            tick()
            main.postDelayed(this, REFRESH_MS)
        }
    }

    /**
     * Off the main thread: bring the countdown up to date, and if its delay
     * has passed, apply the action. Then read what to show, and show it.
     */
    private fun tick() {
        if (ticking || busy) return
        ticking = true
        val rows = prefs.historyRows
        val queued = onWorker {
            try {
                var problem: String? = null
                val applied = try {
                    core.processor.runDue()
                } catch (e: RuntimeException) {
                    problem = e.message ?: e.toString()
                    null
                }
                val next = snapshot()
                val current = core.engine.current()
                val events = Events.get(this).latest(rows)
                people.load()
                main.post {
                    ticking = false
                    if (isDestroyed) return@post
                    snap = next
                    pending = current
                    dueProblem = problem
                    render()
                    renderHistory(events)
                    if (applied != null) {
                        runSelfCheck()
                        // A completed exit has already torn everything down.
                        if (applied.kind == PendingKind.EXIT) offerUninstall()
                    }
                }
            } catch (e: RuntimeException) {
                main.post { ticking = false }
            }
        }
        if (!queued) ticking = false
    }

    override fun busyChanged() = render()

    override fun afterWork() {
        render()
        tick()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        accessoryIntent(intent)
    }

    /**
     * Android opened the app for the QuitLock CLI's USB accessory. That opens
     * no session; an open one that is still waiting starts using it.
     */
    private fun accessoryIntent(intent: Intent?) {
        if (intent?.action != UsbManager.ACTION_USB_ACCESSORY_ATTACHED) return
        onWorker { sessions.accessoryAttached() }
    }

    override fun onResume() {
        super.onResume()
        refresh.run()
        runSelfCheck()
    }

    override fun onPause() {
        main.removeCallbacks(refresh)
        super.onPause()
    }

    private fun render() {
        val s = snap
        val lifecycle = s.lifecycle
        val enrolment = s.enrolment
        val armed = lifecycle == Lifecycle.ARMED
        val stateLabel = getString(
            when (lifecycle) {
                Lifecycle.NOT_OWNER -> R.string.state_not_owner
                Lifecycle.UNARMED -> R.string.state_unarmed
                Lifecycle.ARMED -> R.string.state_armed
            }
        )
        when (lifecycle) {
            Lifecycle.NOT_OWNER -> setPill(stateLabel, R.color.idle, R.color.idle_soft)
            Lifecycle.UNARMED -> setPill(stateLabel, R.color.unarmed, R.color.unarmed_soft)
            Lifecycle.ARMED -> setPill(stateLabel, R.color.armed, R.color.armed_soft)
        }
        detailView.text = when (lifecycle) {
            Lifecycle.NOT_OWNER -> when {
                !s.removed -> getString(R.string.detail_not_owner)
                s.removedDnsHost != null -> getString(R.string.detail_removed) + "\n\n" +
                    getString(R.string.detail_removed_dns, s.removedDnsHost)
                else -> getString(R.string.detail_removed)
            }
            Lifecycle.UNARMED -> getString(R.string.detail_unarmed) +
                if (s.canArm) "" else "\n\n" + getString(R.string.arm_needs_enrolment)
            Lifecycle.ARMED -> getString(R.string.detail_armed)
        }
        val facts = buildList {
            if (lifecycle != Lifecycle.NOT_OWNER) {
                val mode = when (enrolment.mode) {
                    "solo" -> R.string.mode_solo
                    "partner" -> R.string.mode_partner
                    else -> R.string.mode_none
                }
                add(getString(R.string.label_mode) to getString(mode))
                add(getString(R.string.label_delay) to tierText(s.config.delayTier))
                add(getString(R.string.label_dns) to s.config.dnsHost)
            }
            add(getString(R.string.label_version) to BuildConfig.VERSION_NAME)
        }
        if (facts != shownFacts) {
            shownFacts = facts
            factsView.removeAllViews()
            facts.forEach { (label, value) -> factsView.addView(factRow(label, value)) }
        }
        val problems = listOfNotNull(
            s.updateError?.let { getString(R.string.update_failed, it) },
            dueProblem?.let { getString(R.string.due_failed, it) },
            s.upkeepError?.takeIf { dueProblem == null }?.let { getString(R.string.upkeep_failed, it) },
            getString(R.string.removal_unfinished).takeIf { s.removing && lifecycle == Lifecycle.UNARMED },
            getString(R.string.state_damaged).takeIf { enrolment.damaged && lifecycle != Lifecycle.NOT_OWNER },
        )
        problemView.shown(problems.isNotEmpty())
        problemView.text = problems.joinToString("\n\n")
        if (!armed && !busy) checkView.shown(false)
        armButton.shown(lifecycle == Lifecycle.UNARMED)
        armButton.usable(s.canArm && !busy)

        val waiting = pending?.takeIf { armed }
        pendingCard.shown(waiting != null)
        cancelButton.usable(!busy)
        if (waiting != null) {
            pendingWhat.text = describe(waiting.kind, waiting.data)
            pendingTime.text = duration(waiting.countdown.remainingMs)
            val done = 1.0 - waiting.countdown.remainingMs.toDouble() / waiting.totalMs.coerceAtLeast(1)
            pendingBar.progress = (done * 1000).toInt().coerceIn(0, 1000)
        }

        people.render(lifecycle, busy)

        rePairCard.shown(enrolment.awaitingReEnrolment && lifecycle != Lifecycle.NOT_OWNER)
        stopRePairButton.usable(!busy)

        val remaining = sessions.remainingMs
        if (remaining == null) {
            sessionTitle.shown(false)
            sessionHint.text = if (s.keepsAdbOff) {
                getString(R.string.session_idle, duration(SessionManager.LIMIT_MS), duration(SessionManager.ADB_LIMIT_MS))
            } else {
                getString(R.string.session_idle_unmanaged, duration(SessionManager.LIMIT_MS)) + "\n\n" + adbNote()
            }
        } else {
            val seconds = (remaining + 999) / 1000
            sessionTitle.shown(true)
            sessionTitle.text = getString(R.string.session_open, "%d:%02d".format(seconds / 60, seconds % 60))
            sessionHint.text = when {
                sessions.usesAdb -> getString(R.string.session_open_hint_adb)
                s.keepsAdbOff -> getString(R.string.session_open_hint)
                else -> getString(R.string.session_open_hint) + "\n\n" + adbNote()
            }
        }
        if (remaining != null && prefs.keepScreenOn) {
            window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
        connectButton.setText(if (remaining == null) R.string.button_connect else R.string.button_disconnect)
        connectButton.usable(!busy)
        // Only where adb is otherwise off: unarmed and in dev builds a session offers adb anyway.
        connectAdbButton.shown(remaining == null && s.keepsAdbOff)
        connectAdbButton.usable(!busy)
        // Bundles mean nothing to a phone that is not device owner.
        importButton.shown(lifecycle != Lifecycle.NOT_OWNER)
        importButton.usable(!busy)

        // Pairing a new key replaces the keyless exit: with a new key, `quitlock exit` is the way out.
        keysCard.shown(lifecycle != Lifecycle.NOT_OWNER && enrolment.ownerKeys.isNotEmpty())
        leavingHint.setText(if (enrolment.hasPartner) R.string.leaving_hint_partner else R.string.leaving_hint)
        rePairButton.shown(!enrolment.awaitingReEnrolment)
        rePairButton.usable(!busy && !(waiting != null && enrolment.hasPartner))

        // Remove now: when UNARMED in every build; when ARMED only if this
        // build has the dev hook, which a release build does not.
        val removable = lifecycle == Lifecycle.UNARMED || (armed && DevRemoval.hook != null)
        removeButton.shown(removable)
        removeButton.usable(!busy)
        uninstallButton.shown(lifecycle == Lifecycle.NOT_OWNER && s.removed)
        uninstallButton.usable(!busy)
        if (!armed) appsCard.shown(false)
    }

    private fun setPill(label: String, fg: Int, bg: Int) {
        statePill.text = "●  $label"
        // TalkBack reads the state, not the dot.
        statePill.contentDescription = label
        statePill.setTextColor(getColor(fg))
        statePill.background = rounded(bg, 99)
    }

    private fun runSelfCheck() {
        if (snap.lifecycle != Lifecycle.ARMED || busy) return
        onWorker {
            val (problems, suspended) = try {
                enforcer.selfCheck() to enforcer.apps.suspendedApps()
            } catch (e: RuntimeException) {
                listOf(e.message ?: e.toString()) to emptyMap()
            }
            main.post {
                if (isDestroyed || snap.lifecycle != Lifecycle.ARMED) return@post
                checkView.shown(true)
                if (problems.isEmpty()) {
                    checkView.text = "✓  " + getString(R.string.check_ok)
                    checkView.setTextColor(getColor(R.color.armed))
                } else {
                    checkView.text = "⚠  " + getString(R.string.check_failed) + problems.joinToString("") { "\n•  $it" }
                    checkView.setTextColor(getColor(R.color.danger))
                }
                renderSuspended(suspended)
            }
        }
    }

    private fun renderSuspended(suspended: Map<String, AppRules.Reason>) {
        appsCard.shown(suspended.isNotEmpty())
        appsList.removeAllViews()
        for ((name, why) in suspended.entries.sortedBy { it.key }) {
            val row = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(0, dp(8), 0, 0)
            }
            row.addView(text(name, 14f, R.color.text, bold = true).apply { setTextIsSelectable(true) })
            row.addView(
                text(
                    getString(
                        when (why) {
                            AppRules.Reason.BLOCKLIST -> R.string.why_app_blocklist
                            AppRules.Reason.BROWSER -> R.string.why_app_browser
                            AppRules.Reason.UNTRUSTED_SOURCE -> R.string.why_app_source
                            AppRules.Reason.NEEDS_APPROVAL -> R.string.why_app_approval
                        }
                    ),
                    13f,
                    R.color.text_muted,
                )
            )
            // A blocked app is allowed by taking it off the blocklist, in the config editor.
            if (why != AppRules.Reason.BLOCKLIST) {
                button(row, getString(R.string.allow_app, name), Style.SECONDARY) {
                    startActivity(ConfigActivity.allowApp(this, name, browser = why == AppRules.Reason.BROWSER))
                }
            }
            appsList.addView(row)
        }
    }

    private val sessions: SessionManager get() = SessionManager.get(this)

    // --- History ------------------------------------------------------------

    private fun renderHistory(entries: List<Json.Obj>) {
        val clock24 = prefs.clock24
        if (entries == shownHistory && clock24 == shownClock24) return
        shownHistory = entries
        shownClock24 = clock24
        historyList.removeAllViews()
        if (entries.isEmpty()) {
            historyList.addView(text(getString(R.string.history_empty), 14f, R.color.text_muted).apply { setPadding(0, dp(4), 0, 0) })
            return
        }
        val dayFormat = java.text.DateFormat.getDateInstance(java.text.DateFormat.SHORT)
        val clockFormat = if (clock24) SimpleDateFormat("HH:mm", Locale.getDefault()) else android.text.format.DateFormat.getTimeFormat(this)
        val today = dayFormat.format(Date())
        for (entry in entries.asReversed()) {
            val time = Date((entry["t"] as? Json.Num)?.value ?: 0)
            val day = dayFormat.format(time)
            val clock = clockFormat.format(time)
            val row = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                setPadding(0, dp(5), 0, dp(5))
            }
            row.addView(
                text(if (day == today) clock else "$day\n$clock", 12f, R.color.text_muted).apply {
                    typeface = Typeface.MONOSPACE
                },
                LinearLayout.LayoutParams(dp(78), WRAP_CONTENT),
            )
            row.addView(text(describe(entry), 14f, R.color.text), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            historyList.addView(row)
        }
    }

    private val tamperWords = mapOf(
        "proxy" to R.string.tamper_proxy,
        "private_dns" to R.string.tamper_private_dns,
        "restrictions" to R.string.tamper_restrictions,
        "auto_time" to R.string.tamper_auto_time,
        "uninstall_block" to R.string.tamper_uninstall_block,
        "wireless_debugging" to R.string.tamper_wireless_debugging,
        "background_restricted" to R.string.tamper_background_restricted,
        "battery_optimized" to R.string.tamper_battery_optimized,
        "job_cancelled" to R.string.tamper_job_cancelled,
        "app_unsuspended" to R.string.tamper_app_unsuspended,
        "adb_install" to R.string.tamper_adb_install,
    )

    internal fun describe(entry: Json.Obj): String {
        val data = entry["data"] as? Json.Obj ?: Json.Obj(emptyMap())
        fun str(key: String) = (data[key] as? Json.Str)?.value.orEmpty()
        fun kind() = PendingKind.of(str("kind"))?.let { describe(it, Json.Obj(emptyMap())) } ?: str("kind")
        return when ((entry["kind"] as? Json.Str)?.value) {
            "arm" -> getString(R.string.ev_arm)
            "disarm" -> getString(if (str("how") == "exit") R.string.ev_disarm_exit else R.string.ev_disarm_dev)
            "teardown" -> getString(R.string.ev_teardown)
            "teardown_failed" -> getString(R.string.ev_teardown_failed)
            "removal_abandoned" -> getString(R.string.ev_removal_abandoned)
            "upkeep_error" -> getString(R.string.ev_upkeep_error)
            "state" -> getString(if (str("step") == "restored") R.string.ev_state_restored else R.string.ev_state_damaged)
            "session_open" -> getString(if ((data["adb"] as? Json.Bool)?.value == true) R.string.ev_session_open_adb else R.string.ev_session_open)
            "session_close" -> getString(
                R.string.ev_session_close,
                getString(
                    when (str("reason")) {
                        "time_limit" -> R.string.ev_close_time_limit
                        "computer_finished" -> R.string.ev_close_finished
                        "connection_lost" -> R.string.ev_close_lost
                        "tamper" -> R.string.ev_close_tamper
                        "app_stopped" -> R.string.ev_close_app_stopped
                        "error" -> R.string.ev_close_error
                        else -> R.string.ev_close_here
                    }
                ),
            )
            "tamper" -> {
                val what = (data["what"] as? Json.Arr)?.items.orEmpty().mapNotNull { (it as? Json.Str)?.value }
                val words = what.map { code -> tamperWords[code]?.let(::getString) ?: code }
                val pkg = str("package").ifEmpty { null }
                getString(R.string.ev_tamper, words.joinToString("; ") + (pkg?.let { " ($it)" } ?: ""))
            }
            "bundle" -> {
                val type = getString(
                    when (str("type")) {
                        "config" -> R.string.ev_type_config
                        "enrol" -> R.string.ev_type_enrol
                        "update" -> R.string.ev_type_update
                        "key_add" -> R.string.ev_type_key_add
                        "key_remove" -> R.string.ev_type_key_remove
                        "partner_remove" -> R.string.ev_type_partner_remove
                        "phone_secret_allow" -> R.string.ev_type_secret_allow
                        "exit" -> R.string.ev_type_exit
                        else -> R.string.ev_type_other
                    }
                )
                when {
                    str("code") != "ok" -> getString(R.string.ev_bundle_refused, type, why(str("code")))
                    str("effect") == "delayed" -> getString(R.string.ev_bundle_delayed, type)
                    str("effect") == "waiting" -> getString(R.string.ev_bundle_waiting, type)
                    else -> getString(R.string.ev_bundle_applied, type)
                }
            }
            "pending_start" -> getString(R.string.ev_pending_start, kind(), duration((data["delay_ms"] as? Json.Num)?.value ?: 0))
            "pending_cancel" -> getString(R.string.ev_pending_cancel, kind())
            "pending_done" -> getString(R.string.ev_pending_done, kind())
            "config" -> getString(R.string.ev_config)
            "keys" -> getString(
                when (str("reason")) {
                    "enrolment" -> R.string.ev_keys_enrolment
                    "re_pair" -> R.string.ev_keys_re_pair
                    "partner_remove" -> R.string.ev_keys_partner_removed
                    else -> R.string.ev_keys_changed
                }
            )
            "re_pair" -> getString(if (str("step") == "cancelled") R.string.ev_re_pair_cancelled else R.string.ev_re_pair_ready)
            "waiting" -> {
                val role = getString(if (str("role") == "partner") R.string.role_partner else R.string.role_owner)
                when (str("step")) {
                    "started" -> getString(R.string.ev_waiting_started)
                    "approved" -> getString(R.string.ev_waiting_approved, role)
                    "completed" -> getString(R.string.ev_waiting_completed)
                    "cancelled" -> getString(R.string.ev_waiting_cancelled)
                    "expired" -> getString(R.string.ev_waiting_expired)
                    else -> getString(R.string.ev_waiting_dropped, why(str("code")))
                }
            }
            "phone_secret" -> {
                val role = getString(if (str("role") == "partner") R.string.role_partner else R.string.role_owner)
                getString(
                    when (str("step")) {
                        "set" -> R.string.ev_secret_set
                        "changed" -> R.string.ev_secret_changed
                        "removed" -> R.string.ev_secret_removed
                        "allowed" -> R.string.ev_secret_allowed
                        else -> R.string.ev_secret_cleared
                    },
                    role,
                )
            }
            "phone_secret_wrong" -> getString(
                R.string.ev_secret_wrong,
                getString(if (str("role") == "partner") R.string.role_partner else R.string.role_owner),
            )
            "partner_ready" -> getString(
                when (str("step")) {
                    "ready" -> R.string.ev_partner_ready
                    "expired" -> R.string.ev_partner_ready_expired
                    else -> R.string.ev_partner_ready_stopped
                }
            )
            "self_check" -> {
                val problems = (data["problems"] as? Json.Arr)?.items.orEmpty().mapNotNull { (it as? Json.Str)?.value }
                if (problems.isEmpty()) getString(R.string.ev_self_check_ok)
                else getString(R.string.ev_self_check, problems.joinToString("; "))
            }
            "app" -> when (str("step")) {
                "released" -> getString(R.string.ev_app_released, str("package"))
                "resuspended" -> getString(R.string.ev_app_resuspended, str("package"))
                else -> getString(R.string.ev_app_suspended, str("package"))
            }
            "update" -> when (str("step")) {
                "installed" -> getString(R.string.ev_update_installed, str("version"))
                "failed" -> getString(R.string.ev_update_failed)
                else -> getString(R.string.ev_update_installing, str("version"))
            }
            else -> (entry["kind"] as? Json.Str)?.value.orEmpty()
        }
    }

    private fun describe(kind: PendingKind, data: Json.Obj): String = when (kind) {
        PendingKind.CONFIG -> getString(R.string.pending_config)
        PendingKind.KEY_ADD -> getString(R.string.pending_key_add)
        PendingKind.KEY_REMOVE -> getString(
            if ((data["role"] as? Json.Str)?.value == "partner") R.string.pending_partner_remove else R.string.pending_key_remove
        )
        PendingKind.PARTNER_REMOVE -> getString(R.string.pending_partner_remove)
        PendingKind.EXIT -> getString(R.string.pending_exit)
        PendingKind.KEY_REPLACEMENT -> getString(R.string.pending_key_replacement)
        PendingKind.UPDATE -> getString(R.string.pending_update, (data["version"] as? Json.Str)?.value ?: "?")
    }

    // --- Actions ------------------------------------------------------------

    /** Cancelling a pending action is instant and needs no key. */
    private fun confirmCancel() {
        AlertDialog.Builder(this)
            .setMessage(R.string.cancel_pending_message)
            .setPositiveButton(R.string.button_cancel_pending) { _, _ ->
                background({
                    core.processor.cancelPending()
                    core.engine.current()
                }, markBusy = true) { current -> pending = current }
            }
            .setNegativeButton(R.string.keep, null)
            .show()
    }

    /**
     * Pair a new key. In solo mode this is immediate; in partner mode it
     * waits, so the partner cannot be dropped at once.
     */
    private fun confirmRePair() {
        val partner = snap.enrolment.hasPartner && snap.lifecycle == Lifecycle.ARMED
        val message = if (partner) getString(R.string.re_pair_message_partner, duration(core.partnerRePairDelayMs))
        else getString(R.string.re_pair_message)
        AlertDialog.Builder(this)
            .setTitle(R.string.re_pair_title)
            .setMessage(message)
            .setPositiveButton(R.string.button_re_pair) { _, _ ->
                background({ core.processor.requestRePair() to core.engine.current() }, markBusy = true) { (result, current) ->
                    pending = current
                    if (result == RePair.Busy) message(getString(R.string.why_pending))
                }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    /**
     * Connect to PC, Connect with USB debugging ([adb]) and Disconnect. A
     * session can only be opened here, by hand.
     */
    private fun toggleSession(adb: Boolean) {
        val opening = sessions.remainingMs == null
        background({
            try {
                if (opening) sessions.open(adb) else sessions.close()
                null
            } catch (e: IOException) {
                e.message ?: e.toString()
            }
        }, markBusy = true) { error ->
            if (error != null) message(getString(R.string.session_failed, error))
        }
    }

    /** File fallback: the system file picker, so no storage permission is needed. */
    private fun pickBundle() {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
        val started = startForResult(intent) { code, data ->
            val uri = data?.data
            if (code == RESULT_OK && uri != null) importBundle(uri)
        }
        if (!started) message(getString(R.string.no_file_picker))
    }

    private fun importBundle(uri: Uri) {
        background({
            try {
                val bytes = contentResolver.openInputStream(uri)?.use { readUpTo(it, MAX_IMPORT + 1) }
                when {
                    bytes == null -> getString(R.string.import_unreadable)
                    bytes.size > MAX_IMPORT -> getString(R.string.import_too_large)
                    // The same acceptance path a session uses.
                    else -> describe(core.processor.process(bytes))
                }
            } catch (e: IOException) {
                getString(R.string.import_unreadable)
            } catch (e: SecurityException) {
                getString(R.string.import_unreadable)
            }
        }, markBusy = true) { text -> message(text) }
    }

    /** Read at most [limit] bytes. (InputStream.readNBytes needs API 33.) */
    private fun readUpTo(input: java.io.InputStream, limit: Int): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        val buffer = ByteArray(8192)
        while (out.size() < limit) {
            val n = input.read(buffer, 0, minOf(buffer.size, limit - out.size()))
            if (n < 0) break
            out.write(buffer, 0, n)
        }
        return out.toByteArray()
    }

    /**
     * Before arming, ask once to be left out of battery optimization
     * ([Battery]). Arming goes ahead even if the user declines; the
     * self-check then says so and a tap asks again.
     */
    private fun confirmArm() {
        if (Battery.exempt(this)) showArmDialog() else askBatteryExemption(::showArmDialog)
    }

    private fun askBatteryExemption(then: () -> Unit) {
        // Whatever the user chose: the self-check reports a refusal.
        if (!startForResult(Battery.request(this)) { _, _ -> then() }) then()
    }

    /**
     * Where QuitLock does not control USB debugging, say so, so nothing on
     * screen suggests adb is off when it is not.
     */
    private fun adbNote(): String =
        getString(if (BuildConfig.DEBUG) R.string.adb_unmanaged_dev else R.string.adb_unmanaged_unarmed)

    /** The arm dialog's line on USB debugging, true to this build. */
    private fun armAdbLine(): String =
        if (BuildConfig.DEBUG) getString(R.string.arm_adb_dev) else getString(R.string.arm_adb, duration(SessionManager.ADB_LIMIT_MS))

    private fun showArmDialog() {
        val dns = snap.config.dnsHost
        val tier = tierText(snap.config.delayTier)
        if (snap.enrolment.ownerSecret != null) {
            // The owner's phone PIN or password stands in for typing ARM.
            AlertDialog.Builder(this)
                .setTitle(R.string.arm_title)
                .setMessage(getString(R.string.arm_summary_secret, dns, tier, armAdbLine()))
                .setPositiveButton(R.string.button_arm) { _, _ ->
                    people.proveOwnerThen(getString(R.string.arm_title)) {
                        run(R.string.arm_working, R.string.arm_failed) { enforcer.arm() }
                    }
                }
                .setNegativeButton(R.string.cancel, null)
                .show()
            return
        }
        val word = getString(R.string.arm_word)
        val input = EditText(this).apply {
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS
            isSingleLine = true
            hint = word
        }
        val frame = LinearLayout(this).apply {
            setPadding(dp(22), 0, dp(22), 0)
            addView(input, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }
        val dialog = AlertDialog.Builder(this)
            .setTitle(R.string.arm_title)
            .setMessage(getString(R.string.arm_summary, dns, tier, word, armAdbLine()))
            .setView(frame)
            .setPositiveButton(R.string.button_arm) { _, _ -> run(R.string.arm_working, R.string.arm_failed) { enforcer.arm() } }
            .setNegativeButton(R.string.cancel, null)
            .show()
        val confirm = dialog.getButton(AlertDialog.BUTTON_POSITIVE)
        confirm.isEnabled = false
        input.addTextChangedListener(object : TextWatcher {
            override fun afterTextChanged(s: Editable?) {
                confirm.isEnabled = s?.toString()?.trim()?.uppercase() == word
            }
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) = Unit
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) = Unit
        })
    }

    private fun confirmRemove() {
        AlertDialog.Builder(this)
            .setTitle(R.string.remove_title)
            .setMessage(R.string.remove_message)
            .setPositiveButton(R.string.button_remove) { _, _ ->
                run(R.string.remove_working, R.string.remove_failed, onSuccess = ::offerUninstall) {
                    val hook = DevRemoval.hook
                    if (enforcer.lifecycle == Lifecycle.ARMED && hook != null) hook.removeNow(this) else core.teardown()
                }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    /** Run a policy action off the main thread and report the outcome. */
    private fun run(working: Int, failed: Int, onSuccess: () -> Unit = {}, action: () -> Enforcer.Result) {
        checkView.shown(true)
        checkView.setText(working)
        checkView.setTextColor(getColor(R.color.text_muted))
        background({
            try {
                action()
            } catch (e: RuntimeException) {
                Enforcer.Result.Failed(Enforcer.Reason.UNEXPECTED, e.message ?: e.toString())
            }
        }, markBusy = true) { result ->
            checkView.shown(false)
            snap = snapshot()
            when (result) {
                Enforcer.Result.Ok -> {
                    onSuccess()
                    runSelfCheck()
                }
                is Enforcer.Result.Failed -> AlertDialog.Builder(this)
                    .setMessage(getString(failed, describe(result)))
                    .setPositiveButton(android.R.string.ok, null)
                    .show()
            }
        }
    }

    private fun describe(failure: Enforcer.Result.Failed): String = when (failure.reason) {
        Enforcer.Reason.DNS_NOT_SERVING -> getString(R.string.dns_error_not_serving)
        Enforcer.Reason.DNS_SETTING_FAILED -> getString(R.string.dns_error_setting) + (failure.detail?.let { " ($it)" } ?: "")
        Enforcer.Reason.DNS_INVALID_HOST -> getString(R.string.dns_error_invalid)
        Enforcer.Reason.NO_CHROME -> getString(R.string.error_no_chrome)
        Enforcer.Reason.NOT_OWNER -> getString(R.string.error_not_owner)
        Enforcer.Reason.ALREADY_ARMED -> getString(R.string.error_already_armed)
        Enforcer.Reason.NOT_ENROLLED -> getString(R.string.error_not_enrolled)
        Enforcer.Reason.ARMED -> getString(R.string.error_armed)
        Enforcer.Reason.UNEXPECTED -> getString(R.string.error_unexpected, failure.detail.orEmpty())
    }

    /** Only after teardown has finished and device owner is cleared. */
    private fun offerUninstall() {
        if (enforcer.isDeviceOwner) return
        try {
            startActivity(Intent(Intent.ACTION_DELETE, Uri.fromParts("package", packageName, null)))
        } catch (e: android.content.ActivityNotFoundException) {
            message(getString(R.string.uninstall_by_hand))
        }
    }

    private companion object {
        const val REFRESH_MS = 1000L

        /** The largest envelope, plus the APK an update carries after it. */
        const val MAX_IMPORT = (1 shl 20) + 1024 + SessionServer.MAX_APK
    }
}
