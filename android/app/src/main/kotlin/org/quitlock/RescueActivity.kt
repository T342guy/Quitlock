package org.quitlock

import android.app.Activity
import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.view.Gravity
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.quitlock.core.BundleResult
import org.quitlock.core.Lifecycle
import org.quitlock.core.RePair
import org.quitlock.core.ResultCode
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.text.DateFormat
import java.util.Date

/**
 * Recovery (docs/src/design/enforcement.md, "When the app fails"): the ways
 * out, on a screen that does not depend on the main screen. The main screen
 * opens it when it fails to show or keeps crashing; long-pressing QuitLock's
 * icon opens it too.
 *
 * It shares as little as it can with the other screens: a plain Activity,
 * views built here, no base class. It goes through the same bundle processor
 * and teardown as everything else, so it can do nothing the other ways out
 * cannot: it lifts no protection by itself.
 */
class RescueActivity : Activity() {
    private val main = Handler(Looper.getMainLooper())
    private lateinit var column: LinearLayout
    private var busy = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            val pad = dp(20)
            setPadding(pad, pad, pad, pad)
        }
        setContentView(ScrollView(this).apply { addView(column) })
        show()
    }

    private fun dp(n: Int) = (n * resources.displayMetrics.density).toInt()

    private fun text(value: String, size: Float = 15f, bold: Boolean = false) = TextView(this).apply {
        text = value
        textSize = size
        if (bold) setTypeface(typeface, android.graphics.Typeface.BOLD)
        setTextIsSelectable(true)
        setPadding(0, dp(6), 0, dp(6))
    }.also { column.addView(it) }

    private fun button(label: String, action: () -> Unit) = Button(this).apply {
        text = label
        isAllCaps = false
        gravity = Gravity.CENTER
        setOnClickListener { if (!busy) action() }
    }.also { column.addView(it, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(8) }) }

    /** Run [work] off the main thread, then [then] on it. A failure becomes a message. */
    private fun <T> work(work: () -> T, then: (T) -> Unit) {
        busy = true
        Crashes.thread("quitlock-rescue") {
            val result = try {
                Result.success(work())
            } catch (t: Throwable) {
                Crashes.contained("quitlock-rescue", t)
                Result.failure(t)
            }
            main.post {
                busy = false
                if (isDestroyed) return@post
                result.fold(then) { message(getString(R.string.rescue_failed, it.javaClass.simpleName)) }
                show()
            }
        }.start()
    }

    private fun message(value: String) {
        if (isDestroyed) return
        AlertDialog.Builder(this).setMessage(value).setPositiveButton(android.R.string.ok, null).show()
    }

    /** Build the screen from what can still be read. Each part on its own: one failing leaves the rest. */
    private fun show() {
        column.removeAllViews()
        text(getString(R.string.rescue_title), 22f, bold = true)
        text(getString(R.string.rescue_intro))
        if (Crashes.mainScreenLooping(this)) text(getString(R.string.rescue_looping))

        val state = try {
            val core = Core.get(this)
            val enrolment = core.enforcer.store.load()
            State(core.enforcer.lifecycle, enrolment.deviceId?.toHex(), enrolment.awaitingReEnrolment)
        } catch (t: Throwable) {
            Crashes.contained("quitlock-rescue", t)
            null
        }
        if (state == null) {
            text(getString(R.string.rescue_unreadable))
        } else {
            text(getString(R.string.rescue_state, getString(
                when (state.lifecycle) {
                    Lifecycle.ARMED -> R.string.rescue_armed
                    Lifecycle.UNARMED -> R.string.rescue_unarmed
                    Lifecycle.NOT_OWNER -> R.string.rescue_not_owner
                }
            )))
            if (state.awaitingRePair) text(getString(R.string.rescue_awaiting_re_pair))
            state.deviceId?.let { text(getString(R.string.rescue_device_id, it)) }
        }

        button(getString(R.string.rescue_import)) { pickBundle() }
        if (state?.awaitingRePair == false && state.lifecycle != Lifecycle.NOT_OWNER) {
            button(getString(R.string.button_re_pair)) { confirmRePair() }
        }
        if (state?.lifecycle == Lifecycle.UNARMED) {
            button(getString(R.string.button_remove)) { removeUnarmed() }
        }
        if (state?.lifecycle == Lifecycle.ARMED && TesterOverride.hook != null) {
            button(getString(R.string.tester_override)) { askTesterCode() }
        }
        button(getString(R.string.rescue_leave_screen)) { open(LeaveActivity::class.java) }
        button(getString(R.string.rescue_try_main)) {
            Crashes.forgetMainScreen(this)
            open(MainActivity::class.java)
            finish()
        }

        val records = Crashes.records(this).takeLast(5).reversed()
        if (records.isNotEmpty()) {
            text(getString(R.string.rescue_problems), 15f, bold = true)
            val format = DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT)
            for (r in records) {
                val kind = getString(if (r.contained) R.string.rescue_contained else R.string.rescue_crash)
                text("${format.format(Date(r.timeMs))}  ·  $kind  ·  ${r.what.substringAfterLast('.')} (${r.thread})", 13f)
            }
        }
    }

    private class State(val lifecycle: Lifecycle, val deviceId: String?, val awaitingRePair: Boolean)

    private fun open(screen: Class<out Activity>) {
        try {
            startActivity(Intent(this, screen))
        } catch (t: Throwable) {
            message(getString(R.string.rescue_failed, t.javaClass.simpleName))
        }
    }

    // --- Ways out -----------------------------------------------------------

    private fun pickBundle() {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
        try {
            @Suppress("DEPRECATION")
            startActivityForResult(intent, PICK)
        } catch (e: ActivityNotFoundException) {
            message(getString(R.string.no_file_picker))
        }
    }

    @Deprecated("Deprecated in the platform, used to avoid an AndroidX dependency")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        @Suppress("DEPRECATION")
        super.onActivityResult(requestCode, resultCode, data)
        val uri = data?.data
        if (requestCode == PICK && resultCode == RESULT_OK && uri != null) importBundle(uri)
    }

    private fun importBundle(uri: Uri) {
        work({
            val bytes = try {
                contentResolver.openInputStream(uri)?.use { input ->
                    val out = ByteArrayOutputStream()
                    val buffer = ByteArray(8192)
                    while (out.size() <= MainActivity.MAX_IMPORT) {
                        val n = input.read(buffer)
                        if (n < 0) break
                        out.write(buffer, 0, n)
                    }
                    out.toByteArray()
                }
            } catch (e: IOException) {
                null
            } catch (e: SecurityException) {
                null
            }
            when {
                bytes == null -> getString(R.string.import_unreadable)
                bytes.size > MainActivity.MAX_IMPORT -> getString(R.string.import_too_large)
                // The same acceptance path a computer's connection uses.
                else -> describe(Core.get(this).processor.process(bytes))
            }
        }) { message(it) }
    }

    private fun describe(result: BundleResult): String = if (result.code == ResultCode.OK) {
        getString(
            when {
                result.waiting -> R.string.bundle_waiting
                result.delayed -> R.string.bundle_delayed
                else -> R.string.bundle_applied
            }
        )
    } else {
        getString(R.string.rescue_rejected, result.code.name.lowercase().replace('_', ' '))
    }

    private fun confirmRePair() {
        work({ Core.get(this).processor.rePairWaitMs() }) { wait -> showRePair(wait) }
    }

    private fun showRePair(wait: Long?) {
        AlertDialog.Builder(this)
            .setTitle(R.string.re_pair_title)
            .setMessage(
                // Whole hours, rounded up: this screen keeps to the plainest code.
                if (wait != null) getString(R.string.re_pair_message_partner, getString(R.string.duration_h, (wait + 3_599_999) / 3_600_000))
                else getString(R.string.re_pair_message)
            )
            .setPositiveButton(R.string.button_re_pair) { _, _ ->
                work({ Core.get(this).processor.requestRePair() }) { result ->
                    message(
                        when (result) {
                            RePair.Ready -> getString(R.string.rescue_re_pair_ready)
                            is RePair.Waiting -> getString(R.string.rescue_re_pair_waiting)
                            RePair.Busy -> getString(R.string.why_pending)
                        }
                    )
                }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    private fun removeUnarmed() {
        AlertDialog.Builder(this)
            .setTitle(R.string.remove_title)
            .setMessage(R.string.remove_message)
            .setPositiveButton(R.string.button_remove) { _, _ -> remove { Core.get(this).teardown() } }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    private fun askTesterCode() {
        val hook = TesterOverride.hook ?: return
        val field = EditText(this).apply {
            hint = getString(R.string.tester_override_hint)
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
            isSingleLine = true
        }
        AlertDialog.Builder(this)
            .setTitle(R.string.tester_override)
            .setMessage(R.string.tester_override_message)
            .setView(field)
            .setPositiveButton(R.string.button_remove) { _, _ ->
                val typed = field.text.toString()
                remove { hook.removeNow(this, typed) }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    /** Null from [removal]: the tester code was wrong. */
    private fun remove(removal: () -> Enforcer.Result?) {
        work(removal) { result ->
            when (result) {
                null -> message(getString(R.string.tester_override_wrong))
                Enforcer.Result.Ok -> offerUninstall()
                is Enforcer.Result.Failed -> message(getString(R.string.remove_failed, result.detail ?: result.reason.name.lowercase()))
            }
        }
    }

    private fun offerUninstall() {
        try {
            startActivity(Intent(Intent.ACTION_DELETE, Uri.fromParts("package", packageName, null)))
        } catch (e: ActivityNotFoundException) {
            message(getString(R.string.uninstall_by_hand))
        }
    }

    private companion object {
        const val PICK = 1
    }
}
