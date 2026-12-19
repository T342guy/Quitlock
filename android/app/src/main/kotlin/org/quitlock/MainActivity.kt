package org.quitlock

import android.Manifest
import android.app.AlertDialog
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.drawable.RippleDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowManager
import android.widget.Button
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import dev.t342.tracemark.atMostEvery
import dev.t342.tracemark.logger
import org.quitlock.core.Config
import org.quitlock.core.Enrolment
import org.quitlock.core.Lifecycle
import org.quitlock.core.Pending
import org.quitlock.core.PendingKind
import org.quitlock.core.SessionServer
import org.quitlock.core.SetupStage
import java.io.IOException
import kotlin.time.Duration.Companion.minutes

/** The developer log (docs/src/dev/debugging.md): work on this screen that failed. */
private val trace = logger("Screens")

/**
 * The main screen (docs/src/guide/phone-app.md): how far setup has got, any
 * countdown and anything waiting for approval, whether a computer is
 * connected, and a short list of the other screens. It always shows the
 * state and any running countdown, and there is no way to hide them.
 */
class MainActivity : QuitLockActivity() {
    private val enforcer get() = core.enforcer
    private val words by lazy { EventWords(this) }

    private lateinit var state: StateHeader
    private lateinit var checkRow: LinearLayout
    private lateinit var checkIcon: ImageView
    private lateinit var checkView: TextView
    private lateinit var checkChevron: ImageView
    private lateinit var problemView: TextView
    private lateinit var armButton: Button
    private lateinit var uninstallButton: Button

    private lateinit var pendingCard: LinearLayout
    private lateinit var pendingWhat: TextView
    private lateinit var pendingTime: TextView
    private lateinit var pendingBar: ProgressBar
    private lateinit var cancelButton: Button

    /** Android 13 and later: asks to show countdowns in the notifications. */
    private lateinit var notifyCard: LinearLayout

    private lateinit var people: PeopleViews

    private lateinit var rePairCard: LinearLayout
    private lateinit var stopRePairButton: Button

    private lateinit var computerCard: LinearLayout
    private lateinit var computerText: TextView
    private lateinit var debugButton: Button
    private lateinit var importButton: Button

    private lateinit var peopleRow: LinearLayout
    private lateinit var addPartnerRow: LinearLayout
    private lateinit var checksRow: LinearLayout
    private lateinit var checksValue: TextView
    private lateinit var leaveRow: LinearLayout

    /**
     * What the screen shows about the phone, read on the worker: reading it
     * takes several calls into the system, too slow for the main thread.
     */
    private class Snapshot(
        val lifecycle: Lifecycle,
        val stage: SetupStage,
        val enrolment: Enrolment,
        /** The enrolled config; null until one has arrived. Never the defaults. */
        val config: Config?,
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
        /** What the last self-check found. */
        val problems: List<String>,
        val suspended: Int,
        val pending: Pending?,
        /** When [pending] was read (elapsedRealtime), so the timer can run between reads. */
        val readAt: Long,
    )

    private lateinit var snap: Snapshot

    private fun snapshot(): Snapshot {
        val enrolment = enforcer.store.load()
        val lifecycle = enforcer.lifecycle
        val armed = lifecycle == Lifecycle.ARMED
        return Snapshot(
            lifecycle = lifecycle,
            stage = SetupStage.of(lifecycle, enrolment),
            enrolment = enrolment,
            config = enrolment.config?.let(Config::parse),
            canArm = enforcer.canArm,
            keepsAdbOff = enforcer.keepsAdbOff,
            updateError = enforcer.store.lastUpdateError,
            removing = enforcer.store.removing,
            removed = enforcer.store.removed,
            removedDnsHost = enforcer.store.removedDnsHost,
            upkeepError = enforcer.store.upkeepError,
            problems = enforcer.lastProblems,
            suspended = if (armed) enforcer.apps.suspendedApps().size else 0,
            pending = if (armed) core.engine.current() else null,
            readAt = SystemClock.elapsedRealtime(),
        )
    }

