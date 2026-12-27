package org.quitlock

import android.accessibilityservice.AccessibilityServiceInfo
import android.content.Intent
import android.os.Build
import android.text.InputType
import android.text.method.PasswordTransformationMethod
import android.view.View
import android.view.ViewGroup
import android.view.WindowInsets
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import android.view.inspector.WindowInspector
import android.widget.Button
import android.widget.EditText
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.SecretKind
import java.util.concurrent.CopyOnWriteArrayList

/**
 * The phone PIN or password panel as an accessibility service sees it, when
 * that service asks to see views marked not important too
 * (docs/src/dev/platform-facts.md, item 19): nothing typed, no clicks. With
 * the keyboard that came with the phone, and with one that did not.
 */
@RunWith(AndroidJUnit4::class)
class SecretPadTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val automation = instrumentation.uiAutomation
    private val events = CopyOnWriteArrayList<String>()

    private fun <T : View> viewsIn(view: View, type: Class<T>): List<T> = when {
        type.isInstance(view) -> listOf(type.cast(view)!!)
        view is ViewGroup -> (0 until view.childCount).flatMap { viewsIn(view.getChildAt(it), type) }
        else -> emptyList()
    }

    private inline fun <reified T : View> shown(): List<T> = WindowInspector.getGlobalWindowViews().flatMap { viewsIn(it, T::class.java) }

    private fun textsIn(node: AccessibilityNodeInfo?): List<String> {
        if (node == null) return emptyList()
        val own = listOfNotNull(node.text?.toString(), node.contentDescription?.toString())
        return own + (0 until node.childCount).flatMap { textsIn(node.getChild(it)) }
    }

    private fun settle() {
        instrumentation.waitForIdleSync()
        Thread.sleep(500)
    }

    /** Nothing typed reached accessibility, though the panel's title did. */
    private fun assertNothingLeaked(title: String, typed: String) {
        val seen = events.toList()
        assertTrue("clicks reported: $seen", seen.none { it.startsWith("TYPE_VIEW_CLICKED") })
        // The whole of it: the main screen's own refreshes may carry digits.
        assertTrue("typing reported: $seen", seen.none { typed in it || '●' in it })
        val windows = automation.windows
        val texts = windows.flatMap { textsIn(it.root) }
        // The service does see the panel, so it would see what is typed if that leaked.
        assertTrue("panel not seen: $texts", title in texts)
        // The phone's keyboard labels its own keys, as it does for any field,
        // and screen readers rely on that; QuitLock's windows must not.
        val ours = windows.filter { it.type != AccessibilityWindowInfo.TYPE_INPUT_METHOD }.flatMap { textsIn(it.root) }
        assertTrue("key labels seen: $ours", ours.none { it.length == 1 && it[0].isDigit() })
        // Every window, the keyboard's too: what is typed shows nowhere.
        assertTrue("typed text seen: $texts", texts.none { t -> '●' in t || typed in t })
    }

    /**
     * Whether the phone's keyboard is on screen, as the window [view] is in
     * sees it (from API 30) and as an accessibility service does. The two
     * are reported apart, so a failure says which one missed it.
     */
    private fun keyboardSeen(view: View): Pair<Boolean?, Boolean> {
        var insets: Boolean? = null
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            instrumentation.runOnMainSync { insets = view.rootWindowInsets?.isVisible(WindowInsets.Type.ime()) == true }
        }
        return insets to automation.windows.any { it.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD }
    }

    /**
     * Polls [keyboardSeen] for up to [ms] until [shown] says the keyboard is
     * up. Returns whether it did, and what each signal said last.
     */
    private fun waitForKeyboard(view: View, ms: Long, shown: (insets: Boolean?, accessibility: Boolean) -> Boolean): Pair<Boolean, String> {
        val until = System.currentTimeMillis() + ms
        var seen = keyboardSeen(view)
        while (!shown(seen.first, seen.second) && System.currentTimeMillis() < until) {
            Thread.sleep(200)
            seen = keyboardSeen(view)
        }
        return shown(seen.first, seen.second) to "window insets: ${seen.first ?: "n/a below API 30"}, accessibility: ${seen.second}"
    }

    private fun main() = Intent(Device.context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    /**
     * Types [typed] the way a keyboard does, editing the field's text in
     * place, and checks the field draws a dot for each character and none of
     * them. A field that is not a password field, or whose dots do not follow
     * the text, fails here (docs/src/dev/platform-facts.md, item 30).
     */
    private fun assertTypedShowsAsDots(field: EditText, typed: String) {
        assertTrue("a password field", field.transformationMethod is PasswordTransformationMethod)
        instrumentation.runOnMainSync {
            field.text.clear()
            field.text.append(typed)
        }
        settle()
        var shown = ""
        instrumentation.runOnMainSync { shown = field.layout?.text?.toString().orEmpty() }
        assertEquals("what the field shows", SecretPad.DOT.toString().repeat(typed.length), shown)
    }

    /** Opens the panel for [kind] on the phone's keyboard, and returns its field. */
    private fun phoneKeyboardField(scenario: ActivityScenario<MainActivity>, kind: SecretKind): EditText {
        scenario.onActivity { SecretPad(it).ask("Keyboard test", null, kind) {} }
        settle()
        val field = shown<EditText>().singleOrNull()
        assertNotNull("the field is showing", field)
        return field!!
    }

    @Before
    fun setUp() {
        automation.serviceInfo = automation.serviceInfo.apply {
            flags = flags or AccessibilityServiceInfo.FLAG_INCLUDE_NOT_IMPORTANT_VIEWS or
                AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS
        }
        automation.setOnAccessibilityEventListener { e: AccessibilityEvent ->
            events += "${AccessibilityEvent.eventTypeToString(e.eventType)} ${e.className} ${e.text.joinToString("|")}"
        }
    }

    @After
    fun tearDown() {
        automation.setOnAccessibilityEventListener(null)
        if (Device.isOwner) SecretPad.blockCapture(Device.context, false)
    }

    @Test
    fun thePhonesKeyboardFieldHidesWhatIsTypedAndBlocksCapture() {
        ActivityScenario.launch<MainActivity>(main()).use { scenario ->
            val field = phoneKeyboardField(scenario, SecretKind.PIN)
            assertEquals(
                "a number pad that hides what is typed",
                InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_PASSWORD,
                field.inputType,
            )
            val window = field.rootView.layoutParams as WindowManager.LayoutParams
            assertTrue("the panel is marked secure", window.flags and WindowManager.LayoutParams.FLAG_SECURE != 0)
            // What the panel's own window sees, where it can tell.
            val (opened, how) = waitForKeyboard(field, 5_000) { insets, accessibility -> insets ?: accessibility }
            assertTrue("the phone's keyboard opened by itself ($how)", opened)
            if (Device.isOwner) assertTrue("capture blocked while open", Device.dpm.getScreenCaptureDisabled(Device.admin))

            events.clear()
            assertTypedShowsAsDots(field, "7319")
            assertNothingLeaked("Keyboard test", "7319")

            // Leaving the screen closes the panel, forgets what was typed and lifts the block.
            scenario.moveToState(Lifecycle.State.CREATED)
            settle()
            assertEquals("", field.text.toString())
            scenario.onActivity { assertEquals(null, it.openSecret) }
            if (Device.isOwner) assertFalse("capture allowed again", Device.dpm.getScreenCaptureDisabled(Device.admin))
            // Closing a screen that is not in front waits 45 s for nothing.
            scenario.moveToState(Lifecycle.State.RESUMED)
        }
    }

    @Test
    fun thePhonesKeyboardShowsAPasswordAsDots() {
        ActivityScenario.launch<MainActivity>(main()).use { scenario ->
            val field = phoneKeyboardField(scenario, SecretKind.PASSWORD)
            assertEquals(
                "a keyboard that hides what is typed",
                InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD,
                field.inputType,
            )
            events.clear()
            assertTypedShowsAsDots(field, "correct horse 42")
            assertNothingLeaked("Keyboard test", "correct horse 42")
        }
    }

    /**
     * A keyboard from the Play Store, say, is used like any other
     * (docs/src/dev/decisions.md, "The PIN panel uses the phone's keyboard (2026-12-26)").
     * This one types 7319 by itself.
     */
    @Test
    fun aDownloadedKeyboardTypesIntoThePanel() {
        Device.shell("pm install -t /data/local/tmp/quitlock-testapps/keyboard.apk").let { assertTrue(it, "Success" in it) }
        try {
            // Android learns of a new keyboard a moment after the install.
            val known = System.currentTimeMillis() + 10_000
            while (KEYBOARD !in Device.shell("ime list -a -s") && System.currentTimeMillis() < known) Thread.sleep(100)
            Device.shell("ime enable $KEYBOARD")
            Device.shell("ime set $KEYBOARD").let { assertTrue(it, "selected" in it) }
            ActivityScenario.launch<MainActivity>(main()).use { scenario ->
                var entered: String? = null
                scenario.onActivity { SecretPad(it).ask("Keyboard test", null, SecretKind.PIN) { typed -> entered = typed } }
                settle()
                val field = shown<EditText>().single()
                val (opened, how) = waitForKeyboard(field, 5_000) { insets, accessibility -> insets ?: accessibility }
                assertTrue("the downloaded keyboard opened by itself ($how)", opened)
                val until = System.currentTimeMillis() + 5_000
                while (field.text.isEmpty() && System.currentTimeMillis() < until) Thread.sleep(100)
                settle()
                assertNothingLeaked("Keyboard test", "7319")
                val ok = Device.context.getString(android.R.string.ok)
                instrumentation.runOnMainSync { shown<Button>().single { it.text.toString() == ok }.performClick() }
                assertEquals("what the keyboard typed", "7319", entered)
            }
        } finally {
            Device.shell("ime reset")
            Device.shell("pm uninstall ${KEYBOARD.substringBefore('/')}")
        }
    }

    private companion object {
        const val KEYBOARD = "org.quitlock.testapp.keyboard/.Keyboard"
    }
}
