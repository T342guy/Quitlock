package org.quitlock

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.res.ColorStateList
import android.content.res.Configuration
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.LayerDrawable
import android.graphics.drawable.RippleDrawable
import android.graphics.drawable.StateListDrawable
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import dev.t342.tracemark.logger
import org.quitlock.core.BundleResult
import org.quitlock.core.DelayTier
import org.quitlock.core.ResultCode
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.RejectedExecutionException

/**
 * The developer log for screens (docs/src/dev/debugging.md): which screen
 * opened, which button was tapped, what the user was told, and work that
 * failed. Button labels and messages only: never what was typed.
 */
private val trace = logger("Screens")

/**
 * What every QuitLock screen shares: the look (built in code on the
 * platform's views, so the app needs no UI library; the design system's
 * colours from res/values(-night)/colors.xml, its larger parts in Look.kt),
 * the theme setting, one worker thread for slow work, and results from
 * other activities.
 */
abstract class QuitLockActivity : Activity() {
    internal val core: Core by lazy { Core.get(this) }
    internal val prefs: Prefs by lazy { Prefs(this) }
    private val worker: ExecutorService = Executors.newSingleThreadExecutor()
    internal val main = Handler(Looper.getMainLooper())
    private var themeShown: Prefs.Theme? = null

    /** The app icon chosen, whose logo the screen shows. */
    private val iconShown by lazy { AppIcon.current(this) }

    /** This screen was shown before, and Android or a new theme built it again. */
    private var rebuilt = false

    /** True while work started with [background] runs; screens disable buttons that would start more. */
    internal var busy = false
        set(value) {
            if (field == value) return
            field = value
            if (!isDestroyed) busyChanged()
        }

    /** [busy] changed. */
    internal open fun busyChanged() {}

    /**
     * After any [background] work has reported back, on the main thread. It
     * must not start [background] work itself, or it runs again when that
     * finishes, without end.
     */
    internal open fun afterWork() {}

    private companion object {
        const val STATE_AWAITING = "quitlock.awaiting_result"
    }

    // --- Theme --------------------------------------------------------------

    override fun attachBaseContext(base: Context) {
        super.attachBaseContext(base)
        val night = Prefs(base).theme.nightMode ?: return
        applyOverrideConfiguration(
            Configuration().apply {
                uiMode = (base.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK.inv()) or night
            }
        )
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        trace.debug("screen opened", "screen" to javaClass.simpleName, "action" to intent?.action, "restored" to (savedInstanceState != null))
        themeShown = prefs.theme
        rebuilt = savedInstanceState != null
        shownSystem = systemLook(resources.configuration)
        // Android closed this screen while another app's screen (the screen
        // lock, the file picker, the battery dialog) was open over it, so the
        // step waiting for its answer is gone.
        if (savedInstanceState?.getBoolean(STATE_AWAITING) == true) {
            trace.warn("screen was closed by Android while waiting for another screen's answer", "screen" to javaClass.simpleName)
            main.post { message(getString(R.string.step_interrupted)) }
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean(STATE_AWAITING, results.isNotEmpty())
    }

    // --- Rebuilding for a new look ------------------------------------------
    //
    // A change of dark mode or language would normally make Android rebuild
    // the screen, which loses whatever step is waiting for another screen's
    // answer. The manifest takes those changes here instead, and the screen is
    // rebuilt only when nothing is waiting: at once, or the next time it is
    // shown with nothing waiting.

    private var shownSystem: Any? = null
    private var rebuildWanted = false
    private var answeredThisTime = false

    /** What of the system's configuration shows on screen: dark mode (unless overridden in Settings) and language. */
    private fun systemLook(config: Configuration): Any = listOf(
        if (prefs.theme.nightMode == null) config.uiMode and Configuration.UI_MODE_NIGHT_MASK else null,
        config.locales.toLanguageTags(),
        config.layoutDirection,
    )

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        val look = systemLook(newConfig)
        if (look == shownSystem) return
        if (canRebuild()) recreate() else rebuildWanted = true
    }

    /** Closes Android's dialog for the screen lock, while one is open over this screen ([ScreenLock]). */
    internal var screenLockDialog: android.os.CancellationSignal? = null

    private fun canRebuild() = results.isEmpty() && !busy && !answeredThisTime && screenLockDialog == null

