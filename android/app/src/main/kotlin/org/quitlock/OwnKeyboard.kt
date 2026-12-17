package org.quitlock

import android.app.Activity
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import org.quitlock.core.SecretKind
import org.quitlock.core.SecretRules

/**
 * QuitLock's own keypad (a PIN) and keyboard (a password), for when a
 * keyboard someone downloaded is turned on ([Keyboards]): no keyboard app
 * sees what is typed. Its well and keys are hidden from accessibility, ignore
 * touches while another app draws over them, and never buzz. [SecretPad]
 * shows it in its panel; [changed] runs after every key.
 */
internal class OwnKeyboard(private val activity: Activity, private val kind: SecretKind, private val changed: () -> Unit) {
    private val typed = StringBuilder()
    private var shifted = false
    private var symbols = false

    private fun dp(value: Int) = (value * activity.resources.displayMetrics.density).toInt()
    private fun color(id: Int) = activity.getColor(id)

    /** A well with a dot for each character typed. */
    val display = TextView(activity).apply {
        textSize = 16f
        gravity = Gravity.CENTER
        setTextColor(color(R.color.text))
        letterSpacing = 0.6f
        minHeight = dp(56)
        background = GradientDrawable().apply {
            cornerRadius = dp(10).toFloat()
            setColor(color(R.color.sunken))
            setStroke(dp(1), color(R.color.outline))
        }
        silence()
    }

    /** The keys, full width. */
    val keys = LinearLayout(activity).apply {
        orientation = LinearLayout.VERTICAL
        silence()
    }

    /** What has been typed. */
    val value: String get() = typed.toString()

    init {
        layout()
        refresh()
    }

    /** Forget what was typed. */
    fun clear() {
        typed.setLength(0)
        refresh()
    }

    private fun refresh() {
        display.text = if (typed.isEmpty()) " " else "●".repeat(typed.length)
    }

    private fun type(c: Char) {
        val max = if (kind == SecretKind.PIN) SecretRules.PIN_MAX else SecretRules.PASSWORD_MAX
        if (typed.length < max) typed.append(c)
    }

    private fun backspace() {
        if (typed.isNotEmpty()) typed.setLength(typed.length - 1)
    }

    /** A key's shape: round on the keypad, a rounded square on the keyboard. */
    private fun keyShape(fill: Int) = GradientDrawable().apply {
        if (kind == SecretKind.PIN) shape = GradientDrawable.OVAL else cornerRadius = dp(6).toFloat()
        setColor(fill)
    }

    /** A key's ground, or none with [fill] null; it ripples in its own shape when pressed. */
    private fun keyBackground(fill: Int?) = RippleDrawable(
        ColorStateList.valueOf(color(R.color.ripple)),
        fill?.let { keyShape(color(it)) },
        keyShape(Color.WHITE),
    )

    /** Make [view] a key: no touches through an overlay, nothing for accessibility, no buzz. */
    private fun asKey(view: View, onPress: () -> Unit) = view.apply {
        filterTouchesWhenObscured = true
        silence()
        isHapticFeedbackEnabled = false
        setOnClickListener {
            onPress()
            refresh()
            changed()
        }
    }

    /** Put a key in [row]: a 64 dp circle centred in its place on the keypad, or filling it on the keyboard. */
    private fun place(row: LinearLayout, view: View, weight: Float) {
        if (kind == SecretKind.PIN) {
            val place = FrameLayout(activity).apply { silence() }
            place.addView(view, FrameLayout.LayoutParams(dp(64), dp(64), Gravity.CENTER))
            row.addView(place, LinearLayout.LayoutParams(0, WRAP_CONTENT, weight).apply { setMargins(0, dp(6), 0, dp(6)) })
        } else {
            row.addView(view, LinearLayout.LayoutParams(0, WRAP_CONTENT, weight).apply { setMargins(dp(2), dp(3), dp(2), dp(3)) })
        }
    }

    private fun key(row: LinearLayout, label: String, weight: Float = 1f, onPress: () -> Unit) {
        val button = Button(activity).apply {
            text = label
            isAllCaps = false
            textSize = if (kind == SecretKind.PIN) 26f else 18f
            typeface = Fonts.semibold(activity)
            setTextColor(color(R.color.text))
            stateListAnimator = null
            minWidth = 0
            minimumWidth = 0
            minHeight = dp(if (kind == SecretKind.PIN) 64 else 48)
            setPadding(0, 0, 0, 0)
            background = keyBackground(R.color.sunken)
        }
        place(row, asKey(button, onPress), weight)
    }

    /** The delete key: its icon on no ground on the keypad, as on the phone's own. */
    private fun deleteKey(row: LinearLayout, weight: Float) {
        val button = ImageButton(activity).apply {
            setImageDrawable(activity.getDrawable(R.drawable.ic_backspace)?.mutate()?.apply { setTint(color(R.color.text)) })
            scaleType = ImageView.ScaleType.CENTER
            minimumHeight = dp(48)
            background = keyBackground(if (kind == SecretKind.PIN) null else R.color.sunken)
        }
        place(row, asKey(button) { backspace() }, weight)
    }

    private fun row(): LinearLayout = LinearLayout(activity).apply {
        orientation = LinearLayout.HORIZONTAL
        silence()
        keys.addView(this, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    }

    private fun layout() {
        keys.removeAllViews()
        if (kind == SecretKind.PIN) {
            for (line in listOf("123", "456", "789")) {
                val r = row()
                line.forEach { c -> key(r, c.toString()) { type(c) } }
            }
            val r = row()
            // An empty place, not a key: nothing to press.
            r.addView(View(activity), LinearLayout.LayoutParams(0, dp(1), 1f))
            key(r, "0") { type('0') }
            deleteKey(r, 1f)
            return
        }
        val lines = when {
            symbols -> listOf("1234567890", "@#$%&*-+=/", "()!?:;'\"_~", ".,<>[]{}\\|^`")
            shifted -> listOf("QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM")
            else -> listOf("qwertyuiop", "asdfghjkl", "zxcvbnm")
        }
        for (line in lines) {
            val r = row()
            line.forEach { c -> key(r, c.toString()) { type(c) } }
        }
        val r = row()
        key(r, if (symbols) "abc" else "?123", 1.6f) {
            symbols = !symbols
            layout()
        }
        if (!symbols) {
            key(r, "⇧", 1.2f) {
                shifted = !shifted
                layout()
            }
        }
        key(r, activity.getString(R.string.secret_space), 3f) { type(' ') }
        deleteKey(r, 1.4f)
    }
}
