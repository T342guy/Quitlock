package org.quitlock

import android.app.Dialog
import android.app.admin.DevicePolicyManager
import android.content.ComponentName
import android.content.Context
import android.os.Build
import android.text.InputFilter
import android.text.InputType
import android.text.method.PasswordTransformationMethod
import android.view.ActionMode
import android.view.Gravity
import android.view.Menu
import android.view.MenuItem
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.LinearLayout
import dev.t342.tracemark.logger
import org.quitlock.core.SecretKind
import org.quitlock.core.SecretRules

private val trace = logger("Screens")

/**
 * Asks for a PIN or a password in a panel at the bottom of the screen
 * (docs/src/design/authorisation.md, "Phone secrets"). Only to check one:
 * they are set from the person's key on their computer, never here.
 *
 * The keyboard in use on the phone opens with it, whichever that is:
 * docs/src/dev/decisions.md, "The PIN panel uses the phone's keyboard (2026-12-26)".
 * The panel blocks screenshots and recordings (and, as device owner, every
 * screen capture while it is open, since the keyboard is a window of its
 * own), hides what is typed from accessibility services and autofill, ignores
 * touches while another app draws over it, and closes, forgetting what was
 * typed, when the screen stops.
 */
class SecretPad(private val host: QuitLockActivity) {

    private fun dp(value: Int) = host.dp(value)

