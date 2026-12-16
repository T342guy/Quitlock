package org.quitlock

import android.app.Activity
import android.app.AlertDialog
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.view.Gravity
import android.os.Build
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.Button
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import org.quitlock.core.SecretKind
import org.quitlock.core.SecretRules

/**
 * Asks for a PIN or a password on QuitLock's own keypad and keyboard (docs/src/design/authorisation.md,
 * "Phone secrets"). Only to check one: they are set from the person's key on
 * their computer, never here. Never the system input method, so a keyboard
 * app cannot record what is typed. The dialog blocks screenshots and screen
 * recording, ignores touches while another app draws over it, and hides its
 * keys from accessibility services.
 */
class SecretPad(private val activity: Activity) {

    /**
     * Keeps a view's content out of accessibility: it describes itself with
     * no text and sends no events, and as a parent it lets no event from
     * inside it through. Marking views not important for accessibility is
     * not enough on its own: any service may ask to see such views, and
     * uiautomator does (docs/src/dev/platform-facts.md, item 19).
     */
    private object Silent : View.AccessibilityDelegate() {
        override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfo) {
            super.onInitializeAccessibilityNodeInfo(host, info)
            info.text = null
            info.contentDescription = null
            info.hintText = null
            info.className = View::class.java.name
        }

        override fun sendAccessibilityEvent(host: View, eventType: Int) {}
        override fun sendAccessibilityEventUnchecked(host: View, event: AccessibilityEvent) {}
        override fun dispatchPopulateAccessibilityEvent(host: View, event: AccessibilityEvent): Boolean = true
        override fun onPopulateAccessibilityEvent(host: View, event: AccessibilityEvent) {}
        override fun onRequestSendAccessibilityEvent(host: ViewGroup, child: View, event: AccessibilityEvent): Boolean = false
    }

    private fun View.silence() {
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        accessibilityDelegate = Silent
    }

    private fun dp(value: Int) = (value * activity.resources.displayMetrics.density).toInt()
    private fun color(id: Int) = activity.getColor(id)

    private fun rounded(fill: Int, stroke: Int? = null) = GradientDrawable().apply {
        cornerRadius = dp(10).toFloat()
        setColor(color(fill))
        if (stroke != null) setStroke(dp(1), color(stroke))
    }

    /** A key's shape: round on the keypad, a rounded square on the keyboard. */
    private fun keyShape(kind: SecretKind, fill: Int) = GradientDrawable().apply {
        if (kind == SecretKind.PIN) shape = GradientDrawable.OVAL else cornerRadius = dp(6).toFloat()
        setColor(fill)
    }

    /** A key's ground, or none with [fill] null; it ripples in its own shape when pressed. */
    private fun keyBackground(kind: SecretKind, fill: Int?) = RippleDrawable(
        ColorStateList.valueOf(color(R.color.ripple)),
        fill?.let { keyShape(kind, color(it)) },
        keyShape(kind, Color.WHITE),
    )

    /**
     * Ask for an existing secret of [kind]. [onEntered] gets what was typed,
     * on the main thread; nothing is called on Cancel.
     */
    fun ask(title: String, message: String?, kind: SecretKind, onEntered: (String) -> Unit) {
        show(title, message, kind) { onEntered(it) }
    }

    private fun show(title: String, message: String?, kind: SecretKind, done: (String) -> Unit) {
        val typed = StringBuilder()
        var shifted = false
        var symbols = false

        val root = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(8), dp(20), dp(4))
            // Keys and what is typed are not reported to accessibility services.
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
            accessibilityDelegate = Silent
            // From Android 14, only accessibility tools a person relies on may see it at all.
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                setAccessibilityDataSensitive(View.ACCESSIBILITY_DATA_SENSITIVE_YES)
            }
            filterTouchesWhenObscured = true
        }
        val prompt = TextView(activity).apply {
            textSize = 14f
            setTextColor(color(R.color.text_muted))
            text = message.orEmpty()
            visibility = if (message == null) View.GONE else View.VISIBLE
        }
        root.addView(prompt)
        // A well with a dot for each character typed.
        val display = TextView(activity).apply {
            textSize = 16f
            gravity = Gravity.CENTER
            setTextColor(color(R.color.text))
            letterSpacing = 0.6f
            minHeight = dp(56)
            background = rounded(R.color.sunken, R.color.outline)
            silence()
        }
        root.addView(display, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(16) })
        val note = TextView(activity).apply {
            textSize = 13f
            setTextColor(color(R.color.danger))
            visibility = View.GONE
        }
        root.addView(note, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(6) })
        val keys = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            silence()
        }
        root.addView(keys, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(12) })

        fun refresh() {
            display.text = if (typed.isEmpty()) " " else "●".repeat(typed.length)
        }

        val dialog = AlertDialog.Builder(activity)
            .setTitle(title)
            .setView(root)
            .setPositiveButton(android.R.string.ok, null)
            .setNegativeButton(R.string.cancel, null)
            .create()
        dialog.window?.setFlags(WindowManager.LayoutParams.FLAG_SECURE, WindowManager.LayoutParams.FLAG_SECURE)
        dialog.setOnDismissListener { typed.setLength(0) }

        fun type(c: Char) {
            val max = if (kind == SecretKind.PIN) SecretRules.PIN_MAX else SecretRules.PASSWORD_MAX
            if (typed.length < max) typed.append(c)
        }

        fun backspace() {
            if (typed.isNotEmpty()) typed.setLength(typed.length - 1)
        }

        /** Make [view] a key: no touches through an overlay, nothing for accessibility, no buzz. */
        fun asKey(view: View, onPress: () -> Unit) = view.apply {
            filterTouchesWhenObscured = true
            silence()
            isHapticFeedbackEnabled = false
            setOnClickListener {
                onPress()
                note.visibility = View.GONE
                refresh()
            }
        }

        /** Put a key in [row]: a 64 dp circle centred in its place on the keypad, or filling it on the keyboard. */
        fun place(row: LinearLayout, view: View, weight: Float) {
            if (kind == SecretKind.PIN) {
                val place = FrameLayout(activity).apply { silence() }
                place.addView(view, FrameLayout.LayoutParams(dp(64), dp(64), Gravity.CENTER))
                row.addView(place, LinearLayout.LayoutParams(0, WRAP_CONTENT, weight).apply { setMargins(0, dp(6), 0, dp(6)) })
            } else {
                row.addView(view, LinearLayout.LayoutParams(0, WRAP_CONTENT, weight).apply { setMargins(dp(2), dp(3), dp(2), dp(3)) })
            }
        }

        fun key(row: LinearLayout, label: String, weight: Float = 1f, onPress: () -> Unit) {
            val button = Button(activity).apply {
                text = label
                isAllCaps = false
                textSize = if (kind == SecretKind.PIN) 26f else 16f
                typeface = Fonts.semibold(activity)
                setTextColor(color(R.color.text))
                stateListAnimator = null
                minWidth = 0
                minimumWidth = 0
                minHeight = dp(if (kind == SecretKind.PIN) 64 else 46)
                setPadding(0, 0, 0, 0)
                background = keyBackground(kind, R.color.sunken)
            }
            place(row, asKey(button, onPress), weight)
        }

        /** The delete key: its icon on no ground, as on the phone's own keypad. */
        fun deleteKey(row: LinearLayout, weight: Float) {
            val button = ImageButton(activity).apply {
                setImageDrawable(activity.getDrawable(R.drawable.ic_backspace)?.mutate()?.apply { setTint(color(R.color.text)) })
                scaleType = ImageView.ScaleType.CENTER
                minimumHeight = dp(46)
                background = keyBackground(kind, if (kind == SecretKind.PIN) null else R.color.sunken)
            }
            place(row, asKey(button) { backspace() }, weight)
        }

        fun row(): LinearLayout = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            silence()
            keys.addView(this, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }

        fun layout() {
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
        layout()
        refresh()

        dialog.setOnShowListener {
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
                val value = typed.toString()
                if (value.isEmpty()) {
                    note.text = activity.getString(if (kind == SecretKind.PIN) R.string.secret_empty_pin else R.string.secret_empty_password)
                    note.visibility = View.VISIBLE
                    display.animate().translationX(dp(8).toFloat()).setDuration(60).withEndAction {
                        display.animate().translationX(0f).setDuration(60).start()
                    }.start()
                    return@setOnClickListener
                }
                dialog.dismiss()
                done(value)
            }
        }
        dialog.show()
    }
}
