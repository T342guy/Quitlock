package org.quitlock

import android.animation.AnimatorSet
import android.animation.ObjectAnimator
import android.animation.StateListAnimator
import android.animation.ValueAnimator
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import android.view.animation.PathInterpolator

/**
 * The app's few movements (docs/src/dev/look.md, "Motion"). None of them
 * carries meaning on its own, and none runs while the phone's animations are
 * off: everything is then in its place at once.
 */
internal object Motion {
    /** The easing of everything but the padlock. */
    val EASE = PathInterpolator(0.2f, 0.8f, 0.2f, 1f)

    /** How long the ring takes to draw itself. */
    const val RING_MS = 900L

    private const val RISE_MS = 360L
    private const val RISE_APART_MS = 55L
    private const val RISE_DP = 14
    private const val PRESS_MS = 120L
    private const val PRESSED = 0.97f

    /** Whether the phone shows animations. */
    val on: Boolean get() = ValueAnimator.areAnimatorsEnabled()

    /** The islands in [column] rise into place one after another, the first time it is drawn. */
    fun rise(column: ViewGroup) {
        if (!on) return
        column.viewTreeObserver.addOnPreDrawListener(object : ViewTreeObserver.OnPreDrawListener {
            override fun onPreDraw(): Boolean {
                column.viewTreeObserver.removeOnPreDrawListener(this)
                val distance = RISE_DP * column.resources.displayMetrics.density
                // The first child is the screen's header, which stays put.
                (1 until column.childCount).map(column::getChildAt).filter { it.visibility == View.VISIBLE }.forEachIndexed { place, island ->
                    island.alpha = 0f
                    island.translationY = distance
                    island.animate().alpha(1f).translationY(0f).setDuration(RISE_MS).setStartDelay(place * RISE_APART_MS).setInterpolator(EASE).start()
                }
                return true
            }
        })
    }

    /** What makes a button give a little under a finger. */
    fun press(button: View): StateListAnimator? {
        if (!on) return null
        fun to(scale: Float) = AnimatorSet().apply {
            playTogether(ObjectAnimator.ofFloat(button, View.SCALE_X, scale), ObjectAnimator.ofFloat(button, View.SCALE_Y, scale))
            duration = PRESS_MS
            interpolator = EASE
        }
        return StateListAnimator().apply {
            addState(intArrayOf(android.R.attr.state_pressed, android.R.attr.state_enabled), to(PRESSED))
            addState(intArrayOf(), to(1f))
        }
    }
}
