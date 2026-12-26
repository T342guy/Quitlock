package org.quitlock

import android.graphics.Bitmap
import android.util.LruCache
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.Button
import android.widget.CheckBox
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import org.quitlock.core.AppRules
import org.quitlock.core.InstalledApp

/*
 * Parts of the screens where apps are chosen and changes reviewed
 * (docs/src/guide/phone-app.md, "Choosing apps"): an app's tile and row, the
 * two or three choices beside each other, and the bar that leads to the
 * review.
 */

/** App icons, drawn on [host]'s worker and kept while the screen is open. */
internal class AppTiles(private val host: QuitLockActivity, private val size: Int, private val corner: Int) {
    private val drawn = LruCache<String, Bitmap>(200)

    /** A tile showing nothing yet; [show] fills it. */
    fun tile() = Tile()

    inner class Tile {
        private val letter = host.display("", size * 0.4f).apply { gravity = Gravity.CENTER }
        private val picture = ImageView(host)
        private var showing: String? = null

        val view = FrameLayout(host).apply {
            background = host.rounded(R.color.raised, corner)
            clipToOutline = true
            addView(letter, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            addView(picture, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            layoutParams = LinearLayout.LayoutParams(host.dp(size), host.dp(size))
            // The app's name is beside it.
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        }

        /** The icon of [packageName], and the first letter of [name] until it is drawn, or for good if it cannot be. */
        fun show(packageName: String, name: String) {
            showing = packageName
            letter.text = name.take(1).uppercase()
            val ready = drawn[packageName]
            picture.setImageBitmap(ready)
            if (ready != null) return
            host.onWorker {
                // A row that has scrolled away by now shows another app.
                if (showing != packageName) return@onWorker
                val bitmap = AppIcons.picture(host, packageName, host.dp(size)) ?: return@onWorker
                host.main.post {
                    drawn.put(packageName, bitmap)
                    if (showing == packageName) picture.setImageBitmap(bitmap)
                }
            }
        }
    }
}

/** An app to tick: its icon, its name, a line about it, and a box. Used again for another app as the list scrolls. */
internal class AppRow(private val host: QuitLockActivity, tiles: AppTiles, private val onTap: (InstalledApp) -> Unit) {
    private val tile = tiles.tile()
    private val name = host.text("", 16f, R.color.ink).apply { typeface = Fonts.semibold(host) }
    private val about = host.text("", 13f, R.color.ink_muted)
    private val check = host.icon(R.drawable.ic_check, R.color.on_held, 16)
    private val box = FrameLayout(host).apply { addView(check, FrameLayout.LayoutParams(host.dp(16), host.dp(16), Gravity.CENTER)) }
    private var ticked = false

    val view = LinearLayout(host).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = host.dp(60)
        setPadding(host.dp(10), host.dp(8), host.dp(10), host.dp(8))
        tag = this@AppRow
        addView(tile.view)
        addView(LinearLayout(host).apply {
            orientation = LinearLayout.VERTICAL
            addView(name)
            addView(about)
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = host.dp(12); marginEnd = host.dp(12) })
        addView(box, LinearLayout.LayoutParams(host.dp(26), host.dp(26)))
        // TalkBack reads the row as the tick box it is.
        accessibilityDelegate = object : View.AccessibilityDelegate() {
            override fun onInitializeAccessibilityNodeInfo(row: View, info: AccessibilityNodeInfo) {
                super.onInitializeAccessibilityNodeInfo(row, info)
                info.className = CheckBox::class.java.name
                info.isCheckable = true
                @Suppress("DEPRECATION") // Its replacement, setChecked(int), is only in newer Android.
                info.isChecked = ticked
            }
        }
    }

    fun show(app: InstalledApp, line: String, chosen: Boolean) {
        ticked = chosen
        tile.show(app.packageName, app.name)
        name.text = app.name
        name.setTextColor(host.getColor(if (chosen) R.color.on_held_soft else R.color.ink))
        about.text = line
        about.setTextColor(host.getColor(if (chosen) R.color.on_held_soft else R.color.ink_muted))
        check.visibility = if (chosen) View.VISIBLE else View.INVISIBLE
        box.background = if (chosen) host.rounded(R.color.held, 9) else host.rounded(R.color.island, 9, R.color.edge, 2)
        with(host) { view.tappable(14, if (chosen) R.color.held_soft else null) { onTap(app) } }
        view.contentDescription = "${app.name}, $line"
    }
}

/** A few choices beside each other in a well, one of them chosen. */
internal class Segments(private val host: QuitLockActivity, labels: List<String>, private val onChosen: (Int) -> Unit) {
    private val buttons = labels.mapIndexed { place, label ->
        TextView(host).apply {
            text = label
            textSize = 15f
            typeface = Fonts.bold(host)
            gravity = Gravity.CENTER
            minHeight = host.dp(44)
            setPadding(host.dp(8), host.dp(8), host.dp(8), host.dp(8))
            accessibilityDelegate = object : View.AccessibilityDelegate() {
                override fun onInitializeAccessibilityNodeInfo(view: View, info: AccessibilityNodeInfo) {
                    super.onInitializeAccessibilityNodeInfo(view, info)
                    info.className = Button::class.java.name
                }
            }
            setOnClickListener { if (!isSelected) onChosen(place) }
        }
    }