    private var ticking = false

    /** A change whose delay passed but which could not be applied: the last attempt's error. */
    private var dueProblem: String? = null

    /** What the facts last showed, so they are rebuilt only when it changes. */
    private var shownFacts: List<Pair<String, String>>? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // A main screen that keeps crashing must not stand between the
        // user and the ways out: open recovery instead.
        if (Crashes.mainScreenLooping(this)) {
            toRescue()
            return
        }
        try {
            build()
            confirmCancelIfAsked(intent)
        } catch (t: Throwable) {
            Crashes.contained("main-screen", t)
            toRescue()
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        if (!rescued) confirmCancelIfAsked(intent)
    }

    /** The countdown notification's Cancel: the same confirmation as the button here. */
    private fun confirmCancelIfAsked(intent: Intent?) {
        if (intent?.getBooleanExtra(EXTRA_CONFIRM_CANCEL, false) != true) return
        intent.removeExtra(EXTRA_CONFIRM_CANCEL)
        if (snap.pending != null) confirmCancel()
    }

    /** This screen failed: recovery takes over, with the ways out. */
    private fun toRescue() {
        rescued = true
        try {
            startActivity(Intent(this, RescueActivity::class.java))
        } finally {
            finish()
        }
    }

    /** Dev builds: says so, and whether tester mode is on (it can change in Settings). */
    private var devPill: TextView? = null

    /** Set once recovery has taken over, so nothing else runs here. */
    private var rescued = false

    private fun build() {
        val column = screen(getString(R.string.app_name), back = false)
        if (BuildKind.current == BuildKind.DEV) {
            devPill = pill(getString(R.string.dev_pill), R.color.danger, R.color.danger_soft)
            header.addView(devPill)
        }
        header.addView(iconButton(R.drawable.ic_settings, R.string.settings_title) { startActivity(Intent(this, SettingsActivity::class.java)) })

        // The state: always at the top, and never hidden.
        state = StateHeader(this, column)
        val status = state.root
        checkIcon = icon(R.drawable.ic_checks, R.color.armed, 22).apply { (layoutParams as LinearLayout.LayoutParams).marginEnd = dp(10) }
        checkView = text("", 16f, R.color.armed).apply { typeface = Fonts.semibold(this@MainActivity) }
        checkChevron = icon(R.drawable.ic_chevron, R.color.armed, 20)
        checkRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(48)
            setPadding(dp(8), 0, dp(8), 0)
            background = RippleDrawable(ColorStateList.valueOf(getColor(R.color.ripple)), null, rounded(R.color.surface, 10))
            setOnClickListener { startActivity(Intent(this@MainActivity, ChecksActivity::class.java)) }
            addView(checkIcon)
            addView(checkView, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            addView(checkChevron)
            shown(false)
        }
        status.addView(checkRow, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(-dp(8), dp(8), -dp(8), -dp(8)) })
        problemView = text("", 14f, R.color.danger).apply { setPadding(0, dp(12), 0, 0); shown(false) }
        status.addView(problemView)
        armButton = button(status, R.string.button_arm, Style.PRIMARY, ::confirmArm)
        uninstallButton = button(status, R.string.button_uninstall, Style.PRIMARY, ::offerUninstall)

