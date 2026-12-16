package org.quitlock

import android.content.Context
import android.graphics.Typeface
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout

/*
 * The design system's look on the phone (docs/src/dev/look.md): its fonts
 * and its line icons. The smaller parts (text, cards, buttons, rows) are in
 * QuitLockActivity.
 */

/** Atkinson Hyperlegible Next in its weights, and Atkinson Hyperlegible Mono for the time left. */
internal object Fonts {
    fun regular(context: Context): Typeface = context.resources.getFont(R.font.atkinson)
    fun semibold(context: Context): Typeface = Typeface.create(regular(context), 600, false)
    fun bold(context: Context): Typeface = Typeface.create(regular(context), 700, false)
    fun mono(context: Context): Typeface = context.resources.getFont(R.font.atkinson_mono)
}

/** A line icon (res/drawable/ic_*.xml) in [color], [size] dp square. TalkBack skips it. */
internal fun QuitLockActivity.icon(drawable: Int, color: Int, size: Int = 24) = ImageView(this).apply {
    setImageDrawable(getDrawable(drawable)?.mutate()?.apply { setTint(getColor(color)) })
    layoutParams = LinearLayout.LayoutParams(dp(size), dp(size))
    importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
}

/** An icon on a small rounded tile, at the start of a row in a list. */
internal fun QuitLockActivity.iconTile(drawable: Int) = FrameLayout(this).apply {
    background = rounded(R.color.armed_soft, 10)
    addView(icon(drawable, R.color.accent, 20), FrameLayout.LayoutParams(dp(20), dp(20), Gravity.CENTER))
    layoutParams = LinearLayout.LayoutParams(dp(36), dp(36)).apply { marginEnd = dp(14) }
    importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
}

/** A small semibold word or two, for bands, tags and badges. */
internal fun QuitLockActivity.label(value: String, color: Int) = text(value, 13f, color).apply {
    typeface = Fonts.semibold(this@label)
}
