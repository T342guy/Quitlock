package org.quitlock.app

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.graphics.Typeface
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.quitlock.core.Lifecycle
import java.util.concurrent.Executors

/**
 * The whole phone UI: status, Arm and Remove. It always shows the current
 * state, and there is no way to hide it.
 */
class MainActivity : Activity() {
    private lateinit var enforcer: Enforcer
    private val worker = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    private lateinit var stateView: TextView
    private lateinit var detailView: TextView
    private lateinit var checkView: TextView
    private lateinit var armButton: Button
    private lateinit var removeButton: Button
    private var busy = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enforcer = Enforcer(this)

        val pad = (16 * resources.displayMetrics.density).toInt()
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(pad, pad, pad, pad)
            fitsSystemWindows = true
        }
        fun text(size: Float, bold: Boolean = false) = TextView(this).apply {
            textSize = size
            if (bold) setTypeface(typeface, Typeface.BOLD)
            setPadding(0, 0, 0, pad)
            column.addView(this, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }
        fun button(label: Int, onClick: () -> Unit) = Button(this).apply {
            setText(label)
            setOnClickListener { onClick() }
            column.addView(this, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }

        if (BuildConfig.DEBUG) text(14f, bold = true).setText(R.string.dev_banner)
        stateView = text(28f, bold = true)
        detailView = text(16f)
        checkView = text(14f)
        armButton = button(R.string.button_arm, ::confirmArm)
        removeButton = button(R.string.button_remove, ::confirmRemove)

        setContentView(ScrollView(this).apply { addView(column) })
    }

    /**
     * The state can change while the screen is showing, for example when the
     * computer makes the app device owner, so the display is refreshed on a timer.
     */
    private val refresh = object : Runnable {
        override fun run() {
            render()
            main.postDelayed(this, REFRESH_MS)
        }
    }

    override fun onResume() {
        super.onResume()
        refresh.run()
        runSelfCheck()
    }

    override fun onPause() {
        main.removeCallbacks(refresh)
        super.onPause()
    }

    override fun onDestroy() {
        worker.shutdown()
        super.onDestroy()
    }

    private fun render() {
        val lifecycle = enforcer.lifecycle
        stateView.setText(
            when (lifecycle) {
                Lifecycle.NOT_OWNER -> R.string.state_not_owner
                Lifecycle.UNARMED -> R.string.state_unarmed
                Lifecycle.ARMED -> R.string.state_armed
            }
        )
        detailView.text = when (lifecycle) {
            Lifecycle.NOT_OWNER -> getString(R.string.detail_not_owner)
            Lifecycle.UNARMED -> getString(R.string.detail_unarmed) +
                if (enforcer.canArm) "" else "\n\n" + getString(R.string.arm_needs_enrolment)
            Lifecycle.ARMED -> getString(R.string.detail_armed, enforcer.store.dnsHost)
        }
        if (lifecycle != Lifecycle.ARMED && !busy) checkView.visibility = View.GONE

        armButton.visibility = if (lifecycle == Lifecycle.UNARMED) View.VISIBLE else View.GONE
        armButton.isEnabled = enforcer.canArm && !busy

        // Remove now: when UNARMED in every build; when ARMED only if this
        // build has the dev hook, which a release build does not.
        val removable = lifecycle == Lifecycle.UNARMED || (lifecycle == Lifecycle.ARMED && DevRemoval.hook != null)
        removeButton.visibility = if (removable) View.VISIBLE else View.GONE
        removeButton.isEnabled = !busy
    }

    private fun runSelfCheck() {
        if (enforcer.lifecycle != Lifecycle.ARMED || busy) return
        worker.execute {
            val problems = enforcer.selfCheck()
            main.post {
                if (isDestroyed || enforcer.lifecycle != Lifecycle.ARMED) return@post
                checkView.visibility = View.VISIBLE
                checkView.text = if (problems.isEmpty()) getString(R.string.check_ok)
                else getString(R.string.check_failed) + problems.joinToString("") { "\n• $it" }
            }
        }
    }

    private fun confirmArm() {
        val word = getString(R.string.arm_word)
        val input = EditText(this).apply {
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS
            isSingleLine = true
        }
        val dialog = AlertDialog.Builder(this)
            .setTitle(R.string.arm_title)
            .setMessage(getString(R.string.arm_summary, enforcer.store.dnsHost, word))
            .setView(input)
            .setPositiveButton(R.string.button_arm) { _, _ -> run(R.string.arm_working, R.string.arm_failed) { enforcer.arm() } }
            .setNegativeButton(R.string.cancel, null)
            .show()
        val confirm = dialog.getButton(AlertDialog.BUTTON_POSITIVE)
        confirm.isEnabled = false
        input.addTextChangedListener(object : TextWatcher {
            override fun afterTextChanged(s: Editable?) {
                confirm.isEnabled = s?.toString()?.trim() == word
            }
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) = Unit
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) = Unit
        })
    }

    private fun confirmRemove() {
        AlertDialog.Builder(this)
            .setTitle(R.string.remove_title)
            .setMessage(R.string.remove_message)
            .setPositiveButton(R.string.button_remove) { _, _ ->
                run(R.string.remove_working, R.string.remove_failed, onSuccess = ::offerUninstall) {
                    val hook = DevRemoval.hook
                    if (enforcer.lifecycle == Lifecycle.ARMED && hook != null) hook.removeNow(this) else enforcer.teardown()
                }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    /** Run a policy action off the main thread and report the outcome. */
    private fun run(working: Int, failed: Int, onSuccess: () -> Unit = {}, action: () -> Enforcer.Result) {
        busy = true
        render()
        checkView.visibility = View.VISIBLE
        checkView.setText(working)
        worker.execute {
            val result = try {
                action()
            } catch (e: RuntimeException) {
                Enforcer.Result.Failed(Enforcer.Reason.DNS_SETTING_FAILED, e.toString())
            }
            main.post {
                busy = false
                if (isDestroyed) return@post
                checkView.visibility = View.GONE
                render()
                when (result) {
                    Enforcer.Result.Ok -> {
                        onSuccess()
                        runSelfCheck()
                    }
                    is Enforcer.Result.Failed -> AlertDialog.Builder(this)
                        .setMessage(getString(failed, describe(result)))
                        .setPositiveButton(android.R.string.ok, null)
                        .show()
                }
            }
        }
    }

    private fun describe(failure: Enforcer.Result.Failed): String = when (failure.reason) {
        Enforcer.Reason.DNS_SETTING_FAILED -> getString(R.string.dns_error_setting) + (failure.detail?.let { " ($it)" } ?: "")
        Enforcer.Reason.DNS_INVALID_HOST -> getString(R.string.dns_error_invalid)
        else -> failure.reason.name
    }

    /** Only after teardown has finished and device owner is cleared. */
    private fun offerUninstall() {
        if (enforcer.isDeviceOwner) return
        startActivity(Intent(Intent.ACTION_DELETE, Uri.fromParts("package", packageName, null)))
    }

    private companion object {
        const val REFRESH_MS = 1000L
    }
}