        // Countdown.
        val (countdown, counting) = bandedCard(column, R.drawable.ic_hourglass, getString(R.string.pending_title), R.color.pending, R.color.pending_soft)
        pendingCard = countdown
        pendingWhat = text("", 19f, R.color.text, bold = true)
        counting.addView(pendingWhat)
        counting.addView(text(getString(R.string.pending_takes_effect), 14f, R.color.text_muted).apply { setPadding(0, dp(16), 0, 0) })
        pendingTime = text("", 40f, R.color.text).apply {
            typeface = Fonts.mono(this@MainActivity)
            fontFeatureSettings = "tnum"
        }
        counting.addView(pendingTime)
        pendingBar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 1000
            progressTintList = ColorStateList.valueOf(getColor(R.color.amber))
            progressBackgroundTintList = ColorStateList.valueOf(getColor(R.color.sunken))
            importantForAccessibility = android.view.View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }
        counting.addView(pendingBar, LinearLayout.LayoutParams(MATCH_PARENT, dp(8)).apply { topMargin = dp(12) })
        cancelButton = button(counting, R.string.button_cancel_pending, Style.SECONDARY, ::confirmCancel)

        // Countdowns in the notifications: asked once, and again from Settings.
        notifyCard = card(column)
        notifyCard.addView(text(getString(R.string.notify_ask_title), 16f, R.color.text, bold = true))
        notifyCard.addView(text(getString(R.string.notify_ask_detail), 14f, R.color.text_muted).apply { setPadding(0, dp(6), 0, 0) })
        button(notifyCard, R.string.notify_ask_allow, Style.SECONDARY) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), NOTIFY_REQUEST)
            }
        }
        button(notifyCard, R.string.notify_ask_later, Style.SECONDARY) {
            prefs.countdownAsked = true
            render()
        }

        // A change waiting for approval, and how to approve it.
        people = PeopleViews(this, column, withWaiting = true, withPeople = false)

        // Waiting for a new key.
        rePairCard = card(column, accent = R.color.accent)
        rePairCard.addView(text(getString(R.string.re_pair_waiting_title), 16f, R.color.accent, bold = true))
        rePairCard.addView(text(getString(R.string.re_pair_waiting), 14f, R.color.text).apply { setPadding(0, dp(6), 0, 0) })
        stopRePairButton = button(rePairCard, R.string.button_stop_re_pair, Style.SECONDARY) {
            background({ core.processor.cancelRePair() }, markBusy = true) {}
        }

        // Computer: one line, and the one tap an armed phone may need.
        computerCard = card(column)
        computerCard.addView(LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            addView(icon(R.drawable.ic_usb, R.color.accent, 22).apply { (layoutParams as LinearLayout.LayoutParams).marginEnd = dp(10) })
            addView(sectionTitle(R.string.section_computer))
        })
        computerText = text("", 14f, R.color.text_muted).apply { setPadding(0, dp(8), 0, 0) }
        computerCard.addView(computerText)
        debugButton = button(computerCard, getString(R.string.button_debugging_on, duration(DebugWindow.LIMIT_MS)), Style.SECONDARY, ::toggleDebugging)
        importButton = button(computerCard, R.string.button_import, Style.SECONDARY, ::pickBundle)

        // The other screens.
        val more = card(column).apply { setPadding(dp(8), dp(4), dp(8), dp(4)) }
        peopleRow = navRow(more, R.string.section_people, R.drawable.ic_people) { startActivity(Intent(this, PeopleActivity::class.java)) }.first
        addPartnerRow = navRow(more, R.string.add_partner, R.drawable.ic_person_add) {
            startActivity(Intent(this, PeopleActivity::class.java).putExtra(PeopleActivity.EXTRA_ADD_PARTNER, true))
        }.first
        navRow(more, R.string.section_checks, R.drawable.ic_checks) { startActivity(Intent(this, ChecksActivity::class.java)) }.let { (row, value) ->
            checksRow = row
            checksValue = value
        }
        navRow(more, R.string.section_history, R.drawable.ic_history) { startActivity(Intent(this, HistoryActivity::class.java)) }
        leaveRow = navRow(more, R.string.section_leave, R.drawable.ic_leave) { startActivity(Intent(this, LeaveActivity::class.java)) }.first

        // Read once here, so the first frame is right; from then on, on the worker.
        snap = snapshot()
        render()
    }

    // --- Refresh ----------------------------------------------------------

    /** The countdown and the computer line move every second; the rest is read every few seconds. */
    private val refresh = object : Runnable {
        private var count = 0
        override fun run() {
            render()
            if (count++ % READ_EVERY == 0) tick()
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
        val queued = onWorker {
            try {
                var problem: String? = null
                val applied = try {
                    core.processor.runDue()
                } catch (e: RuntimeException) {
                    trace.atMostEvery(1.minutes, "run-due")?.error("running due actions from the main screen failed", "then" to "the problem is shown on the screen", cause = e)
                    problem = e.message ?: e.toString()
                    null
                }
                val next = snapshot()
                people.load()
                main.post {
                    ticking = false
                    if (isDestroyed) return@post
                    snap = next
                    dueProblem = problem
                    render()
                    if (applied != null) {
                        runSelfCheck()
                        // A completed exit has already torn everything down.
                        if (applied.kind == PendingKind.EXIT) offerUninstall()
                    }
                }
            } catch (e: RuntimeException) {
                trace.atMostEvery(1.minutes, "tick")?.error("updating the main screen failed", "then" to "tried again at the next tick", cause = e)
                main.post { ticking = false }
            }
        }
        if (!queued) ticking = false
    }

    override fun busyChanged() = render()

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode != NOTIFY_REQUEST) return
        prefs.countdownAsked = true
        // A save of the countdown posts it, if one is running.
        if (Countdowns.allowed(this)) onWorker { core.engine.current() }
        render()
    }

    override fun afterWork() {
        render()
        tick()
    }

    override fun onResume() {
        super.onResume()
        if (rescued) return
        devPill?.text = getString(if (TesterMode.on(this)) R.string.dev_pill_tester else R.string.dev_pill)
        // The app was started again with the CLI's accessory still plugged in.
        onWorker { Links.get(this).accessory(null) }
        refresh.run()
        runSelfCheck()
    }

    override fun onPause() {
        main.removeCallbacks(refresh)
        super.onPause()
    }

    private fun render() {
        if (rescued) return
        try {
            renderNow()
        } catch (t: Throwable) {
            Crashes.contained("main-screen", t)
            toRescue()
        }
    }

    private fun renderNow() {
        val s = snap
        val lifecycle = s.lifecycle
        val armed = lifecycle == Lifecycle.ARMED

        // Petrol and a lock when armed; grey and an open lock before.
        when (s.stage) {
            SetupStage.NOT_OWNER -> state.show(getString(R.string.state_not_owner), R.drawable.ic_unlock, R.color.idle, R.color.idle_soft, R.color.bg)
            SetupStage.NO_KEYS -> state.show(getString(R.string.state_no_keys), R.drawable.ic_unlock, R.color.idle, R.color.idle_soft, R.color.bg)
            SetupStage.READY -> state.show(getString(R.string.state_unarmed), R.drawable.ic_unlock, R.color.idle, R.color.idle_soft, R.color.bg)
            SetupStage.ARMED -> state.show(getString(R.string.state_armed), R.drawable.ic_lock, R.color.armed, R.color.armed_soft, R.color.on_accent)
        }
        state.detail.text = when (s.stage) {
            SetupStage.NOT_OWNER -> when {
                !s.removed -> getString(R.string.detail_not_owner)
                s.removedDnsHost != null -> getString(R.string.detail_removed) + "\n\n" + getString(R.string.detail_removed_dns, s.removedDnsHost)
                else -> getString(R.string.detail_removed)
            }
            SetupStage.NO_KEYS -> getString(R.string.detail_no_keys)
            SetupStage.READY -> getString(R.string.detail_unarmed)
            SetupStage.ARMED -> getString(R.string.detail_armed)
        }
        // Only settings the phone really has: never defaults standing in for them.
        val config = s.config
        val facts = if (config == null || lifecycle == Lifecycle.NOT_OWNER) emptyList() else listOf(
            getString(R.string.label_mode) to getString(if (s.enrolment.hasPartner) R.string.mode_partner else R.string.mode_solo),
            getString(R.string.label_delay) to tierText(config.delayTier),
            getString(R.string.label_dns) to config.dnsHost,
        )
        if (facts != shownFacts) {
            shownFacts = facts
            state.showFacts(facts)
        }
        checkRow.shown(armed)
        if (armed) {
            if (s.problems.isEmpty()) showCheck(getString(R.string.check_ok), R.color.armed, opens = true)
            else showCheck(resources.getQuantityString(R.plurals.check_problems, s.problems.size, s.problems.size), R.color.danger, opens = true)
        }
        val problems = listOfNotNull(
            s.updateError?.let { getString(R.string.update_failed, it) },
            dueProblem?.let { getString(R.string.due_failed, it) },
            s.upkeepError?.takeIf { dueProblem == null }?.let { getString(R.string.upkeep_failed, it) },
            getString(R.string.removal_unfinished).takeIf { s.removing && lifecycle == Lifecycle.UNARMED },
            getString(R.string.state_damaged).takeIf { s.enrolment.damaged && lifecycle != Lifecycle.NOT_OWNER },
        )
        problemView.shown(problems.isNotEmpty())
        problemView.text = problems.joinToString("\n\n")
        armButton.shown(lifecycle == Lifecycle.UNARMED && s.canArm)
        armButton.usable(!busy)
        uninstallButton.shown(lifecycle == Lifecycle.NOT_OWNER && s.removed)
        uninstallButton.usable(!busy)

        val waiting = s.pending
        pendingCard.shown(waiting != null)
        cancelButton.usable(!busy)
        if (waiting != null) {
            val left = (waiting.countdown.remainingMs - (SystemClock.elapsedRealtime() - s.readAt)).coerceAtLeast(0)
            pendingWhat.text = words.describe(waiting.kind, waiting.data)
            pendingTime.text = duration(left)
            val done = 1.0 - left.toDouble() / waiting.totalMs.coerceAtLeast(1)
            pendingBar.progress = (done * 1000).toInt().coerceIn(0, 1000)
        }

        notifyCard.shown(armed && !Countdowns.allowed(this) && !prefs.countdownAsked)

        people.render(lifecycle, busy)

        rePairCard.shown(s.enrolment.awaitingReEnrolment && lifecycle != Lifecycle.NOT_OWNER)
        stopRePairButton.usable(!busy)

        renderComputer(s)

        peopleRow.shown(s.stage == SetupStage.READY || armed)
        // Easy to find until there is one; then People has Add another partner.
        addPartnerRow.shown((s.stage == SetupStage.READY || armed) && people.wantsFirstPartner)
        checksRow.shown(armed)
        checksValue.text = if (s.suspended > 0) resources.getQuantityString(R.plurals.apps_suspended_count, s.suspended, s.suspended) else ""
        leaveRow.shown(lifecycle != Lifecycle.NOT_OWNER)
    }

    private fun renderComputer(s: Snapshot) {
        val window = DebugWindow.peek()?.remainingMs
        val connected = Links.peek()?.connected == true
        computerCard.shown(s.lifecycle != Lifecycle.NOT_OWNER)
        computerText.text = when {
            window != null -> getString(R.string.debugging_open, clock(window))
            connected -> getString(R.string.computer_connected)
            s.keepsAdbOff -> getString(R.string.computer_idle_armed)
            else -> getString(R.string.computer_idle)
        }
        computerText.setTextColor(getColor(if (window != null || connected) R.color.text else R.color.text_muted))
        debugButton.text = if (window != null) getString(R.string.button_debugging_off) else getString(R.string.button_debugging_on, duration(DebugWindow.LIMIT_MS))
        debugButton.shown(window != null || s.keepsAdbOff)
        debugButton.usable(!busy)
        importButton.usable(!busy)
        // Keep the screen on while the computer works, if Settings says so.
        if ((window != null || connected) && prefs.keepScreenOn) {
            this.window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        } else {
            this.window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
    }

    private fun clock(ms: Long): String {
        val seconds = (ms + 999) / 1000
        return "%d:%02d".format(seconds / 60, seconds % 60)
    }

    /** The line under the facts: the self-check's result, which [opens] the Checks screen. */
    private fun showCheck(value: String, color: Int, opens: Boolean) {
        checkRow.shown(true)
        checkView.text = value
        checkView.setTextColor(getColor(color))
        checkIcon.drawable.setTint(getColor(color))
        checkChevron.drawable.setTint(getColor(color))
        checkChevron.shown(opens)
        checkRow.isClickable = opens
        checkRow.isFocusable = opens
    }

    /** Check and repair now, while someone is looking; the result shows on the next read. */
    private fun runSelfCheck() {
        if (snap.lifecycle != Lifecycle.ARMED || busy) return
        onWorker {
            try {
                enforcer.selfCheck()
            } catch (e: RuntimeException) {
                // Shown as an upkeep problem when it keeps failing.
                trace.warn("self-check from the main screen failed", "then" to "upkeep runs it again", cause = e)
            }
            main.post { tick() }
        }
    }

    // --- Actions ------------------------------------------------------------

    /** Cancelling a pending action is instant and needs no key. */
    private fun confirmCancel() {
        AlertDialog.Builder(this)
            .setMessage(R.string.cancel_pending_message)
            .setPositiveButton(R.string.button_cancel_pending) { _, _ ->
                background({ core.processor.cancelPending() }, markBusy = true) {}
            }
            .setNegativeButton(R.string.keep, null)
            .show()
    }

    /** Allow USB debugging for a few minutes, or turn it off again. */
    private fun toggleDebugging() {
        val window = DebugWindow.get(this)
        val opening = window.remainingMs == null
        background({
            try {
                if (opening) window.open() else window.close()
                null
            } catch (e: Exception) {
                e.message ?: e.toString()
            }
        }, markBusy = true) { error ->
            if (error != null) message(getString(R.string.debugging_failed, error))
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
                    // The same acceptance path a computer's connection uses.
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

    /** The arm dialog's line on USB debugging, true to this build. */
    private fun armAdbLine(): String =
        if (TesterMode.releaseLike(this)) getString(R.string.arm_adb, duration(DebugWindow.LIMIT_MS)) else getString(R.string.arm_adb_dev)

    private fun showArmDialog() {
        // A dev build may arm with nothing enrolled; it then enforces the defaults.
        val config = snap.config ?: Config.DEFAULT
        val dns = config.dnsHost
        val tier = tierText(config.delayTier)
        if (snap.enrolment.ownerSecret != null) {
            // The owner's phone PIN or password stands in for typing ARM.
            AlertDialog.Builder(this)
                .setTitle(R.string.arm_title)
                .setMessage(getString(R.string.arm_summary_secret, dns, tier, armAdbLine()))
                .setPositiveButton(R.string.button_arm) { _, _ ->
                    people.proveOwnerThen(getString(R.string.arm_title)) {
                        arm()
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
            .setPositiveButton(R.string.button_arm) { _, _ -> arm() }
            .setNegativeButton(R.string.cancel, null)
            .create()
        showWithKeyboard(dialog, input)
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

    private fun arm() {
        showCheck(getString(R.string.arm_working), R.color.text_muted, opens = false)
        background({
            try {
                core.arm()
            } catch (e: RuntimeException) {
                Enforcer.Result.Failed(Enforcer.Reason.UNEXPECTED, e.message ?: e.toString())
            }
        }, markBusy = true) { result ->
            snap = snapshot()
            when (result) {
                Enforcer.Result.Ok -> runSelfCheck()
                is Enforcer.Result.Failed -> AlertDialog.Builder(this)
                    .setMessage(getString(R.string.arm_failed, describe(result)))
                    .setPositiveButton(android.R.string.ok, null)
                    .show()
            }
        }
    }

    companion object {
        private const val REFRESH_MS = 1000L

        /** Read the phone's state every this many refreshes. */
        private const val READ_EVERY = 3

        /** The largest envelope, plus the APK an update carries after it. */
        const val MAX_IMPORT = (1 shl 20) + 1024 + SessionServer.MAX_APK

        /** Opens the confirmation to cancel the countdown, from its notification. */
        const val EXTRA_CONFIRM_CANCEL = "org.quitlock.CONFIRM_CANCEL"

        /** The request code for asking to post notifications. */
        const val NOTIFY_REQUEST = 7
    }
}