    /**
     * Ask for an existing secret of [kind]. [onEntered] gets what was typed,
     * on the main thread; nothing is called on Cancel.
     */
    fun ask(title: String, message: String?, kind: SecretKind, onEntered: (String) -> Unit) {
        trace.info("secret asked", "kind" to kind.name)
        val sheet = LinearLayout(host).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(20), dp(20), dp(16))
            filterTouchesWhenObscured = true
            // Neither autofill services nor content capture get what is typed.
            importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                importantForContentCapture = View.IMPORTANT_FOR_CONTENT_CAPTURE_NO_EXCLUDE_DESCENDANTS
            }
        }
        sheet.addView(host.display(title, 22f).apply { isAccessibilityHeading = true })
        if (message != null) sheet.addView(host.text(message, 15f, R.color.ink_soft).apply { setPadding(0, dp(4), 0, 0) })

        // What is typed: out of accessibility.
        val secret = LinearLayout(host).apply {
            orientation = LinearLayout.VERTICAL
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
            accessibilityDelegate = Silent
            // From Android 14, only accessibility tools a person relies on may see it at all.
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                setAccessibilityDataSensitive(View.ACCESSIBILITY_DATA_SENSITIVE_YES)
            }
            filterTouchesWhenObscured = true
        }
        sheet.addView(secret, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(16) })

        val note = host.text("", 13f, R.color.loosening_text).apply { visibility = View.GONE }
        val dialog = Dialog(host, R.style.Theme_QuitLock_Sheet)
        val field = secretField(kind) { note.visibility = View.GONE }
        secret.addView(field, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        sheet.addView(note, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(6) })

        fun submit() {
            val value = field.text.toString()
            if (value.isEmpty()) {
                note.text = host.getString(if (kind == SecretKind.PIN) R.string.secret_empty_pin else R.string.secret_empty_password)
                note.visibility = View.VISIBLE
                secret.animate().translationX(dp(8).toFloat()).setDuration(60).withEndAction {
                    secret.animate().translationX(0f).setDuration(60).start()
                }.start()
                return
            }
            dialog.dismiss()
            onEntered(value)
        }
        field.setOnEditorActionListener { _, action, _ ->
            if (action == EditorInfo.IME_ACTION_DONE) submit()
            action == EditorInfo.IME_ACTION_DONE
        }

        val buttons = LinearLayout(host).apply { orientation = LinearLayout.HORIZONTAL }
        sheet.addView(buttons, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(6) })
        host.button(buttons, R.string.cancel, QuitLockActivity.Style.RAISED) { dialog.cancel() }.sideBySide(end = dp(6))
        host.button(buttons, android.R.string.ok, QuitLockActivity.Style.HELD) { submit() }.sideBySide(start = dp(6))

        dialog.setContentView(sheet)
        dialog.window?.apply {
            setLayout(MATCH_PARENT, WRAP_CONTENT)
            setGravity(Gravity.BOTTOM)
            setFlags(WindowManager.LayoutParams.FLAG_SECURE, WindowManager.LayoutParams.FLAG_SECURE)
            // Sits on top of the keyboard, which opens with the panel.
            setSoftInputMode(
                WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE or WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE
            )
        }
        blockCapture(host, true)
        dialog.setOnShowListener { host.openKeyboard(dialog.window, field) }
        dialog.setOnDismissListener {
            field.text.clear()
            blockCapture(host, false)
            if (host.openSecret === dialog) host.openSecret = null
        }
        host.openSecret = dialog
        dialog.show()
    }

    /** The field to type in: a well of dots, and a number pad for a PIN. */
    private fun secretField(kind: SecretKind, changed: () -> Unit) = EditText(host).apply {
        inputType = if (kind == SecretKind.PIN) {
            InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_PASSWORD
        } else {
            InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        }
        // Set after the input type, which brings its own: never show the last character typed.
        // The input type already makes the field one line. Never call setSingleLine after
        // this: it swaps any transformation for its own and shows the text in clear
        // (docs/src/dev/platform-facts.md, item 30).
        transformationMethod = Dots
        imeOptions = EditorInfo.IME_ACTION_DONE or EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING or
            EditorInfo.IME_FLAG_NO_FULLSCREEN or EditorInfo.IME_FLAG_NO_EXTRACT_UI
        filters = arrayOf(InputFilter.LengthFilter(if (kind == SecretKind.PIN) SecretRules.PIN_MAX else SecretRules.PASSWORD_MAX))
        gravity = Gravity.CENTER
        textSize = 16f
        letterSpacing = 0.6f
        setTextColor(host.getColor(R.color.ink))
        minHeight = dp(56)
        background = host.rounded(R.color.well, 14, R.color.edge)
        // Nothing to copy, select or share.
        isLongClickable = false
        setTextIsSelectable(false)
        customSelectionActionModeCallback = NoMenu
        customInsertionActionModeCallback = NoMenu
        importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO
        filterTouchesWhenObscured = true
        isHapticFeedbackEnabled = false
        silence()
        addTextChangedListener(object : android.text.TextWatcher {
            override fun afterTextChanged(s: android.text.Editable?) = changed()
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) = Unit
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) = Unit
        })
    }

    private fun android.widget.Button.sideBySide(start: Int = 0, end: Int = 0) {
        layoutParams = LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply {
            marginStart = start
            marginEnd = end
        }
    }

    /**
     * Shows every character as a dot, and never the last one typed (unlike the
     * password default). A password transformation, so the field keeps the
     * platform's password treatment: nothing to copy, and read as a password.
     */
    private object Dots : PasswordTransformationMethod() {
        override fun getTransformation(source: CharSequence, view: View): CharSequence = DotsOf(source)
    }

    /**
     * [source] as dots. A view of it, not a copy: the field keeps this and
     * redraws it as the keyboard edits [source] in place.
     */
    private class DotsOf(private val source: CharSequence) : CharSequence {
        override val length: Int get() = source.length
        override fun get(index: Int): Char = DOT
        override fun subSequence(startIndex: Int, endIndex: Int): CharSequence = DOT.toString().repeat(endIndex - startIndex)
        override fun toString(): String = DOT.toString().repeat(length)
    }

    /** No menu to cut, copy, paste or share from the field. */
    private object NoMenu : ActionMode.Callback {
        override fun onCreateActionMode(mode: ActionMode, menu: Menu) = false
        override fun onPrepareActionMode(mode: ActionMode, menu: Menu) = false
        override fun onActionItemClicked(mode: ActionMode, item: MenuItem) = false
        override fun onDestroyActionMode(mode: ActionMode) = Unit
    }

    companion object {
        /** What the panel shows for each character typed. */
        const val DOT = '●'

        /**
         * Block every screen capture on the phone, or lift the block. Only
         * QuitLock's panel window is marked secure, and the keyboard is a
         * window of its own, so while the panel is open nothing may be
         * captured (docs/src/dev/platform-facts.md, item 28). Device owner
         * only. Lifted at every start too, in case the app stopped with the
         * panel open.
         */
        fun blockCapture(context: Context, block: Boolean) {
            val dpm = context.getSystemService(DevicePolicyManager::class.java)
            if (!dpm.isDeviceOwnerApp(context.packageName)) return
            val admin = ComponentName(context, QuitLockAdminReceiver::class.java)
            try {
                if (dpm.getScreenCaptureDisabled(admin) == block) return
                dpm.setScreenCaptureDisabled(admin, block)
                trace.info(if (block) "screen capture blocked while a secret is typed" else "screen capture allowed again")
            } catch (e: RuntimeException) {
                // The panel's own window still keeps out of screenshots.
                trace.warn("could not change the screen capture block", "block" to block, cause = e)
            }
        }
    }
}

/**
 * Keeps a view's content out of accessibility: it describes itself with
 * no text and sends no events, and as a parent it lets no event from
 * inside it through. Marking views not important for accessibility is
 * not enough on its own: any service may ask to see such views, and
 * uiautomator does (docs/src/dev/platform-facts.md, item 19).
 */
internal object Silent : View.AccessibilityDelegate() {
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

/** Hide a view from accessibility with [Silent]. */
internal fun View.silence() {
    importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
    accessibilityDelegate = Silent
}
