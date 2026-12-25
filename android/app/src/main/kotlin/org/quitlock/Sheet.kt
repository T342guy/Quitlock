package org.quitlock

import android.app.Dialog
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowManager
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import dev.t342.tracemark.logger

/** The developer log (docs/src/dev/debugging.md): the questions a screen asked. */
private val trace = logger("Screens")

/**
 * A sheet at the bottom of the screen (docs/src/dev/look.md, "Sheets"), for a
 * question or a few words: a title, what to know, and buttons under each
 * other. Back, and a tap beside it, close it and change nothing.
 */
internal class Sheet(private val host: QuitLockActivity, private val title: String? = null) {
    private val body = LinearLayout(host).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(host.dp(20), host.dp(22), host.dp(20), host.dp(20))
    }
    private val dialog = Dialog(host, R.style.Theme_QuitLock_Sheet)

    init {
        if (title != null) body.addView(host.display(title, 22f).apply { isAccessibilityHeading = true })
    }

    /** What to know before choosing. */
    fun words(value: String) = add(host.text(value, 16f, R.color.ink_soft))

    fun add(view: View) = apply {
        val gap = host.dp(if (body.childCount == 0) 0 else 10)
        body.addView(view, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = gap })
    }

    /** A button that closes the sheet and runs [onTap]; with [stays], it only runs it. */
    fun button(label: Int, style: QuitLockActivity.Style, stays: Boolean = false, onTap: () -> Unit = {}): Button =
        host.button(body, label, style) {
            if (!stays) dialog.dismiss()
            onTap()
        }

    /** One row for each of [options], the one [chosen] marked; a tap closes the sheet and hands over its place. */
    fun choices(options: List<String>, chosen: Int = -1, onChosen: (Int) -> Unit) = apply {
        options.forEachIndexed { place, option ->
            val row = LinearLayout(host).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                minimumHeight = host.dp(52)
                setPadding(host.dp(14), host.dp(8), host.dp(14), host.dp(8))
                with(host) {
                    tappable(14, if (place == chosen) R.color.held_soft else null) {
                        dialog.dismiss()
                        onChosen(place)
                    }
                }
                isSelected = place == chosen
                val ink = if (place == chosen) R.color.on_held_soft else R.color.ink
                addView(host.text(option, 16f, ink).apply { typeface = Fonts.semibold(host) }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
                if (place == chosen) addView(host.icon(R.drawable.ic_check, R.color.on_held_soft, 20))
            }
            body.addView(row, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { if (place == 0) topMargin = host.dp(10) })
        }
    }

    /** Runs when the sheet closes, whatever closed it. */
    fun closed(then: () -> Unit) = apply { dialog.setOnDismissListener { then() } }

    fun close() = dialog.dismiss()

    /** Show it; with a [field], with the keyboard already open for it. */
    fun show(field: EditText? = null) {
        if (host.isDestroyed) return
        trace.debug("sheet shown", "screen" to host.javaClass.simpleName, "title" to title)
        // It scrolls: large text, a small screen, or the keyboard may leave it little room.
        dialog.setContentView(ScrollView(host).apply { addView(body) })
        dialog.window?.apply {
            setLayout(MATCH_PARENT, WRAP_CONTENT)
            setGravity(Gravity.BOTTOM)
            // What TalkBack says when it opens.
            setTitle(title ?: host.getString(R.string.app_name))
            if (field != null) {
                @Suppress("DEPRECATION") // The insets way is for a window that lays itself out; this one floats.
                setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE or WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE)
            }
        }
        dialog.show()
        if (field != null) host.openKeyboard(dialog.window, field)
    }
}

/**
 * Ask before doing something: [action] closes the sheet and runs [onAction];
 * [keep] leaves everything as it is.
 */
internal fun QuitLockActivity.question(
    title: String,
    message: String,
    action: Int,
    style: QuitLockActivity.Style = QuitLockActivity.Style.HELD,
    keep: Int = R.string.cancel,
    onAction: () -> Unit,
) = Sheet(this, title).words(message).run {
    button(action, style, onTap = onAction)
    button(keep, QuitLockActivity.Style.RAISED)
    show()
}
