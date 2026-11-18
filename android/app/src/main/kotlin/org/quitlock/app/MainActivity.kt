package org.quitlock.app

import android.app.Activity
import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.hardware.usb.UsbManager
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.TextView
import org.quitlock.core.AppRules
import org.quitlock.core.BundleResult
import org.quitlock.core.Json
import org.quitlock.core.Lifecycle
import org.quitlock.core.Pending
import org.quitlock.core.PendingKind
import org.quitlock.core.RePair
import org.quitlock.core.ResultCode
import org.quitlock.core.SessionServer
import java.text.DateFormat
import java.util.Date
import java.util.concurrent.Executors

/**
 * The whole phone UI (spec section 10). It always shows the current state
 * and any running countdown, and there is no way to hide it.
 *
 * Built in code on the platform's views, so the app needs no UI library.
 * Colours come from res/values(-night)/colors.xml.
 */
class MainActivity : Activity() {
    internal lateinit var core: Core
    private lateinit var enforcer: Enforcer
    private val worker = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    private lateinit var statePill: TextView
    private lateinit var detailView: TextView
    private lateinit var factsView: LinearLayout
    private lateinit var checkView: TextView
    private lateinit var updateErrorView: TextView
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
    private lateinit var appsList: TextView
    private lateinit var historyList: LinearLayout
    private lateinit var removeButton: Button

    private var busy = false

