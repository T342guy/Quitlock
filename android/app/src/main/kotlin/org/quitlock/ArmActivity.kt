package org.quitlock

import android.graphics.drawable.AnimatedVectorDrawable
import android.icu.text.ListFormatter
import android.os.Bundle
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import org.quitlock.core.Config
import org.quitlock.core.Lifecycle
import org.quitlock.core.SecretKind

/**
 * Arm (docs/src/guide/getting-started.md, "Step 7: Arm QuitLock"): what will be
 * enforced, and the confirmation, by typing ARM or with the owner's phone PIN
 * or password, or the screen lock in its place. The padlock is open until
 * arming has succeeded, and closes only then; if arming fails it stays open,
 * and the screen says why.
 */
class ArmActivity : QuitLockActivity() {
    private class Loaded(
        val config: Config,
        val secret: SecretKind?,
        val screenLock: Boolean,
        val partner: Boolean,
        val suspended: List<String>,
    )

    private lateinit var padlock: ImageView
    private lateinit var state: LinearLayout
    private lateinit var problem: LinearLayout
    private lateinit var confirm: Button
    private var word: EditText? = null
    private var loaded: Loaded? = null
    private var armed = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val typed = savedInstanceState?.getString(STATE_TYPED)
        background({
            val enforcer = core.enforcer
            if (enforcer.lifecycle != Lifecycle.UNARMED || !enforcer.canArm) return@background null
            val enrolment = enforcer.store.load()
            // A dev build may arm with nothing enrolled; it then enforces the defaults.
            val config = enrolment.config?.let(Config::parse) ?: Config.DEFAULT
            val suspended = enforcer.apps.choosable(config).filter { it.why != null && it.blockable }.map { it.name }.sorted()
            Loaded(config, enrolment.ownerSecret?.kind, enrolment.ownerScreenLock, enrolment.hasPartner, suspended)
        }) {
            if (it == null) finish() else {
                loaded = it
                build(it, typed)
            }
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString(STATE_TYPED, word?.text?.toString())
    }

    private fun build(shown: Loaded, typed: String?) {
        val column = screen(getString(R.string.arm_heading), back = true)
        padlock = ImageView(this).apply {
            setImageDrawable(getDrawable(R.drawable.logo_open))
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }
        column.addView(padlock, LinearLayout.LayoutParams(dp(PADLOCK), dp(PADLOCK)).apply { gravity = Gravity.CENTER_HORIZONTAL })

        state = card(column)
        val name = display(getString(R.string.state_unarmed), 34f).apply { isAccessibilityHeading = true }
        state.addView(name)
        state.accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        state.addView(text(getString(R.string.arm_intro), 16f, R.color.ink_soft).apply { setPadding(0, dp(8), 0, 0) })

        val list = card(column)
        list.addView(sectionTitle(R.string.arm_enforced))
        val hours = hours(shown.config.delayTier)
        val lines = listOfNotNull(
            getString(R.string.arm_dns, shown.config.dnsHost),
            getString(R.string.arm_settings),
            getString(R.string.arm_browsers),
            getString(if (shown.config.forceSafeSearch) R.string.arm_sites else R.string.arm_sites_no_safesearch),
            suspendedLine(shown.suspended),
            getString(R.string.arm_adb, duration(DebugWindow.LIMIT_MS)).takeIf { TesterMode.releaseLike(this) },
            getString(if (shown.partner) R.string.arm_delay_partner else R.string.arm_delay, hours),
        )
        for (line in lines) list.addView(iconLine(R.drawable.ic_check, line, R.color.ink))
        if (!TesterMode.releaseLike(this)) list.addView(iconLine(R.drawable.ic_alert, getString(R.string.arm_adb_dev), R.color.ink_muted))

        problem = notice(column, Tone.LOOSENING, R.drawable.ic_alert, "").apply { accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_ASSERTIVE }
        problem.shown(false)

        val last = card(column)
        last.addView(text(getString(R.string.arm_warning), 16f, R.color.ink).apply { typeface = Fonts.semibold(this@ArmActivity) })
        if (shown.secret == null) last.addView(wordField(typed), LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(14) })
        else last.addView(text(getString(Approvals.asks(shown.screenLock)), 14f, R.color.ink_muted).apply { setPadding(0, dp(6), 0, 0) })
        confirm = button(last, R.string.button_arm, Style.HELD) { prove(shown) }
        busyChanged()
    }

    /** What typing ARM is for: nobody arms a phone by a stray tap. */
    private fun wordField(typed: String?) = EditText(this).apply {
        asField()
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS
        isSingleLine = true
        hint = getString(R.string.arm_type, getString(R.string.arm_word))
        setText(typed)
        addTextChangedListener(object : TextWatcher {
            override fun afterTextChanged(s: Editable?) = busyChanged()
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) = Unit
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) = Unit
        })
        word = this
    }

    /**
     * The apps arming suspends, every one by name, since getting one back
     * afterwards waits out the delay. Null when there are none.
     */
    private fun suspendedLine(names: List<String>): String? = when (names.size) {
        0 -> null
        1 -> getString(R.string.arm_suspends_one, names[0])
        else -> getString(R.string.arm_suspends_more, ListFormatter.getInstance().format(names))
    }

    override fun busyChanged() {
        if (loaded == null || armed) return
        val typed = word?.let { it.text.toString().trim().uppercase() == getString(R.string.arm_word) } ?: true
        confirm.usable(!busy && typed)
        confirm.setText(if (busy) R.string.arm_working else R.string.button_arm)
    }

    /** The owner's phone PIN or password stands in for typing ARM. */
    private fun prove(shown: Loaded) {
        if (shown.secret == null) arm() else Approvals(this).proveOwner(shown.secret, getString(R.string.arm_heading), shown.screenLock, ::arm)
    }

    private fun arm() {
        problem.shown(false)
        background({
            try {
                core.arm()
            } catch (e: RuntimeException) {
                Enforcer.Result.Failed(Enforcer.Reason.UNEXPECTED, e.message ?: e.toString())
            }
        }, markBusy = true) { result ->
            when (result) {
                Enforcer.Result.Ok -> close()
                is Enforcer.Result.Failed -> {
                    (problem.getChildAt(1) as android.widget.TextView).text = getString(R.string.arm_failed, describe(result))
                    problem.shown(true)
                    problem.requestRectangleOnScreen(android.graphics.Rect(0, 0, problem.width, problem.height))
                }
            }
        }
    }

    /** Armed: the padlock closes, and the main screen takes over. */
    private fun close() {
        armed = true
        confirm.usable(false)
        confirm.setText(R.string.state_armed)
        (state.getChildAt(0) as android.widget.TextView).setText(R.string.state_armed)
        (state.getChildAt(1) as android.widget.TextView).setText(R.string.arm_done)
        // The field is done with, and must not keep its place on the screen.
        word?.isEnabled = false
        // The button is below the padlock, which is often scrolled away by now.
        Motion.toTop(padlock.parent.parent as ScrollView, ::closePadlock)
    }

    private fun closePadlock() {
        if (isDestroyed) return
        if (Motion.on) {
            val closing = getDrawable(R.drawable.logo_closing) as AnimatedVectorDrawable
            padlock.setImageDrawable(closing)
            closing.start()
        } else {
            padlock.setImageDrawable(getDrawable(R.drawable.logo))
        }
        main.postDelayed({ if (!isDestroyed) finish() }, CLOSED_MS)
    }

    private companion object {
        const val STATE_TYPED = "quitlock.typed"
        const val PADLOCK = 200

        /** The padlock's movement, and a moment to see it closed. */
        const val CLOSED_MS = 1600L
    }
}