    /** Between onStart and onStop: a panel opened later would wait here for whoever opens QuitLock next. */
    internal var onScreen = false
        private set

    override fun onStart() {
        super.onStart()
        onScreen = true
        tellWifi { screenShown() }
    }

    /** Over Wi-Fi the phone listens only while QuitLock is open. That must never stop a screen from opening. */
    private inline fun tellWifi(what: WifiListener.() -> Unit) {
        try {
            Links.get(this).wifi.what()
        } catch (e: RuntimeException) {
            trace.error("could not tell the Wi-Fi link about a screen", "then" to "a cable still works", cause = e)
        }
    }

    override fun onResume() {
        super.onResume()
        trace.debug("screen shown", "screen" to javaClass.simpleName)
        // The theme or the icon was changed in Settings while this screen was behind it.
        if (themeShown != prefs.theme || iconShown != AppIcon.current(this)) rebuildWanted = true
        if (rebuildWanted && canRebuild()) recreate()
    }

    override fun onPause() {
        answeredThisTime = false
        super.onPause()
    }

    /** The phone PIN or password panel showing, if one is ([SecretPad]). */
    internal var openSecret: android.app.Dialog? = null

    override fun onStop() {
        onScreen = false
        // Leaving the screen closes it and forgets what was typed: turning on
        // another keyboard, for one, means leaving for Settings.
        openSecret?.dismiss()
        tellWifi { screenHidden() }
        super.onStop()
    }

    override fun onDestroy() {
        trace.debug("screen closed", "screen" to javaClass.simpleName, "finishing" to isFinishing)
        screenLockDialog?.cancel()
        worker.shutdown()
        main.removeCallbacksAndMessages(null)
        super.onDestroy()
    }

    // --- Building blocks ------------------------------------------------

    internal fun dp(value: Int) = (value * resources.displayMetrics.density).toInt()

    internal fun text(value: String, size: Float, color: Int, bold: Boolean = false) = TextView(this).apply {
        text = value
        textSize = size
        setTextColor(getColor(color))
        typeface = if (bold) Fonts.bold(this@QuitLockActivity) else Fonts.regular(this@QuitLockActivity)
        setLineSpacing(0f, 1.18f)
    }

    /** A title, a state or a number, in the heavy mono face. */
    internal fun display(value: String, size: Float, color: Int = R.color.ink) = text(value, size, color).apply {
        typeface = Fonts.display(this@QuitLockActivity)
        letterSpacing = -0.035f
        setLineSpacing(0f, 1f)
    }

    internal fun sectionTitle(label: Int) = sectionTitle(getString(label))

    /** An island's title, in sentence case like every other word. */
    internal fun sectionTitle(label: String) =
        text(label, 17f, R.color.ink, bold = true).apply {
            setPadding(0, 0, 0, dp(2))
            isAccessibilityHeading = true
        }

    internal fun rounded(fill: Int, radius: Int, stroke: Int? = null, strokeWidth: Int = 1) = GradientDrawable().apply {
        cornerRadius = dp(radius).toFloat()
        setColor(getColor(fill))
        if (stroke != null) setStroke(dp(strokeWidth), getColor(stroke))
    }