    /** The pending action as last read by the background tick. */
    private var pending: Pending? = null
    private var ticking = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        core = Core.get(this)
        enforcer = core.enforcer

        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(20), dp(16), dp(24))
        }

        // Header.
        val header = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(4), 0, dp(4), dp(14))
        }
        header.addView(text(getString(R.string.app_name), 24f, R.color.text, bold = true), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        if (BuildConfig.DEBUG) header.addView(pill("DEV", R.color.danger, R.color.danger_soft))
        column.addView(header)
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
        checkView = text("", 14f, R.color.text_muted).apply { setPadding(0, dp(12), 0, 0) }
        // The one problem the user can fix from here: the battery exemption.
        checkView.setOnClickListener {
            if (enforcer.lifecycle == Lifecycle.ARMED && !Battery.exempt(this)) askBatteryExemption { runSelfCheck() }
        }
        status.addView(checkView)
        updateErrorView = text("", 14f, R.color.danger).apply { setPadding(0, dp(8), 0, 0) }
        status.addView(updateErrorView)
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
            worker.execute {
                core.processor.cancelRePair()
                main.post { if (!isDestroyed) render() }
            }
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

        // Suspended apps.
        appsCard = card(column)
        appsCard.addView(sectionTitle(R.string.apps_suspended_title))
        appsList = text("", 14f, R.color.text).apply { setPadding(0, dp(6), 0, 0) }
        appsCard.addView(appsList)
        appsCard.addView(text(getString(R.string.apps_suspended), 13f, R.color.text_muted).apply { setPadding(0, dp(8), 0, 0) })

        // History.
        val history = card(column)
        history.addView(sectionTitle(R.string.section_history))
        historyList = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(0, dp(4), 0, 0) }
        history.addView(historyList)
        history.addView(text(getString(R.string.history_more), 12f, R.color.text_muted).apply { setPadding(0, dp(10), 0, 0) })

        removeButton = button(column, R.string.button_remove, Style.DANGER, ::confirmRemove)

        setContentView(ScrollView(this).apply {
            setBackgroundColor(getColor(R.color.bg))
            isFillViewport = true
            addView(column)
            // Keep clear of the status and navigation bars, also where Android
            // draws the app under them (API 35 and later), and keep the margins.
            setOnApplyWindowInsetsListener { _, insets ->
                @Suppress("DEPRECATION")
                val bars = if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.R) {
                    insets.getInsets(android.view.WindowInsets.Type.systemBars() or android.view.WindowInsets.Type.displayCutout())
                } else {
                    android.graphics.Insets.of(insets.systemWindowInsetLeft, insets.systemWindowInsetTop, insets.systemWindowInsetRight, insets.systemWindowInsetBottom)
                }
                column.setPadding(dp(16) + bars.left, dp(20) + bars.top, dp(16) + bars.right, dp(24) + bars.bottom)
                insets
            }
        })
        accessoryIntent(intent)
    }

    // --- Building blocks ------------------------------------------------

    internal fun dp(value: Int) = (value * resources.displayMetrics.density).toInt()

    internal fun text(value: String, size: Float, color: Int, bold: Boolean = false) = TextView(this).apply {
        text = value
        textSize = size
        setTextColor(getColor(color))
        if (bold) setTypeface(typeface, Typeface.BOLD)
        setLineSpacing(0f, 1.15f)
    }

    internal fun sectionTitle(label: Int) =
        text(getString(label).uppercase(), 12f, R.color.text_muted, bold = true).apply { letterSpacing = 0.08f }

    private fun rounded(fill: Int, radius: Int, stroke: Int? = null, strokeWidth: Int = 1) = GradientDrawable().apply {
        cornerRadius = dp(radius).toFloat()
        setColor(getColor(fill))
        if (stroke != null) setStroke(dp(strokeWidth), getColor(stroke))
    }

    internal fun card(parent: LinearLayout, accent: Int? = null) = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(dp(18), dp(16), dp(18), dp(18))
        background = rounded(R.color.surface, 18, accent ?: R.color.outline, if (accent != null) 2 else 1)
        parent.addView(this, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(12) })
    }

    private fun pill(label: String, fg: Int, bg: Int) = text(label, 12f, fg, bold = true).apply {
        setPadding(dp(12), dp(5), dp(12), dp(5))
        background = rounded(bg, 99)
        letterSpacing = 0.04f
    }

    private fun setPill(view: TextView, label: String, fg: Int, bg: Int) {
        view.text = "●  $label"
        view.setTextColor(getColor(fg))
        view.background = rounded(bg, 99)
    }

    internal enum class Style { PRIMARY, SECONDARY, DANGER }

    internal fun button(parent: LinearLayout, label: Int, style: Style, onClick: () -> Unit) = Button(this).apply {
        setText(label)
        isAllCaps = false
        textSize = 15f
        setTypeface(typeface, Typeface.BOLD)
        stateListAnimator = null
        minHeight = dp(50)
        val (fill, fg, stroke) = when (style) {
            Style.PRIMARY -> Triple(R.color.accent, R.color.on_accent, null)
            Style.SECONDARY -> Triple(R.color.surface, R.color.accent, R.color.outline)
            Style.DANGER -> Triple(R.color.danger_soft, R.color.danger, null)
        }
        setTextColor(getColor(fg))
        background = RippleDrawable(ColorStateList.valueOf(getColor(R.color.ripple)), rounded(fill, 14, stroke), null)
        setOnClickListener { onClick() }
        parent.addView(this, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(12) })
    }

    private fun factRow(label: String, value: String) = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        setPadding(0, dp(4), 0, dp(4))
        addView(text(label, 14f, R.color.text_muted), LinearLayout.LayoutParams(dp(96), WRAP_CONTENT))
        addView(text(value, 14f, R.color.text), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
    }

    internal fun View.shown(visible: Boolean) {
        visibility = if (visible) View.VISIBLE else View.GONE
    }

    internal fun Button.usable(enabled: Boolean) {
        isEnabled = enabled
        alpha = if (enabled) 1f else 0.45f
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
     * has passed, apply the action. Then show the result.
     */
    private fun tick() {
        if (ticking || busy) return
        ticking = true
        worker.execute {
            val applied = try {
                core.processor.runDue()
            } catch (e: RuntimeException) {
                null
            }
            val current = core.engine.current()
            val events = Events.get(this).latest(HISTORY_ROWS)
            people.load()
            main.post {
                ticking = false
                if (isDestroyed) return@post
                pending = current
                render()
                renderHistory(events)
                if (applied != null) {
                    runSelfCheck()
                    // A completed exit has already torn everything down.
                    if (applied.kind == PendingKind.EXIT) offerUninstall()
                }
            }
        }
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
        worker.execute { sessions.accessoryAttached() }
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

    override fun onDestroy() {
        worker.shutdown()
        super.onDestroy()
    }

    private fun render() {
        val lifecycle = enforcer.lifecycle
        val enrolment = enforcer.store.load()
        val armed = lifecycle == Lifecycle.ARMED
        when (lifecycle) {
            Lifecycle.NOT_OWNER -> setPill(statePill, getString(R.string.state_not_owner), R.color.idle, R.color.idle_soft)
            Lifecycle.UNARMED -> setPill(statePill, getString(R.string.state_unarmed), R.color.unarmed, R.color.unarmed_soft)
            Lifecycle.ARMED -> setPill(statePill, getString(R.string.state_armed), R.color.armed, R.color.armed_soft)
        }
        detailView.text = when (lifecycle) {
            Lifecycle.NOT_OWNER -> getString(R.string.detail_not_owner)
            Lifecycle.UNARMED -> getString(R.string.detail_unarmed) +
                if (enforcer.canArm) "" else "\n\n" + getString(R.string.arm_needs_enrolment)
            Lifecycle.ARMED -> getString(R.string.detail_armed)
        }
        factsView.removeAllViews()
        if (lifecycle != Lifecycle.NOT_OWNER) {
            val mode = when (enrolment.mode) {
                "solo" -> R.string.mode_solo
                "partner" -> R.string.mode_partner
                else -> R.string.mode_none
            }
            factsView.addView(factRow(getString(R.string.label_mode), getString(mode)))
            factsView.addView(factRow(getString(R.string.label_delay), tierText()))
            factsView.addView(factRow(getString(R.string.label_dns), enforcer.config.dnsHost))
        }
        factsView.addView(factRow(getString(R.string.label_version), BuildConfig.VERSION_NAME))
        val updateError = enforcer.store.lastUpdateError
        updateErrorView.shown(updateError != null)
        if (updateError != null) updateErrorView.text = getString(R.string.update_failed, updateError)
        if (!armed && !busy) checkView.shown(false)
        armButton.shown(lifecycle == Lifecycle.UNARMED)
        armButton.usable(enforcer.canArm && !busy)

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
            sessionHint.text = getString(R.string.session_idle, duration(SessionManager.LIMIT_MS), duration(SessionManager.ADB_LIMIT_MS))
        } else {
            val seconds = (remaining + 999) / 1000
            sessionTitle.shown(true)
            sessionTitle.text = getString(R.string.session_open, "%d:%02d".format(seconds / 60, seconds % 60))
            sessionHint.text = getString(if (sessions.usesAdb) R.string.session_open_hint_adb else R.string.session_open_hint)
        }
        connectButton.setText(if (remaining == null) R.string.button_connect else R.string.button_disconnect)
        connectButton.usable(!busy)
        // Only where adb is otherwise off: unarmed and in dev builds a session offers adb anyway.
        connectAdbButton.shown(remaining == null && enforcer.keepsAdbOff)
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
        if (!armed) appsCard.shown(false)
    }

    private fun tierText(): String {
        val tier = enforcer.config.delayTier
        return tier.wire.replace('_', ' ') + " · " + duration(tier.millis)
    }

    private fun runSelfCheck() {
        if (enforcer.lifecycle != Lifecycle.ARMED || busy) return
        worker.execute {
            val problems = enforcer.selfCheck()
            val suspended = enforcer.apps.suspendedApps()
            main.post {
                if (isDestroyed || enforcer.lifecycle != Lifecycle.ARMED) return@post
                checkView.shown(true)
                if (problems.isEmpty()) {
                    checkView.text = "✓  " + getString(R.string.check_ok)
                    checkView.setTextColor(getColor(R.color.armed))
                } else {
                    checkView.text = "⚠  " + getString(R.string.check_failed) + problems.joinToString("") { "\n•  $it" }
                    checkView.setTextColor(getColor(R.color.danger))
                }
                appsCard.shown(suspended.isNotEmpty())
                appsList.text = suspended.entries.sortedBy { it.key }.joinToString("\n") { (name, why) ->
                    "•  $name\n    " + getString(
                        when (why) {
                            AppRules.Reason.BLOCKLIST -> R.string.why_app_blocklist
                            AppRules.Reason.BROWSER -> R.string.why_app_browser
                            AppRules.Reason.UNTRUSTED_SOURCE -> R.string.why_app_source
                            AppRules.Reason.NEEDS_APPROVAL -> R.string.why_app_approval
                        }
                    )
                }
            }
        }
    }

    private val sessions: SessionManager get() = SessionManager.get(this)

    // --- History ------------------------------------------------------------

    private fun renderHistory(entries: List<Json.Obj>) {
        historyList.removeAllViews()
        if (entries.isEmpty()) {
            historyList.addView(text(getString(R.string.history_empty), 14f, R.color.text_muted).apply { setPadding(0, dp(4), 0, 0) })
            return
        }
        val today = DateFormat.getDateInstance(DateFormat.SHORT).format(Date())
        for (entry in entries.asReversed()) {
            val time = Date((entry["t"] as? Json.Num)?.value ?: 0)
            val day = DateFormat.getDateInstance(DateFormat.SHORT).format(time)
            val clock = DateFormat.getTimeInstance(DateFormat.SHORT).format(time)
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

    private fun describe(entry: Json.Obj): String {
        val data = entry["data"] as? Json.Obj ?: Json.Obj(emptyMap())
        fun str(key: String) = (data[key] as? Json.Str)?.value.orEmpty()
        fun kind() = PendingKind.of(str("kind"))?.let { describe(it, Json.Obj(emptyMap())) } ?: str("kind")
        return when ((entry["kind"] as? Json.Str)?.value) {
            "arm" -> getString(R.string.ev_arm)
            "disarm" -> getString(if (str("how") == "exit") R.string.ev_disarm_exit else R.string.ev_disarm_dev)
            "teardown" -> getString(R.string.ev_teardown)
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
                    str("code") != "ok" -> getString(R.string.ev_bundle_refused, type, str("code"))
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
                    else -> getString(R.string.ev_waiting_dropped, str("code"))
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

    /** "2 d 3 h", "23 h 59 min", "4 min 10 s": two units, rounded up so it never shows zero early. */
    internal fun duration(ms: Long): String {
        val seconds = (ms + 999) / 1000
        val (d, h, m) = Triple(seconds / 86_400, seconds % 86_400 / 3600, seconds % 3600 / 60)
        return when {
            d > 0 -> if (h > 0) "$d d $h h" else "$d d"
            h > 0 -> if (m > 0) "$h h $m min" else "$h h"
            else -> "$m min ${seconds % 60} s"
        }
    }

    // --- Actions ------------------------------------------------------------

    /** Cancelling a pending action is instant and needs no key. */
    private fun confirmCancel() {
        AlertDialog.Builder(this)
            .setMessage(R.string.cancel_pending_message)
            .setPositiveButton(R.string.button_cancel_pending) { _, _ ->
                worker.execute {
                    core.processor.cancelPending()
                    val current = core.engine.current()
                    main.post {
                        pending = current
                        if (!isDestroyed) render()
                        tick()
                    }
                }
            }
            .setNegativeButton(R.string.keep, null)
            .show()
    }

    /**
     * Pair a new key. In solo mode this is immediate; in partner mode it
     * waits, so the partner cannot be dropped at once.
     */
    private fun confirmRePair() {
        val partner = enforcer.store.load().hasPartner && enforcer.lifecycle == Lifecycle.ARMED
        val message = if (partner) getString(R.string.re_pair_message_partner, duration(core.partnerRePairDelayMs))
        else getString(R.string.re_pair_message)
        AlertDialog.Builder(this)
            .setTitle(R.string.re_pair_title)
            .setMessage(message)
            .setPositiveButton(R.string.button_re_pair) { _, _ ->
                worker.execute {
                    val result = core.processor.requestRePair()
                    val current = core.engine.current()
                    main.post {
                        if (isDestroyed) return@post
                        pending = current
                        render()
                        tick()
                        if (result == RePair.Busy) message(getString(R.string.why_pending))
                    }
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
        worker.execute {
            val error = try {
                if (opening) sessions.open(adb) else sessions.close()
                null
            } catch (e: java.io.IOException) {
                e.message ?: e.toString()
            }
            main.post {
                if (isDestroyed) return@post
                render()
                tick()
                if (error != null) message(getString(R.string.session_failed, error))
            }
        }
    }

    /** File fallback: the system file picker, so no storage permission is needed. */
    private fun pickBundle() {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
        @Suppress("DEPRECATION") // The platform API; avoids an AndroidX dependency.
        startActivityForResult(intent, REQUEST_IMPORT)
    }

    @Deprecated("Deprecated in the platform, used to avoid an AndroidX dependency")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        @Suppress("DEPRECATION")
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == REQUEST_BATTERY) {
            // Whatever the user chose: the self-check reports a refusal.
            val then = afterBattery
            afterBattery = null
            then?.invoke()
            return
        }
        if (requestCode == REQUEST_SCREEN_LOCK) {
            val then = afterScreenLock
            afterScreenLock = null
            if (resultCode == RESULT_OK) then?.invoke()
            return
        }
        val uri = data?.data
        if (requestCode != REQUEST_IMPORT || resultCode != RESULT_OK || uri == null) return
        worker.execute {
            val text = try {
                val bytes = contentResolver.openInputStream(uri)?.use { readUpTo(it, MAX_IMPORT + 1) }
                when {
                    bytes == null -> getString(R.string.import_unreadable)
                    bytes.size > MAX_IMPORT -> getString(R.string.import_too_large)
                    // The same acceptance path a session uses.
                    else -> describe(core.processor.process(bytes))
                }
            } catch (e: java.io.IOException) {
                getString(R.string.import_unreadable)
            } catch (e: SecurityException) {
                getString(R.string.import_unreadable)
            }
            main.post {
                if (isDestroyed) return@post
                render()
                tick()
                message(text)
            }
        }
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

    internal fun describe(result: BundleResult): String {
        val why = when (result.code) {
            ResultCode.OK -> return getString(
                when {
                    result.waiting -> R.string.bundle_waiting
                    result.delayed -> R.string.bundle_delayed
                    else -> R.string.bundle_applied
                }
            )
            ResultCode.MALFORMED -> R.string.why_malformed
            ResultCode.UNSUPPORTED_VERSION, ResultCode.UNSUPPORTED_TYPE -> R.string.why_unsupported
            ResultCode.MISSING_SIGNATURE, ResultCode.UNKNOWN_KEY, ResultCode.BAD_SIGNATURE -> R.string.why_signature
            ResultCode.WRONG_DEVICE -> R.string.why_wrong_device
            ResultCode.EXPIRED -> R.string.why_expired
            ResultCode.STALE_SEQUENCE, ResultCode.SEQUENCE_IN_FUTURE -> R.string.why_sequence
            ResultCode.WRONG_STATE, ResultCode.NOT_PERMITTED -> R.string.why_state
            ResultCode.INSUFFICIENT_SIGNATURES -> R.string.why_signers
            ResultCode.CONFIG_CHANGED -> R.string.why_config_changed
            ResultCode.INVALID_CONFIG -> R.string.why_config
            ResultCode.PENDING_ACTION_EXISTS -> R.string.why_pending
            ResultCode.APK_MISMATCH -> R.string.why_apk_mismatch
            ResultCode.APK_REJECTED -> R.string.why_apk_rejected
            ResultCode.APPROVAL_PENDING -> R.string.why_approval_pending
        }
        return getString(R.string.bundle_rejected, result.code.wire, getString(why))
    }

    internal fun message(text: String) {
        AlertDialog.Builder(this).setMessage(text).setPositiveButton(android.R.string.ok, null).show()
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
        try {
            afterBattery = then
            @Suppress("DEPRECATION")
            startActivityForResult(Battery.request(this), REQUEST_BATTERY)
        } catch (e: ActivityNotFoundException) {
            afterBattery = null
            then()
        }
    }

    private var afterBattery: (() -> Unit)? = null

    private fun showArmDialog() {
        if (enforcer.store.load().ownerSecret != null) {
            // The owner's phone PIN or password stands in for typing ARM.
            AlertDialog.Builder(this)
                .setTitle(R.string.arm_title)
                .setMessage(getString(R.string.arm_summary_secret, enforcer.config.dnsHost, tierText()))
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
        }
        val frame = LinearLayout(this).apply {
            setPadding(dp(22), 0, dp(22), 0)
            addView(input, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }
        val dialog = AlertDialog.Builder(this)
            .setTitle(R.string.arm_title)
            .setMessage(getString(R.string.arm_summary, enforcer.config.dnsHost, tierText(), word))
            .setView(frame)
            .setPositiveButton(R.string.button_arm) { _, _ -> run(R.string.arm_working, R.string.arm_failed) { enforcer.arm() } }
            .setNegativeButton(R.string.cancel, null)
            .show()
        val confirm = dialog.getButton(AlertDialog.BUTTON_POSITIVE)
        confirm.isEnabled = false
        input.addTextChangedListener(object : TextWatcher {
            override fun afterTextChanged(s: Editable?) {
                confirm.isEnabled = s?.toString()?.trim() == word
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
                    if (enforcer.lifecycle == Lifecycle.ARMED && hook != null) hook.removeNow(this) else enforcer.teardown()
                }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    /** Run a policy action off the main thread and report the outcome. */
    private fun run(working: Int, failed: Int, onSuccess: () -> Unit = {}, action: () -> Enforcer.Result) {
        busy = true
        render()
        checkView.shown(true)
        checkView.setText(working)
        checkView.setTextColor(getColor(R.color.text_muted))
        worker.execute {
            val result = try {
                action()
            } catch (e: RuntimeException) {
                Enforcer.Result.Failed(Enforcer.Reason.DNS_SETTING_FAILED, e.toString())
            }
            main.post {
                busy = false
                if (isDestroyed) return@post
                checkView.shown(false)
                render()
                tick()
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
    }

    private fun describe(failure: Enforcer.Result.Failed): String = when (failure.reason) {
        Enforcer.Reason.DNS_NOT_SERVING -> getString(R.string.dns_error_not_serving)
        Enforcer.Reason.DNS_SETTING_FAILED -> getString(R.string.dns_error_setting) + (failure.detail?.let { " ($it)" } ?: "")
        Enforcer.Reason.DNS_INVALID_HOST -> getString(R.string.dns_error_invalid)
        Enforcer.Reason.NO_CHROME -> getString(R.string.error_no_chrome)
        else -> failure.reason.name
    }

    /** Run [action] off the main thread, then [after] with its result and a fresh screen. */
    internal fun background(action: () -> Any?, after: (Any?) -> Unit) {
        worker.execute {
            val result = try {
                action()
            } catch (e: RuntimeException) {
                null
            }
            main.post {
                if (isDestroyed) return@post
                after(result)
                tick()
            }
        }
    }

    private var afterScreenLock: (() -> Unit)? = null

    /** Ask Android to confirm the phone's screen lock, then run [then]. */
    internal fun confirmScreenLock(title: String, then: () -> Unit) {
        val keyguard = getSystemService(android.app.KeyguardManager::class.java)
        @Suppress("DEPRECATION") // The platform API, available from API 21; avoids a biometric library.
        val intent = keyguard?.createConfirmDeviceCredentialIntent(title, null)
        if (intent == null) {
            message(getString(R.string.secret_no_screen_lock))
            return
        }
        afterScreenLock = then
        @Suppress("DEPRECATION")
        startActivityForResult(intent, REQUEST_SCREEN_LOCK)
    }

    /** Only after teardown has finished and device owner is cleared. */
    private fun offerUninstall() {
        if (enforcer.isDeviceOwner) return
        startActivity(Intent(Intent.ACTION_DELETE, Uri.fromParts("package", packageName, null)))
    }

    private companion object {
        const val REFRESH_MS = 1000L
        const val REQUEST_IMPORT = 1
        const val REQUEST_SCREEN_LOCK = 2
        const val REQUEST_BATTERY = 3
        const val HISTORY_ROWS = 8

        /** The largest envelope, plus the APK an update carries after it. */
        const val MAX_IMPORT = (1 shl 20) + 1024 + SessionServer.MAX_APK
    }
}
