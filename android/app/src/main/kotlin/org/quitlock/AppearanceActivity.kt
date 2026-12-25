package org.quitlock

import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.RadioButton

/**
 * Appearance (docs/src/guide/phone-app.md, "Appearance"): the app icon and
 * the theme. Neither touches what QuitLock enforces, or whether it can be
 * seen: whichever icon is chosen, it is on the home screen as QuitLock.
 */
class AppearanceActivity : QuitLockActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val column = screen(getString(R.string.settings_look), back = true)
        val chosen = AppIcon.current(this)

        val icons = card(column)
        icons.addView(sectionTitle(R.string.look_icon))
        icons.addView(LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            setPadding(0, dp(14), 0, dp(14))
            addView(tile(AppIcon.PADLOCK, R.string.look_padlock, R.string.look_padlock_detail, chosen), LinearLayout.LayoutParams(0, MATCH_PARENT, 1f).apply { marginEnd = dp(10) })
            addView(tile(AppIcon.STOP_SIGN, R.string.look_stop_sign, R.string.look_stop_sign_detail, chosen), LinearLayout.LayoutParams(0, MATCH_PARENT, 1f))
        })
        icons.addView(text(getString(R.string.look_icon_note), 14f, R.color.ink_muted))

        // How it looks at the top of the main screen.
        card(column).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            addView(ImageView(this@AppearanceActivity).apply {
                setImageResource(chosen.logo)
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }, LinearLayout.LayoutParams(dp(46), dp(46)).apply { marginEnd = dp(12) })
            addView(display(getString(R.string.app_name), 22f))
        }

        val theme = card(column)
        theme.addView(sectionTitle(R.string.settings_theme))
        val themes = Segments(this, listOf(R.string.theme_system, R.string.theme_light, R.string.theme_dark).map(::getString)) {
            prefs.theme = Prefs.Theme.entries[it]
            recreate()
        }
        themes.choose(Prefs.Theme.entries.indexOf(prefs.theme))
        theme.addView(themes.view, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(12); bottomMargin = dp(16) })
        theme.addView(LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            addView(LinearLayout(this@AppearanceActivity).apply {
                orientation = LinearLayout.VERTICAL
                addView(text(getString(R.string.look_motion), 16f, R.color.ink).apply { typeface = Fonts.semibold(this@AppearanceActivity) })
                addView(text(getString(R.string.look_motion_detail), 14f, R.color.ink_muted))
            }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            addView(text(getString(if (Motion.on) R.string.on else R.string.off), 15f, R.color.ink_soft, bold = true))
        })
    }

    /** One icon to choose, as the home screen shows it. */
    private fun tile(icon: AppIcon, name: Int, detail: Int, chosen: AppIcon) = LinearLayout(this).apply {
        val on = icon == chosen
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER_HORIZONTAL
        setPadding(dp(12), dp(16), dp(12), dp(16))
        tappable(18, R.color.well) { choose(icon, chosen) }
        // The edge is a colour alone, so the name has a tick as well.
        if (on) foreground = rounded(android.R.color.transparent, 18, R.color.held_text, 2)
        addView(ImageView(context).apply {
            setImageBitmap(AppIcons.square(getDrawable(icon.launcher)!!, dp(84)))
            background = rounded(R.color.raised, 22)
            clipToOutline = true
        }, LinearLayout.LayoutParams(dp(84), dp(84)))
        addView(text(getString(name), 16f, R.color.ink).apply {
            typeface = Fonts.semibold(this@AppearanceActivity)
            gravity = Gravity.CENTER
            // Part of the text, so that a long name in large type wraps beside it.
            if (on) {
                val tick = getDrawable(R.drawable.ic_check)!!.mutate()
                tick.setTint(getColor(R.color.held_text))
                tick.setBounds(0, 0, dp(16), dp(16))
                compoundDrawablePadding = dp(6)
                setCompoundDrawablesRelative(null, null, tick, null)
            }
        }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { topMargin = dp(12) })
        addView(text(getString(detail), 14f, R.color.ink_soft).apply { gravity = Gravity.CENTER })
        contentDescription = getString(name) + ", " + getString(detail)
        accessibilityDelegate = object : View.AccessibilityDelegate() {
            override fun onInitializeAccessibilityNodeInfo(tile: View, info: AccessibilityNodeInfo) {
                super.onInitializeAccessibilityNodeInfo(tile, info)
                info.className = RadioButton::class.java.name
                info.isCheckable = true
                @Suppress("DEPRECATION") // Its replacement, setChecked(int), is only in newer Android.
                info.isChecked = on
            }
        }
    }

    private fun choose(icon: AppIcon, chosen: AppIcon) {
        if (icon == chosen) return
        background({ AppIcon.choose(this, icon) }) { recreate() }
    }
}
