package org.quitlock

import android.Manifest
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.provider.Settings
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowManager
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import dev.t342.tracemark.atMostEvery
import dev.t342.tracemark.logger
import org.quitlock.core.Config
import org.quitlock.core.Lifecycle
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

    private lateinit var state: StateIsland
    private lateinit var countdown: CountdownIsland

    /** Android 13 and later: asks to show countdowns in the notifications. */
    private lateinit var notifyCard: LinearLayout
    private lateinit var people: PeopleViews
    private lateinit var rePairCard: LinearLayout
    private lateinit var stopRePairButton: Button
    private lateinit var update: UpdateIsland
    private lateinit var more: MoreIsland
    private lateinit var computer: ComputerIsland

    private lateinit var snap: HomeSnapshot

    private fun snapshot(): HomeSnapshot {
        val enrolment = enforcer.store.load()
        val lifecycle = enforcer.lifecycle
        val armed = lifecycle == Lifecycle.ARMED
        return HomeSnapshot(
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
            onDnsFallback = enforcer.onDnsFallback,
            upkeepError = enforcer.store.upkeepError,
            problems = enforcer.lastProblems,
            suspended = if (armed) enforcer.apps.suspendedApps().size else 0,
            pending = if (armed) core.engine.current() else null,
            group = Circle.get(this).state,
            updateReminder = UpdateNotice.due(this, lifecycle),
            installedAtMs = UpdateNotice.installedAtMs(this),
            readAt = SystemClock.elapsedRealtime(),
        )
    }

    private var ticking = false

    /** A change whose delay passed but which could not be applied: the last attempt's error. */
    private var dueProblem: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // A main screen that keeps crashing must not stand between the
        // user and the ways out: open recovery instead.
        if (Crashes.mainScreenLooping(this)) {
            toRescue()
            return
        }
        orRescue {
            build()
            confirmCancelIfAsked(intent)
        }
    }

    /** Does [work]; if it fails, recovery takes over. */
    private fun orRescue(work: () -> Unit) {
        try {
            work()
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
            devPill = pill(getString(R.string.dev_pill), Tone.LOOSENING)
            header.addView(devPill, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginEnd = dp(8) })
        }
        header.addView(iconButton(R.drawable.ic_settings, R.string.settings_title, R.color.island) { startActivity(Intent(this, SettingsActivity::class.java)) })

        // The state: always at the top, and never hidden.
        state = StateIsland(this, column, ::confirmArm)
        countdown = CountdownIsland(this, column, ::confirmCancel)

        // Countdowns in the notifications: asked once, and again from Settings.
        notifyCard = card(column)
        notifyCard.addView(sectionTitle(R.string.notify_ask_title))
        notifyCard.addView(text(getString(R.string.notify_ask_detail), 14f, R.color.ink_soft))
        button(notifyCard, R.string.notify_ask_allow, Style.RAISED) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), NOTIFY_REQUEST)
            }
        }
        button(notifyCard, R.string.notify_ask_later, Style.RAISED) {
            prefs.countdownAsked = true
            render()
        }

        // A change waiting for approval, and how to approve it.
        people = PeopleViews(this, column, withWaiting = true, withPeople = false)

        val (waiting, waitingBody) = bandedCard(column, R.drawable.ic_hourglass, getString(R.string.re_pair_waiting_title))
        rePairCard = waiting
        waitingBody.addView(text(getString(R.string.re_pair_waiting), 16f, R.color.ink_soft))
        stopRePairButton = button(waitingBody, R.string.button_stop_re_pair, Style.RAISED) {
            background({ core.processor.cancelRePair() }, markBusy = true) {}
        }

        update = UpdateIsland(this, column)
        more = MoreIsland(this, column)
        computer = ComputerIsland(this, column, ::toggleDebugging, ::pickBundle, ::allowWifi)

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
        if (requestCode == WIFI_REQUEST || requestCode == WIFI_AGAIN_REQUEST) {
            val allowed = WifiListener.allowed(this)
            trace.info("local network permission answered", "allowed" to allowed)
            Links.get(this).wifi.lookSoon()
            // Android stops showing its dialog after a few refusals; its settings still offer it.
            if (requestCode == WIFI_AGAIN_REQUEST && !allowed && !shouldShowRequestPermissionRationale(WifiListener.PERMISSION)) openAppSettings()
            return
        }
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
        // Armed or released from another screen: what was read before that is
        // wrong, and must not show until the worker has read it again.
        orRescue { if (enforcer.lifecycle != snap.lifecycle) snap = snapshot() }
        if (rescued) return
        // The app was started again with the CLI's accessory still plugged in.
        onWorker { Links.get(this).accessory(null) }
        Circle.get(this).opened()
        refresh.run()
        runSelfCheck()
    }

    override fun onPause() {
        main.removeCallbacks(refresh)
        if (!rescued) countdown.wasCancelled = false
        super.onPause()
    }

    private fun render() {
        if (!rescued) orRescue(::renderNow)
    }

    private fun renderNow() {
        val s = snap
        state.render(s, busy, dueProblem)
        countdown.render(s, busy)
        notifyCard.shown(s.lifecycle == Lifecycle.ARMED && !Countdowns.allowed(this) && !prefs.countdownAsked)
        people.render(s.lifecycle, busy)
        rePairCard.shown(s.enrolment.awaitingReEnrolment && s.lifecycle != Lifecycle.NOT_OWNER)
        stopRePairButton.usable(!busy)
        update.render(s)
        more.render(s, people.wantsFirstPartner)
        val window = DebugWindow.peek()?.remainingMs
        val connected = Links.peek()?.connected == true
        val wifi = Links.peek()?.wifi?.state ?: WifiListener.State.Off
        computer.render(s, busy, window, connected, wifi)
        // Android 17 and later, the first time QuitLock is open with Wi-Fi on.
        if (wifi == WifiListener.State.NotAllowed && !prefs.wifiAsked && hasWindowFocus()) {
            prefs.wifiAsked = true
            requestPermissions(arrayOf(WifiListener.PERMISSION), WIFI_REQUEST)
        }
        // Keep the screen on while the computer works, if Settings says so.
        if ((window != null || connected) && prefs.keepScreenOn) {
            this.window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        } else {
            this.window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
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
        question(getString(R.string.cancel_pending_title), getString(R.string.cancel_pending_message), R.string.button_cancel_pending, Style.CANCEL, R.string.keep) {
            background({ core.processor.cancelPending() }, markBusy = true) { countdown.wasCancelled = true }
        }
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

    /** Ask again for Android's permission to use the local network. */
    private fun allowWifi() = requestPermissions(arrayOf(WifiListener.PERMISSION), WIFI_AGAIN_REQUEST)

    private fun openAppSettings() {
        val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null))
        if (!startForResult(intent) { _, _ -> Links.get(this).wifi.lookSoon() }) message(getString(R.string.settings_notification_missing))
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
        if (Battery.exempt(this)) showArm() else askBatteryExemption(::showArm)
    }

    private fun askBatteryExemption(then: () -> Unit) {
        // Whatever the user chose: the self-check reports a refusal.
        if (!startForResult(Battery.request(this)) { _, _ -> then() }) then()
    }

    private fun showArm() = startActivity(Intent(this, ArmActivity::class.java))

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

        /** The same for the local network: asked by itself once, then from its button. */
        private const val WIFI_REQUEST = 8
        private const val WIFI_AGAIN_REQUEST = 9
    }
}
