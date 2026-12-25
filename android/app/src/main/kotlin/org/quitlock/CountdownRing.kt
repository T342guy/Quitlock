package org.quitlock

import android.animation.ValueAnimator
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PathMeasure
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import kotlin.math.abs

/**
 * The countdown (docs/src/dev/look.md, "The ring"): a rounded square whose
 * outline fills from the top as time passes, with the time left inside it and
 * what happens at the end. TalkBack reads it as one sentence.
 */
internal class CountdownRing(private val host: QuitLockActivity) : FrameLayout(host) {
    /** A square of 240 dp, larger with large text so that the words still fit, and never wider than its island. */
    private val wanted = host.dp(240) * resources.configuration.fontScale.coerceIn(1f, 1.4f)

    private val track = stroke(R.color.track)
    private val passed = stroke(R.color.waiting)
    private val outline = Path()
    private val part = Path()
    private val measure = PathMeasure()

    /** How much of the time has passed, 0 to 1, and how much of it is drawn. */
    private var done = 0f
    private var drawn = 0f
    private var drawing: ValueAnimator? = null

    private val time: TextView
    private val what: TextView

    init {
        setWillNotDraw(false)
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_YES
        time = host.text("", 37f, R.color.ink).apply {
            typeface = Fonts.display(host)
            fontFeatureSettings = "tnum"
            letterSpacing = -0.05f
            gravity = Gravity.CENTER
            // 99:59:59 and more must fit on one line, at any text size.
            maxLines = 1
            setAutoSizeTextTypeUniformWithConfiguration(16, 37, 1, TypedValue.COMPLEX_UNIT_SP)
        }
        what = host.text("", 14f, R.color.ink_soft).apply { gravity = Gravity.CENTER }
        val words = LinearLayout(host).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
            addView(host.text(host.getString(R.string.pending_title), 15f, R.color.waiting_text).apply {
                typeface = Fonts.semibold(host)
                gravity = Gravity.CENTER
            })
            val line = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 51f, resources.displayMetrics).toInt()
            addView(time, LinearLayout.LayoutParams(LayoutParams.MATCH_PARENT, line))
            addView(what, LinearLayout.LayoutParams(LayoutParams.MATCH_PARENT, WRAP_CONTENT))
        }
        addView(words, LayoutParams(LayoutParams.MATCH_PARENT, WRAP_CONTENT, Gravity.CENTER))
    }

    /** Show that [leftMs] of [totalMs] are left until [ending] happens. */
    fun show(leftMs: Long, totalMs: Long, ending: String) {
        val clock = clock(leftMs)
        if (time.text.toString() != clock) time.text = clock
        if (what.text.toString() != ending) what.text = ending
        // Read out in two units, so it does not change under TalkBack every second.
        val said = host.getString(R.string.pending_said, ending, host.duration(leftMs))
        if (contentDescription != said) contentDescription = said
        moveTo((1f - leftMs.toFloat() / totalMs.coerceAtLeast(1)).coerceIn(0f, 1f))
    }

    /** Draws itself up to [now] the first time; after that it only moves on. */
    private fun moveTo(now: Float) {
        val jump = abs(now - done) > 0.05f || drawn == 0f
        done = now
        if (drawing?.isRunning == true) return
        if (!jump || !Motion.on) {
            drawn = now
            invalidate()
            return
        }
        drawing = ValueAnimator.ofFloat(drawn, 1f).apply {
            duration = Motion.RING_MS
            interpolator = Motion.EASE
            val from = drawn
            addUpdateListener {
                drawn = from + (done - from) * it.animatedFraction
                invalidate()
            }
            start()
        }
    }

    override fun onDetachedFromWindow() {
        drawing?.cancel()
        drawn = done
        super.onDetachedFromWindow()
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val side = minOf(wanted.toInt(), MeasureSpec.getSize(widthMeasureSpec))
        // The words keep clear of the outline: 26 of the 236 units on each side.
        val inset = side * 28 / 236
        setPadding(inset, inset, inset, inset)
        val exactly = MeasureSpec.makeMeasureSpec(side, MeasureSpec.EXACTLY)
        super.onMeasure(exactly, exactly)
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        // Clockwise from the middle of the top, on the design's 236-unit square.
        val unit = w / 236f
        val near = 10 * unit
        val far = 226 * unit
        val corner = 120 * unit
        outline.rewind()
        outline.moveTo(118 * unit, near)
        outline.arcTo(far - corner, near, far, near + corner, 270f, 90f, false)
        outline.arcTo(far - corner, far - corner, far, far, 0f, 90f, false)
        outline.arcTo(near, far - corner, near + corner, far, 90f, 90f, false)
        outline.arcTo(near, near, near + corner, near + corner, 180f, 90f, false)
        outline.close()
        measure.setPath(outline, false)
        track.strokeWidth = 20 * unit
        passed.strokeWidth = 20 * unit
    }

    override fun onDraw(canvas: Canvas) {
        canvas.drawPath(outline, track)
        if (drawn <= 0f) return
        part.rewind()
        measure.getSegment(0f, measure.length * drawn, part, true)
        canvas.drawPath(part, passed)
    }

    private fun stroke(color: Int) = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        this.color = host.getColor(color)
    }

    companion object {
        /** "14:40:12": hours, minutes and seconds, rounded up so it never shows zero early. */
        fun clock(ms: Long): String {
            val s = (ms + 999) / 1000
            return "%02d:%02d:%02d".format(java.util.Locale.ROOT, s / 3600, s % 3600 / 60, s % 60)
        }
    }
}