    /** An island: a rounded area on the ground, with no outline or shadow. */
    internal fun card(parent: LinearLayout) = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(dp(20), dp(18), dp(20), dp(20))
        background = rounded(R.color.island, 24)
        parent.addView(this, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })
    }

    /**
     * A row that opens another screen: [label], a value on the right (set
     * through the returned view), and a chevron. [beta] marks a feature still
     * being worked on. Returns the row and its value.
     */
    internal fun navRow(parent: LinearLayout, label: Int, beta: Boolean = false, onClick: () -> Unit): Pair<LinearLayout, TextView> {
        val value = text("", 14f, R.color.ink_muted)
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(52)
            setPadding(dp(12), dp(6), dp(8), dp(6))
            tappable(14, onClick = onClick)
            addView(
                text(getString(label), 16f, R.color.ink).apply { typeface = Fonts.semibold(this@QuitLockActivity) },
                LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f),
            )
            if (beta) addView(betaTag())
            addView(value, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = dp(8) })
            addView(icon(R.drawable.ic_chevron, R.color.ink_muted, 20).apply { (layoutParams as LinearLayout.LayoutParams).marginStart = dp(8) })
        }
        parent.addView(row, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        return row to value
    }

    /** An island for [navRow]s, which bring their own space around their words. */
    internal fun navCard(parent: LinearLayout) = card(parent).apply { setPadding(dp(8), dp(6), dp(8), dp(6)) }

    /** Make a view a row to tap: it ripples in a rounded shape, on [fill] if given, and shows when a keyboard is on it. */
    internal fun View.tappable(radius: Int, fill: Int? = null, onClick: () -> Unit) {
        background = RippleDrawable(ColorStateList.valueOf(getColor(R.color.ripple)), fill?.let { rounded(it, radius) }, rounded(R.color.island, radius))
        foreground = focusRing(radius)
        isClickable = true
        isFocusable = true
        setOnClickListener { onClick() }
    }

    /** The outline of what a keyboard or a switch is on; nothing otherwise. */
    private fun focusRing(radius: Int): StateListDrawable {
        fun line(color: Int, radius: Int) = GradientDrawable().apply {
            cornerRadius = dp(radius).toFloat()
            setStroke(dp(2), getColor(color))
        }
        // A gap inside the line, so it also shows on a button of its own colour.
        val ring = LayerDrawable(arrayOf(line(R.color.focus, radius), line(R.color.island, radius - 2))).apply {
            setLayerInset(1, dp(2), dp(2), dp(2), dp(2))
        }
        return StateListDrawable().apply { addState(intArrayOf(android.R.attr.state_focused), ring) }
    }

    /** A small tag, such as "Dev", in the soft colours of [tone]. */
    internal fun pill(label: String, tone: Tone) = this.label(label, tone.onSoft).apply {
        setPadding(dp(8), dp(3), dp(8), dp(3))
        background = rounded(tone.soft, 8)
    }

    /** "Beta", beside the name of a feature that is still being worked on (docs/src/guide/group.md). */
    internal fun betaTag() = pill(getString(R.string.tag_beta), Tone.HELD)

    /** What a button is for, which decides how it looks. */
    internal enum class Style {
        /** The main step; at most one on a screen. */
        HELD,

        /** Everything else. */
        RAISED,

        /** Stops a countdown or drops a change: the strongest contrast there is, so it is never hard to find. */
        CANCEL,

        /** Starts something that lowers protection. */
        LOOSENING,

        /** A way out that lowers no protection, such as leaving a group: words alone. */
        PLAIN,
    }

    internal fun button(parent: LinearLayout, label: Int, style: Style, onClick: () -> Unit) =
        button(parent, getString(label), style, onClick)

    /** A button 52 dp high, or more if its words need two lines. */
    internal fun button(parent: LinearLayout, label: String, style: Style, onClick: () -> Unit) = Button(this).apply {
        text = label
        isAllCaps = false
        textSize = 16f
        typeface = Fonts.bold(this@QuitLockActivity)
        stateListAnimator = Motion.press(this)
        minHeight = dp(52)
        foreground = focusRing(16)
        restyle(style)
        setOnClickListener {
            trace.debug("button tapped", "screen" to this@QuitLockActivity.javaClass.simpleName, "button" to label)
            onClick()
        }
        parent.addView(this, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(12) })
    }

    /** Give a [button] another [Style], such as filled while it is the next step. */
    internal fun Button.restyle(style: Style) {
        val (fill, words) = when (style) {
            Style.HELD -> R.color.held to R.color.on_held
            Style.RAISED -> R.color.raised to R.color.ink
            Style.CANCEL -> R.color.ink to R.color.on_ink
            Style.LOOSENING -> R.color.loosening_soft to R.color.on_loosening_soft
            Style.PLAIN -> null to R.color.loosening_text
        }
        setTextColor(getColor(words))
        background = RippleDrawable(ColorStateList.valueOf(getColor(R.color.ripple)), fill?.let { rounded(it, 16) }, rounded(R.color.island, 16))
    }

    /**
     * A button with only a line icon (res/drawable/ic_*.xml); [description] is
     * what TalkBack says. [fill] is the island it is, in a screen's header.
     */
    internal fun iconButton(drawable: Int, description: Int, fill: Int? = null, onClick: () -> Unit) = FrameLayout(this).apply {
        addView(icon(drawable, R.color.ink, 24), FrameLayout.LayoutParams(dp(24), dp(24), Gravity.CENTER))
        contentDescription = getString(description)
        minimumWidth = dp(48)
        minimumHeight = dp(48)
        background = RippleDrawable(ColorStateList.valueOf(getColor(R.color.ripple)), fill?.let { rounded(it, 16) }, rounded(R.color.island, 16))
        foreground = focusRing(16)
        stateListAnimator = Motion.press(this)
        isClickable = true
        isFocusable = true
        setOnClickListener {
            trace.debug("button tapped", "screen" to this@QuitLockActivity.javaClass.simpleName, "button" to getString(description))
            onClick()
        }
    }

    internal fun factRow(label: String, value: String) = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        setPadding(0, dp(4), 0, dp(4))
        addView(text(label, 14f, R.color.ink_muted), LinearLayout.LayoutParams(dp(110), WRAP_CONTENT))
        addView(text(value, 14f, R.color.ink).apply { setTextIsSelectable(true) }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
    }

    /** Give a field the look of one: a well with an edge, which stands out while it is typed in. */
    internal fun android.widget.EditText.asField() {
        textSize = 16f
        typeface = Fonts.regular(this@QuitLockActivity)
        setTextColor(getColor(R.color.ink))
        setHintTextColor(getColor(R.color.ink_muted))
        minHeight = dp(48)
        background = StateListDrawable().apply {
            addState(intArrayOf(android.R.attr.state_focused), rounded(R.color.well, 14, R.color.focus, 2))
            addState(intArrayOf(), rounded(R.color.well, 14, R.color.edge))
        }
        setPadding(dp(14), dp(10), dp(14), dp(10))
    }

    /**
     * Opens the phone's keyboard for [field] in [window], just shown. Asked
     * for at once, showSoftInput is ignored: the window gets focus only
     * later. From API 30 the window's insets controller opens it, and applies
     * the request once the window gains control of the keyboard; on API 29,
     * where that controller is missing, showSoftInput with the window's
     * "always visible" mode, which works there (platform facts, item 28).
     */
    internal fun openKeyboard(window: android.view.Window?, field: android.widget.EditText) {
        field.requestFocus()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            window?.insetsController?.show(android.view.WindowInsets.Type.ime())
        } else {
            getSystemService(android.view.inputmethod.InputMethodManager::class.java).showSoftInput(field, 0)
        }
        trace.debug("keyboard asked for", "api" to Build.VERSION.SDK_INT)
    }

    internal fun View.shown(visible: Boolean) {
        visibility = if (visible) View.VISIBLE else View.GONE
    }

    /** A button that cannot be pressed yet fades, but its words stay readable. */
    internal fun Button.usable(enabled: Boolean) {
        isEnabled = enabled
        alpha = if (enabled) 1f else 0.6f
    }

    /** The screen's header row: on screens other than the main one, a back arrow before the title. */
    internal lateinit var header: LinearLayout

    /**
     * Lay out a screen: a scrolling column with [title] at the top, kept clear
     * of the system bars. Returns the column to fill.
     */
    internal fun screen(title: String, back: Boolean): LinearLayout {
        val column = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        column.addView(headerRow(title, back))
        val scroll = ScrollView(this).apply {
            isFillViewport = true
            addView(column)
        }
        setContentView(scroll)
        keepClear(scroll, column)
        // Not again when Android rebuilds a screen someone was already reading.
        if (!rebuilt) Motion.rise(column)
        return column
    }

    /**
     * Lay out a screen whose [middle] fills the room between the title and a
     * bar at the bottom, which stays in place while the middle scrolls.
     * Returns the bar, an island, hidden until there is something in it.
     */
    internal fun framed(title: String, middle: View): LinearLayout {
        val column = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        column.addView(headerRow(title, back = true))
        column.addView(middle, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
        val bar = card(column).apply {
            setPadding(dp(20), dp(12), dp(12), dp(12))
            (layoutParams as LinearLayout.LayoutParams).setMargins(0, dp(8), 0, 0)
            shown(false)
        }
        setContentView(column)
        keepClear(column, column)
        return bar
    }

    /** The row at the top of a screen: a back arrow or the logo, and the title. */
    private fun headerRow(title: String, back: Boolean): LinearLayout {
        header = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(52)
            setPadding(0, 0, 0, dp(8))
        }
        if (back) header.addView(iconButton(R.drawable.ic_back, R.string.back, R.color.island, ::finish))
        // The main screen opens with the logo.
        if (!back) header.addView(ImageView(this).apply {
            setImageResource(iconShown.logo)
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }, LinearLayout.LayoutParams(dp(34), dp(34)).apply { marginStart = dp(6) })
        header.addView(
            display(title, if (back) 24f else 18f).apply {
                setPadding(dp(if (back) 12 else 8), 0, dp(4), 0)
                isAccessibilityHeading = true
            },
            LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f),
        )
        return header
    }

    /**
     * Put [root] on the ground, and keep what is in its [column] clear of the
     * status and navigation bars, also where Android draws the app under them
     * (API 35 and later), with the screen's own margins.
     */
    private fun keepClear(root: View, column: LinearLayout) {
        root.setBackgroundColor(getColor(R.color.ground))
        column.setPadding(dp(12), dp(12), dp(12), dp(12))
        root.setOnApplyWindowInsetsListener { view, insets ->
            @Suppress("DEPRECATION")
            val bars = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                insets.getInsets(android.view.WindowInsets.Type.systemBars() or android.view.WindowInsets.Type.displayCutout())
            } else {
                android.graphics.Insets.of(insets.systemWindowInsetLeft, insets.systemWindowInsetTop, insets.systemWindowInsetRight, insets.systemWindowInsetBottom)
            }
            column.setPadding(dp(12) + bars.left, dp(12) + bars.top, dp(12) + bars.right, dp(12) + bars.bottom)
            // The screen ends where the keyboard starts. A ScrollView
            // does not count padding when it brings the field in use into
            // view, so room below the column would leave it hidden.
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                val keyboard = insets.getInsets(android.view.WindowInsets.Type.ime()).bottom
                val params = view.layoutParams as ViewGroup.MarginLayoutParams
                if (params.bottomMargin != keyboard) {
                    params.bottomMargin = keyboard
                    view.layoutParams = params
                }
            }
            insets
        }
    }

    // --- Work off the main thread -------------------------------------------

    /**
     * Run [action] on the worker, then [after] with its result on the main
     * thread, unless the screen has gone. An exception is shown as a message
     * instead. With [markBusy], the screen is [busy] meanwhile.
     */
    internal fun <T> background(action: () -> T, markBusy: Boolean = false, after: (T) -> Unit) {
        if (markBusy) busy = true
        val posted = onWorker {
            val result: Result<T> = try {
                Result.success(action())
            } catch (e: Exception) {
                trace.error("work started from a screen failed", "screen" to javaClass.simpleName, cause = e)
                Result.failure(e)
            }
            main.post {
                if (markBusy) busy = false
                if (isDestroyed) return@post
                result.fold(after) { failed(it) }
                afterWork()
            }
        }
        if (!posted) trace.debug("work not started: the screen has closed", "screen" to javaClass.simpleName)
        if (!posted && markBusy) busy = false
    }

    /** Queue [work] on the worker. False if the screen has closed and the worker is gone. */
    internal fun onWorker(work: () -> Unit): Boolean = try {
        worker.execute(work)
        true
    } catch (e: RejectedExecutionException) {
        false
    }

    internal open fun failed(e: Throwable) {
        message(getString(R.string.error_unexpected, e.message ?: e.javaClass.simpleName))
    }

    internal fun message(text: String) {
        trace.info("message shown", "screen" to javaClass.simpleName, "text" to text)
        if (isDestroyed) return
        Sheet(this).words(text).run {
            button(android.R.string.ok, Style.RAISED)
            show()
        }
    }

    // --- Other activities -----------------------------------------------

    private val results = HashMap<Int, (Int, Intent?) -> Unit>()
    private var nextRequest = 1

    /**
     * Start [intent] for a result, which goes to [then]. False if no app
     * handles it. (The platform API, to avoid an AndroidX dependency.)
     */
    internal fun startForResult(intent: Intent, then: (resultCode: Int, data: Intent?) -> Unit): Boolean {
        val code = nextRequest++
        results[code] = then
        return try {
            @Suppress("DEPRECATION")
            startActivityForResult(intent, code)
            true
        } catch (e: ActivityNotFoundException) {
            trace.warn("no app on the phone handles this", "screen" to javaClass.simpleName, "action" to intent.action)
            results.remove(code)
            false
        }
    }

    @Deprecated("Deprecated in the platform, used to avoid an AndroidX dependency")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        @Suppress("DEPRECATION")
        super.onActivityResult(requestCode, resultCode, data)
        // What the answer starts (a dialog, slow work) must not be rebuilt
        // away; the screen is rebuilt the next time it is shown instead.
        answeredThisTime = true
        trace.debug("answer from another screen", "screen" to javaClass.simpleName, "result" to resultCode, "expected" to results.containsKey(requestCode))
        results.remove(requestCode)?.invoke(resultCode, data)
    }

    // --- Words --------------------------------------------------------------

    /** "2 d 3 h", "23 h 59 min", "4 min 10 s": two units, rounded up so it never shows zero early. */
    internal fun duration(ms: Long): String {
        val seconds = (ms + 999) / 1000
        val d = seconds / 86_400
        val h = seconds % 86_400 / 3600
        val m = seconds % 3600 / 60
        val s = seconds % 60
        return when {
            d > 0 -> if (h > 0) getString(R.string.duration_d_h, d, h) else getString(R.string.duration_d, d)
            h > 0 -> if (m > 0) getString(R.string.duration_h_min, h, m) else getString(R.string.duration_h, h)
            m > 0 -> if (s > 0) getString(R.string.duration_min_s, m, s) else getString(R.string.duration_min, m)
            else -> getString(R.string.duration_s, s)
        }
    }

    internal fun tierName(tier: DelayTier) = getString(
        when (tier) {
            DelayTier.SHORT -> R.string.tier_short
            DelayTier.MEDIUM -> R.string.tier_medium
            DelayTier.LONG -> R.string.tier_long
            DelayTier.VERY_LONG -> R.string.tier_very_long
        }
    )

    /** "24 hours": a delay in words, for sentences. */
    internal fun hours(tier: DelayTier): String {
        val hours = (tier.millis / 3_600_000).toInt()
        return resources.getQuantityString(R.plurals.hours, hours, hours)
    }

    /** "long · 24 hours". */
    internal fun tierText(tier: DelayTier) = tierName(tier) + " · " + hours(tier)

    /** Why a bundle or change was refused, in plain words. */
    internal fun why(code: ResultCode): String = getString(
        when (code) {
            ResultCode.OK -> R.string.bundle_applied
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
    )

    /** A wire result code from the event log, in plain words; the code itself if this version does not know it. */
    internal fun why(wire: String): String = ResultCode.fromWire(wire)?.let(::why) ?: wire

    /** Why a policy action failed, in plain words. */
    internal fun describe(failure: Enforcer.Result.Failed): String = when (failure.reason) {
        Enforcer.Reason.DNS_NOT_SERVING -> getString(R.string.dns_error_not_serving)
        Enforcer.Reason.DNS_SETTING_FAILED -> getString(R.string.dns_error_setting) + (failure.detail?.let { " ($it)" } ?: "")
        Enforcer.Reason.DNS_INVALID_HOST -> getString(R.string.dns_error_invalid)
        Enforcer.Reason.NO_BROWSER -> getString(
            R.string.error_no_browser,
            org.quitlock.core.Browsers.managed(BuildConfig.TRUST_CANDIDATE_BROWSERS)
                .mapNotNull { org.quitlock.core.Browsers.of(it)?.name }.sorted().joinToString(),
        )
        Enforcer.Reason.NOT_OWNER -> getString(R.string.error_not_owner)
        Enforcer.Reason.ALREADY_ARMED -> getString(R.string.error_already_armed)
        Enforcer.Reason.NOT_ENROLLED -> getString(R.string.error_not_enrolled)
        Enforcer.Reason.ARMED -> getString(R.string.error_armed)
        Enforcer.Reason.UNEXPECTED -> getString(R.string.error_unexpected, failure.detail.orEmpty())
    }

    /** The system's uninstall prompt for QuitLock; only once teardown has given up device owner. */
    internal fun offerUninstall() {
        if (core.enforcer.isDeviceOwner) return
        try {
            startActivity(Intent(Intent.ACTION_DELETE, android.net.Uri.fromParts("package", packageName, null)))
        } catch (e: ActivityNotFoundException) {
            message(getString(R.string.uninstall_by_hand))
        }
    }

    internal fun describe(result: BundleResult): String {
        if (result.code == ResultCode.OK) {
            return getString(
                when {
                    result.waiting -> R.string.bundle_waiting
                    result.delayed -> R.string.bundle_delayed
                    else -> R.string.bundle_applied
                }
            )
        }
        return getString(R.string.bundle_rejected, why(result.code))
    }
}