    val view = LinearLayout(host).apply {
        orientation = LinearLayout.HORIZONTAL
        background = host.rounded(R.color.well, 16)
        setPadding(host.dp(4), host.dp(4), host.dp(4), host.dp(4))
        for (button in buttons) addView(button, LinearLayout.LayoutParams(0, MATCH_PARENT, 1f))
    }

    fun choose(place: Int) = buttons.forEachIndexed { at, button ->
        val chosen = at == place
        button.isSelected = chosen
        with(host) { button.tappable(12, if (chosen) R.color.held else null) { if (!chosen) onChosen(at) } }
        button.setTextColor(host.getColor(if (chosen) R.color.on_held else R.color.ink_soft))
    }

    fun label(place: Int, value: String) {
        buttons[place].text = value
    }
}

/** What fills a screen's bar while there are changes to review: what will become of them, and the way there. */
internal class ReviewBar(private val host: QuitLockActivity, private val bar: LinearLayout, onReview: () -> Unit) {
    private val words = host.text("", 14f, R.color.ink_soft)
    private val button: Button

    init {
        // Side by side, unless the words are too large for that.
        val beside = host.resources.configuration.fontScale < 1.3f
        bar.orientation = if (beside) LinearLayout.HORIZONTAL else LinearLayout.VERTICAL
        bar.gravity = Gravity.CENTER_VERTICAL
        bar.addView(words, if (beside) LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f) else LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        button = host.button(bar, "", QuitLockActivity.Style.HELD, onReview)
        button.setPadding(host.dp(18), host.dp(8), host.dp(18), host.dp(8))
        if (beside) button.layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = host.dp(12) }
    }

    /** [changes] to review, and [outcome], what happens when they are sent; hidden while there are none. */
    fun show(changes: Int, outcome: String) {
        words.text = outcome
        button.text = host.resources.getQuantityString(R.plurals.review_changes, changes, changes)
        with(host) { bar.shown(changes > 0) }
    }
}

/** Why an app does not run, in a few words. */
internal fun QuitLockActivity.why(reason: AppRules.Reason): String = getString(
    when (reason) {
        AppRules.Reason.BLOCKLIST -> R.string.why_app_blocklist
        AppRules.Reason.STANDARD_BLOCKLIST -> R.string.why_app_standard
        AppRules.Reason.BROWSER -> R.string.why_app_browser
        AppRules.Reason.VPN -> R.string.why_app_vpn
        AppRules.Reason.UNTRUSTED_SOURCE -> R.string.why_app_source
        AppRules.Reason.NEEDS_APPROVAL -> R.string.why_app_approval
    }
)
