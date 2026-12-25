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
import android.widget.ImageView
import android.widget.LinearLayout
import org.quitlock.core.ApprovalTally
import org.quitlock.core.fingerprint

/*
 * The design system's look on the phone (docs/src/dev/look.md): its fonts,
 * its line icons, what its colours say, and parts several screens use: an
 * island with a band across its top, a notice, and the approval bar. The
 * smaller parts (text, islands, buttons, rows) are in QuitLockActivity; the
 * countdown is CountdownRing, and what moves is in Motion.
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

/**
 * What a colour says (docs/src/dev/look.md, "Colours"): [HELD], armed or
 * chosen; [WAITING], a countdown or something to approve; [LOOSENING], lower
 * protection, or something wrong. [soft] is a ground for a few words in
 * [onSoft]; [text] is for words and icons on an island.
 */
internal enum class Tone(val soft: Int, val onSoft: Int, val text: Int) {
    HELD(R.color.held_soft, R.color.on_held_soft, R.color.held_text),
    WAITING(R.color.waiting_soft, R.color.on_waiting_soft, R.color.waiting_text),
    LOOSENING(R.color.loosening_soft, R.color.on_loosening_soft, R.color.loosening_text),
}

/**
 * An island with a band across its top, for something that waits: an icon and
 * a few words, such as "Waiting for approval". Returns the island, and its
 * body to fill.
 */
internal fun QuitLockActivity.bandedCard(parent: LinearLayout, drawable: Int, band: String): Pair<LinearLayout, LinearLayout> {
    val card = card(parent).apply {
        setPadding(0, 0, 0, 0)
        clipToOutline = true
    }
    val head = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(20), dp(12), dp(20), dp(12))
        // The island clips it to its corners.
        setBackgroundColor(getColor(R.color.waiting))
        addView(icon(drawable, R.color.on_waiting, 20).apply { (layoutParams as LinearLayout.LayoutParams).marginEnd = dp(10) })
        addView(text(band, 16f, R.color.on_waiting, bold = true))
    }
    card.addView(head, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    val body = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(dp(20), dp(18), dp(20), dp(20))
    }
    card.addView(body, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    return card to body
}

/** A few words on the soft ground of [tone], with an icon: something to know before going on. */
internal fun QuitLockActivity.notice(parent: LinearLayout, tone: Tone, drawable: Int, value: String) = LinearLayout(this).apply {
    orientation = LinearLayout.HORIZONTAL
    setPadding(dp(16), dp(14), dp(16), dp(14))
    background = rounded(tone.soft, 18)
    addView(icon(drawable, tone.onSoft, 20).apply {
        (layoutParams as LinearLayout.LayoutParams).apply {
            marginEnd = dp(10)
            topMargin = dp(1)
        }
    })
    addView(text(value, 15f, tone.onSoft), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
    parent.addView(this, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })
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
            cornerRadius = px(18f)
            setColor(context.getColor(R.color.well))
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
        words.color = context.getColor(if (t.approved >= t.required) R.color.held_text else R.color.waiting_text)
        canvas.drawText(count, pad, pad + px(13f), words)
        val pieces = t.required.coerceAtLeast(1)
        val piece = minOf(px(28f), (width / 2f - pad - (pieces - 1) * px(4f)) / pieces)
        var x = width - pad - pieces * piece - (pieces - 1) * px(4f)
        for (k in 0 until pieces) {
            fill.color = context.getColor(if (k < t.approved) R.color.held else R.color.edge)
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
                fill.color = context.getColor(R.color.held)
                canvas.drawCircle(cx, cy, disc / 2, fill)
                drawCheck(canvas, cx, cy)
            } else {
                stroke.color = context.getColor(R.color.edge)
                stroke.strokeWidth = px(1.5f)
                stroke.pathEffect = dashes
                canvas.drawCircle(cx, cy, disc / 2 - px(0.75f), stroke)
                stroke.pathEffect = null
                words.typeface = semibold
                words.color = context.getColor(R.color.ink_muted)
                canvas.drawText(if (mark.owner) "O" else "P", cx, cy + px(4.5f), words)
            }
            words.typeface = regular
            words.color = context.getColor(R.color.ink_muted)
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
        stroke.color = context.getColor(R.color.on_held)
        stroke.strokeWidth = 3 * unit
        canvas.drawPath(check, stroke)
    }

    private fun name(mark: ApprovalTally.Mark): String =
        if (mark.owner) context.getString(R.string.approval_owner)
        else mark.partnerKey?.let { fingerprint(it).take(9) } ?: context.getString(R.string.approval_partner)
}
