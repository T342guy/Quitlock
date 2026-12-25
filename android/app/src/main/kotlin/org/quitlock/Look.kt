package org.quitlock

import android.content.Context
import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import org.quitlock.core.ApprovalTally
import org.quitlock.core.fingerprint

/*
 * The design system's look on the phone (docs/src/dev/look.md): its fonts,
 * its line icons, and the larger parts the main screen is built from: the
 * state header, a card with a band across its top, and the approval bar.
 * The smaller parts (text, cards, buttons, rows) are in QuitLockActivity.
 */

/** Inter in its weights for what is read; JetBrains Mono for codes, and heavier for titles and timers ([display]). */
internal object Fonts {
    fun regular(context: Context): Typeface = context.resources.getFont(R.font.inter)
    fun semibold(context: Context): Typeface = Typeface.create(regular(context), 600, false)
    fun bold(context: Context): Typeface = Typeface.create(regular(context), 700, false)
    fun mono(context: Context): Typeface = context.resources.getFont(R.font.jetbrains_mono_medium)
    fun display(context: Context): Typeface = context.resources.getFont(R.font.jetbrains_mono_extrabold)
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

/**
 * A card with a band across its top: an icon and a few words, such as
 * "Counting down", in [fg] on [bg]. Returns the card, and its body to fill.
 */
internal fun QuitLockActivity.bandedCard(parent: LinearLayout, drawable: Int, band: String, fg: Int, bg: Int): Pair<LinearLayout, LinearLayout> {
    val card = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        background = rounded(R.color.surface, 16, R.color.outline)
        clipToOutline = true
    }
    val head = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(16), dp(8), dp(16), dp(8))
        background = GradientDrawable().apply {
            val r = dp(15).toFloat()
            cornerRadii = floatArrayOf(r, r, r, r, 0f, 0f, 0f, 0f)
            setColor(getColor(bg))
        }
        addView(icon(drawable, fg, 16).apply { (layoutParams as LinearLayout.LayoutParams).marginEnd = dp(8) })
        addView(label(band, fg))
    }
    card.addView(head, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(dp(1), dp(1), dp(1), 0) })
    val body = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(dp(16), dp(14), dp(16), dp(16))
    }
    card.addView(body, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    parent.addView(card, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(12) })
    return card to body
}

/** A line with an icon before it, such as a self-check's result: the icon says it as well as the colour. */
internal fun QuitLockActivity.iconLine(drawable: Int, value: String, color: Int) = LinearLayout(this).apply {
    orientation = LinearLayout.HORIZONTAL
    setPadding(0, dp(8), 0, 0)
    addView(icon(drawable, color, 20).apply {
        (layoutParams as LinearLayout.LayoutParams).apply {
            marginEnd = dp(10)
            topMargin = dp(1)
        }
    })
    addView(text(value, 15f, color), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
}

/** A small semibold word or two, for bands, tags and badges. */
internal fun QuitLockActivity.label(value: String, color: Int) = text(value, 13f, color).apply {
    typeface = Fonts.semibold(this@label)
}

/**
 * The phone's state in large type on a tinted ground, at the top of the main
 * screen: a disc with a lock, the state, what it means, and the settings
 * that matter in a list beneath.
 */
internal class StateHeader(private val host: QuitLockActivity, parent: LinearLayout) {
    private val disc = FrameLayout(host)
    private val glyph = ImageView(host).apply { importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO }
    val title: TextView = host.text("", 30f, R.color.armed).apply {
        typeface = Fonts.bold(host)
        isAccessibilityHeading = true
    }
    val detail: TextView = host.text("", 16f, R.color.text).apply { setPadding(0, host.dp(14), 0, 0) }
    val facts = LinearLayout(host).apply { orientation = LinearLayout.VERTICAL }
    val root = LinearLayout(host).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(host.dp(20), host.dp(20), host.dp(20), host.dp(20))
    }

    init {
        disc.addView(glyph, FrameLayout.LayoutParams(host.dp(26), host.dp(26), Gravity.CENTER))
        val top = LinearLayout(host).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            addView(disc, LinearLayout.LayoutParams(host.dp(52), host.dp(52)).apply { marginEnd = host.dp(14) })
            addView(title, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        }
        root.addView(top)
        root.addView(detail)
        root.addView(facts)
        parent.addView(root, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = host.dp(12) })
    }

    /** Show a state: its name in [fg] on [bg], with [drawable] on a disc of [fg]. */
    fun show(name: String, drawable: Int, fg: Int, bg: Int, onFg: Int) {
        title.text = name
        title.setTextColor(host.getColor(fg))
        root.background = host.rounded(bg, 16)
        disc.background = host.rounded(fg, 99)
        glyph.setImageDrawable(host.getDrawable(drawable)?.mutate()?.apply { setTint(host.getColor(onFg)) })
    }

    /** The settings beneath, each a muted label over its value. */
    fun showFacts(list: List<Pair<String, String>>) {
        facts.removeAllViews()
        list.forEach { (label, value) ->
            facts.addView(host.text(label, 14f, R.color.text_muted).apply { setPadding(0, host.dp(12), 0, 0) })
            facts.addView(host.text(value, 16f, R.color.text).apply {
                typeface = Fonts.semibold(host)
                setTextIsSelectable(true)
            })
        }
    }
}

