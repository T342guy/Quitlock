package dev.t342.quitlock

import android.accessibilityservice.AccessibilityServiceInfo
import android.content.Intent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.inspector.WindowInspector
import android.widget.Button
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import dev.t342.quitlock.core.SecretKind
import java.util.concurrent.CopyOnWriteArrayList

/**
 * The secret keypad as an accessibility service sees it, when that service
 * asks to see views marked not important too (docs/src/dev/platform-facts.md, item 19): no key
 * labels, nothing typed, no clicks.
 */
@RunWith(AndroidJUnit4::class)
class SecretPadTest {

    private fun buttonsIn(view: View): List<Button> = when (view) {
        is Button -> listOf(view)
        is ViewGroup -> (0 until view.childCount).flatMap { buttonsIn(view.getChildAt(it)) }
        else -> emptyList()
    }

    private fun textsIn(node: AccessibilityNodeInfo?): List<String> {
        if (node == null) return emptyList()
        val own = listOfNotNull(node.text?.toString(), node.contentDescription?.toString())
        return own + (0 until node.childCount).flatMap { textsIn(node.getChild(it)) }
    }

    @Test
    fun keysAndWhatIsTypedAreHiddenFromAccessibilityServices() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val automation = instrumentation.uiAutomation
        automation.serviceInfo = automation.serviceInfo.apply {
            flags = flags or AccessibilityServiceInfo.FLAG_INCLUDE_NOT_IMPORTANT_VIEWS or
                AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS
        }
        val events = CopyOnWriteArrayList<String>()
        automation.setOnAccessibilityEventListener { e: AccessibilityEvent ->
            events += "${AccessibilityEvent.eventTypeToString(e.eventType)} ${e.className} ${e.text.joinToString("|")}"
        }
        try {
            val intent = Intent(Device.context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            ActivityScenario.launch<MainActivity>(intent).use { scenario ->
                scenario.onActivity { SecretPad(it).ask("Keypad test", null, SecretKind.PIN) {} }
                instrumentation.waitForIdleSync()
                Thread.sleep(500)
                val keys = WindowInspector.getGlobalWindowViews().flatMap { buttonsIn(it) }
                    .filter { it.text.length == 1 && it.text[0].isDigit() }
                assertEquals("the keypad is showing", 10, keys.size)

                events.clear()
                instrumentation.runOnMainSync {
                    keys.first { it.text == "7" }.performClick()
                    keys.first { it.text == "3" }.performClick()
                }
                instrumentation.waitForIdleSync()
                Thread.sleep(500)

                val seen = events.toList()
                assertTrue("clicks reported: $seen", seen.none { it.startsWith("TYPE_VIEW_CLICKED") })
                assertTrue("typing reported: $seen", seen.none { '7' in it || '3' in it || '●' in it })

                val texts = automation.windows.flatMap { textsIn(it.root) }
                // The service does see the dialog, so it would see the keys if they leaked.
                assertTrue("dialog not seen: $texts", "Keypad test" in texts)
                assertTrue("key labels seen: $texts", texts.none { it.length == 1 && it[0].isDigit() })
                assertTrue("typed text seen: $texts", texts.none { '●' in it })
            }
        } finally {
            automation.setOnAccessibilityEventListener(null)
        }
    }
}
