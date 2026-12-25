package org.quitlock

import android.view.View
import android.view.ViewGroup
import android.view.inspector.WindowInspector
import android.widget.Button
import android.widget.EditText
import android.widget.TextView
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertTrue

/** What is on QuitLock's screens and sheets, and tapping it, for tests that go through a screen. */
object OnScreen {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()

    private fun viewsIn(view: View): List<View> =
        listOf(view) + if (view is ViewGroup) (0 until view.childCount).flatMap { viewsIn(view.getChildAt(it)) } else emptyList()

    /** Every view of every window, the newest window last. On the main thread only. */
    private fun views(): List<View> = WindowInspector.getGlobalWindowViews().flatMap(::viewsIn).filter { it.isShown }

    /** Words shown, without what was typed into a field. */
    private fun texts(): List<String> = views().filterIsInstance<TextView>().filter { it !is EditText }.map { it.text.toString() }

    fun string(id: Int): String = Device.context.getString(id)

    /** Whether every one of [words] is on screen. */
    fun has(vararg words: String): Boolean {
        var found = false
        instrumentation.runOnMainSync { found = texts().containsAll(words.toList()) }
        return found
    }

    /** Whether something on screen starts with [words]. */
    fun hasStart(words: String): Boolean {
        var found = false
        instrumentation.runOnMainSync { found = texts().any { it.startsWith(words) } }
        return found
    }

    /** Whether the button [label] can be tapped. */
    fun usable(label: String): Boolean {
        var enabled = false
        instrumentation.runOnMainSync { enabled = views().filterIsInstance<Button>().lastOrNull { it.text.toString() == label }?.isEnabled == true }
        return enabled
    }

    /** Waits until the screen, often filled in from the background, shows [words]. */
    fun waitFor(vararg words: String) = until("on screen: ${words.toList()}") { has(*words) }

    fun waitUntilGone(words: String) = until("gone from the screen: $words") { !has(words) }

    fun until(what: String, met: () -> Boolean) {
        val limit = System.currentTimeMillis() + 10_000
        while (true) {
            instrumentation.waitForIdleSync()
            if (met()) return
            assertTrue("never $what", System.currentTimeMillis() < limit)
            Thread.sleep(100)
        }
    }

    /** Taps the button [label], in the newest window that has one. */
    fun tapButton(label: String) = tap(label) { it as? Button }

    /** Taps the row that holds the words [label]. */
    fun tapRow(label: String) = tap(label) { words -> generateSequence(words.parent as? View) { it.parent as? View }.firstOrNull(View::isClickable) }

    /** Types into the newest field on screen. */
    fun type(words: String) = instrumentation.runOnMainSync {
        views().filterIsInstance<EditText>().last().run {
            text.clear()
            text.append(words)
        }
    }

    private fun tap(label: String, target: (TextView) -> View?) = instrumentation.runOnMainSync {
        val view = views().filterIsInstance<TextView>().filter { it !is EditText && it.text.toString() == label }.mapNotNull(target).last()
        assertTrue("can be tapped: $label", view.isEnabled && view.performClick())
    }
}