/**
 * Who has approved the waiting change: how many approvals it has of how many
 * it needs, over a bar in pieces; then a disc with a check for each person
 * who approved and a dashed circle for each who has not. Drawn in one view,
 * which TalkBack reads as one sentence (its content description).
 */
internal class ApprovalBar(context: Context) : View(context) {
    private var tally: ApprovalTally? = null
    private var count = ""
    private val density = context.resources.displayMetrics.density
    private fun px(dp: Float) = dp * density
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val words = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }
    private val dashes = DashPathEffect(floatArrayOf(px(4f), px(3f)), 0f)
    private val check = Path()
    private val regular = Fonts.regular(context)
    private val semibold = Fonts.semibold(context)
    private val pad = px(14f)
    private val disc = px(36f)
    private val column = px(72f)
    private val gap = px(12f)
    private val nameHeight = px(18f)

    init {
        background = GradientDrawable().apply {
            cornerRadius = px(10f)
            setColor(context.getColor(R.color.sunken))
        }
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
    }

    /** Show [tally], with [count] such as "1 of 2 approvals" and [said] for TalkBack. */
    fun show(tally: ApprovalTally, count: String, said: String) {
        this.tally = tally
        this.count = count
        contentDescription = said
        requestLayout()
        invalidate()
    }

    private fun perRow(width: Int) = (((width - 2 * pad + gap) / (column + gap)).toInt()).coerceAtLeast(1)

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = MeasureSpec.getSize(widthMeasureSpec)
        val marks = tally?.marks?.size?.coerceAtLeast(1) ?: 1
        val rows = (marks + perRow(width) - 1) / perRow(width)
        val height = pad + px(18f) + gap + rows * (disc + px(6f) + nameHeight) + (rows - 1) * gap + pad
        setMeasuredDimension(width, height.toInt())
    }

    override fun onDraw(canvas: Canvas) {
        val t = tally ?: return
        // The count on the left, the pieces of the bar on the right.
        words.typeface = semibold
        words.textSize = px(13f)
        words.textAlign = Paint.Align.LEFT
        words.color = context.getColor(if (t.approved >= t.required) R.color.accent else R.color.unarmed)
        canvas.drawText(count, pad, pad + px(13f), words)
        val pieces = t.required.coerceAtLeast(1)
        val piece = minOf(px(28f), (width / 2f - pad - (pieces - 1) * px(4f)) / pieces)
        var x = width - pad - pieces * piece - (pieces - 1) * px(4f)
        for (k in 0 until pieces) {
            fill.color = context.getColor(if (k < t.approved) R.color.accent else R.color.line_strong)
            canvas.drawRoundRect(x, pad + px(6f), x + piece, pad + px(12f), px(3f), px(3f), fill)
            x += piece + px(4f)
        }
        // The people.
        val perRow = perRow(width)
        val top = pad + px(18f) + gap
        words.textAlign = Paint.Align.CENTER
        t.marks.forEachIndexed { i, mark ->
            val cx = pad + (i % perRow) * (column + gap) + column / 2
            val y = top + (i / perRow) * (disc + px(6f) + nameHeight + gap)
            val cy = y + disc / 2
            if (mark.approved) {
                fill.color = context.getColor(R.color.accent)
                canvas.drawCircle(cx, cy, disc / 2, fill)
                drawCheck(canvas, cx, cy)
            } else {
                stroke.color = context.getColor(R.color.line_strong)
                stroke.strokeWidth = px(1.5f)
                stroke.pathEffect = dashes
                canvas.drawCircle(cx, cy, disc / 2 - px(0.75f), stroke)
                stroke.pathEffect = null
                words.typeface = semibold
                words.color = context.getColor(R.color.text_muted)
                canvas.drawText(if (mark.owner) "O" else "P", cx, cy + px(4.5f), words)
            }
            words.typeface = regular
            words.color = context.getColor(R.color.text_muted)
            canvas.drawText(name(mark), cx, y + disc + px(6f) + px(13f), words)
        }
    }

    /** The check of an approval, on a 24-unit grid like the line icons. */
    private fun drawCheck(canvas: Canvas, cx: Float, cy: Float) {
        val unit = px(18f) / 24f
        val left = cx - 12 * unit
        val top = cy - 12 * unit
        check.rewind()
        check.moveTo(left + 5 * unit, top + 12.5f * unit)
        check.lineTo(left + 9.5f * unit, top + 17 * unit)
        check.lineTo(left + 19 * unit, top + 7 * unit)
        stroke.color = context.getColor(R.color.on_accent)
        stroke.strokeWidth = 3 * unit
        canvas.drawPath(check, stroke)
    }

    private fun name(mark: ApprovalTally.Mark): String =
        if (mark.owner) context.getString(R.string.approval_owner)
        else mark.partnerKey?.let { fingerprint(it).take(9) } ?: context.getString(R.string.approval_partner)
}
