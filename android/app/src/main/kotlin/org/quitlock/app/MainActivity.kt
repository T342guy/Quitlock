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
import org.quitlock.core.BundleResult
import org.quitlock.core.Json
import org.quitlock.core.Lifecycle
import org.quitlock.core.Pending
import org.quitlock.core.PendingKind
import org.quitlock.core.ResultCode
import org.quitlock.core.SessionServer
import java.util.concurrent.Executors

/**
 * The whole phone UI (spec section 10). It always shows the current state
 * and any running countdown, and there is no way to hide it.
 */
class MainActivity : Activity() {
    private lateinit var core: Core
    private lateinit var enforcer: Enforcer
    private val worker = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    private lateinit var stateView: TextView
    private lateinit var detailView: TextView
    private lateinit var checkView: TextView
    private lateinit var sessionView: TextView
    private lateinit var connectButton: Button
    private lateinit var importButton: Button
    private lateinit var pendingView: TextView
    private lateinit var cancelButton: Button
    private lateinit var armButton: Button
    private lateinit var exitButton: Button
    private lateinit var replaceKeysButton: Button
    private lateinit var removeButton: Button
    private var busy = false

    /** The pending action as last read by the background tick. */
    private var pending: Pending? = null
    private var ticking = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        core = Core.get(this)
        enforcer = core.enforcer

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
        pendingView = text(16f, bold = true)
        cancelButton = button(R.string.button_cancel_pending, ::confirmCancel)
        sessionView = text(14f)
        connectButton = button(R.string.button_connect, ::toggleSession)
        importButton = button(R.string.button_import, ::pickBundle)
        armButton = button(R.string.button_arm, ::confirmArm)
        exitButton = button(R.string.button_exit) {
            confirmKeyless(R.string.exit_title, R.string.exit_message) { core.processor.requestKeylessExit() }
        }
        replaceKeysButton = button(R.string.button_replace_keys) {
            confirmKeyless(R.string.replace_title, R.string.replace_message) { core.processor.requestKeyReplacement() }
        }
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
            tick()
            main.postDelayed(this, REFRESH_MS)
        }
    }

    /**
     * Off the main thread: bring the countdown up to date, and if its delay
     * has passed, apply the action. Then show the result.
     */
    private fun tick() {
        if (ticking || busy) return
        ticking = true
        worker.execute {
            val applied = try {
                core.processor.runDue()
            } catch (e: RuntimeException) {
                null
            }
            val current = core.engine.current()
            main.post {
                ticking = false
                if (isDestroyed) return@post
                pending = current
                render()
                if (applied != null) {
                    runSelfCheck()
                    // A completed exit has already torn everything down.
                    if (applied.kind == PendingKind.EXIT || applied.kind == PendingKind.KEYLESS_EXIT) offerUninstall()
                }
            }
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
            Lifecycle.ARMED -> getString(
                R.string.detail_armed,
                enforcer.store.load().mode,
                enforcer.config.delayTier.wire,
                enforcer.config.dnsHost,
            )
        } + (enforcer.store.lastUpdateError?.let { "\n\n" + getString(R.string.update_failed, it) } ?: "")
        if (lifecycle != Lifecycle.ARMED && !busy) checkView.visibility = View.GONE

        val waiting = pending?.takeIf { lifecycle == Lifecycle.ARMED }
        pendingView.visibility = if (waiting == null) View.GONE else View.VISIBLE
        cancelButton.visibility = pendingView.visibility
        cancelButton.isEnabled = !busy
        if (waiting != null) {
            val what = when (waiting.kind) {
                PendingKind.CONFIG -> getString(R.string.pending_config)
                PendingKind.KEY_ADD -> getString(R.string.pending_key_add)
                PendingKind.KEY_REMOVE -> getString(R.string.pending_key_remove)
                PendingKind.EXIT, PendingKind.KEYLESS_EXIT -> getString(R.string.pending_exit)
                PendingKind.KEY_REPLACEMENT -> getString(R.string.pending_key_replacement)
                PendingKind.UPDATE ->
                    getString(R.string.pending_update, (waiting.data["version"] as? Json.Str)?.value ?: "?")
            }
            pendingView.text = getString(R.string.pending_countdown, what, duration(waiting.countdown.remainingMs))
        }

        val remaining = sessions.remainingMs
        sessionView.visibility = if (remaining == null) View.GONE else View.VISIBLE
        if (remaining != null) {
            val seconds = (remaining + 999) / 1000
            sessionView.text = getString(R.string.session_open, "%d:%02d".format(seconds / 60, seconds % 60))
        }
        connectButton.setText(if (remaining == null) R.string.button_connect else R.string.button_disconnect)
        connectButton.isEnabled = !busy
        // Bundles mean nothing to a phone that is not device owner.
        importButton.visibility = if (lifecycle == Lifecycle.NOT_OWNER) View.GONE else View.VISIBLE
        importButton.isEnabled = !busy

        armButton.visibility = if (lifecycle == Lifecycle.UNARMED) View.VISIBLE else View.GONE
        armButton.isEnabled = enforcer.canArm && !busy

        // The keyless ways out exist in every mode while armed (invariant 2).
        // Only one loosening action can wait at a time.
        val keyless = if (lifecycle == Lifecycle.ARMED) View.VISIBLE else View.GONE
        exitButton.visibility = keyless
        replaceKeysButton.visibility = keyless
        exitButton.isEnabled = waiting == null && !busy
        replaceKeysButton.isEnabled = waiting == null && !busy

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
            val suspended = enforcer.apps.suspendedApps()
            main.post {
                if (isDestroyed || enforcer.lifecycle != Lifecycle.ARMED) return@post
                checkView.visibility = View.VISIBLE
                checkView.text = (if (problems.isEmpty()) getString(R.string.check_ok)
                else getString(R.string.check_failed) + problems.joinToString("") { "\n• $it" }) +
                    describeSuspended(suspended)
            }
        }
    }

    private val sessions: SessionManager get() = SessionManager.get(this)

    /** The apps QuitLock has suspended and why, so the user knows what to allow in the config. */
    private fun describeSuspended(suspended: Map<String, org.quitlock.core.AppRules.Reason>): String {
        if (suspended.isEmpty()) return ""
        return "\n\n" + getString(R.string.apps_suspended) + suspended.entries.sortedBy { it.key }.joinToString("") { (name, why) ->
            "\n• $name (" + getString(
                when (why) {
                    org.quitlock.core.AppRules.Reason.BLOCKLIST -> R.string.why_app_blocklist
                    org.quitlock.core.AppRules.Reason.BROWSER -> R.string.why_app_browser
                    org.quitlock.core.AppRules.Reason.UNTRUSTED_SOURCE -> R.string.why_app_source
                    org.quitlock.core.AppRules.Reason.NEEDS_APPROVAL -> R.string.why_app_approval
                }
            ) + ")"
        }
    }

    /** "2 d 3 h", "23 h 59 min", "4 min 10 s": two units, rounded up so it never shows zero early. */
    private fun duration(ms: Long): String {
        val seconds = (ms + 999) / 1000
        val (d, h, m) = Triple(seconds / 86_400, seconds % 86_400 / 3600, seconds % 3600 / 60)
        return when {
            d > 0 -> "$d d $h h"
            h > 0 -> "$h h $m min"
            else -> "$m min ${seconds % 60} s"
        }
    }

    /** Cancelling a pending action is instant and needs no key. */
    private fun confirmCancel() {
        AlertDialog.Builder(this)
            .setMessage(R.string.cancel_pending_message)
            .setPositiveButton(R.string.button_cancel_pending) { _, _ ->
                worker.execute {
                    core.engine.cancel()
                    val current = core.engine.current()
                    main.post {
                        pending = current
                        if (!isDestroyed) render()
                    }
                }
            }
            .setNegativeButton(R.string.keep, null)
            .show()
    }

    /** Request exit and Request key replacement: no key, but the keyless delay. */
    private fun confirmKeyless(title: Int, message: Int, start: () -> Pending?) {
        AlertDialog.Builder(this)
            .setTitle(title)
            .setMessage(getString(message, duration(core.keylessDelayMs)))
            .setPositiveButton(title) { _, _ ->
                worker.execute {
                    val started = start()
                    val current = core.engine.current()
                    main.post {
                        if (isDestroyed) return@post
                        pending = current
                        render()
                        if (started == null) message(getString(R.string.why_pending))
                    }
                }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    /** Connect to PC and Disconnect. A session can only be opened here, by hand. */
    private fun toggleSession() {
        val opening = sessions.remainingMs == null
        worker.execute {
            val error = try {
                if (opening) sessions.open() else sessions.close()
                null
            } catch (e: java.io.IOException) {
                e.message ?: e.toString()
            }
            main.post {
                if (isDestroyed) return@post
                render()
                if (error != null) message(getString(R.string.session_failed, error))
            }
        }
    }

    /** File fallback: the system file picker, so no storage permission is needed. */
    private fun pickBundle() {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
        @Suppress("DEPRECATION") // The platform API; avoids an AndroidX dependency.
        startActivityForResult(intent, REQUEST_IMPORT)
    }

    @Deprecated("Deprecated in the platform, used to avoid an AndroidX dependency")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        @Suppress("DEPRECATION")
        super.onActivityResult(requestCode, resultCode, data)
        val uri = data?.data
        if (requestCode != REQUEST_IMPORT || resultCode != RESULT_OK || uri == null) return
        worker.execute {
            val text = try {
                val bytes = contentResolver.openInputStream(uri)?.use { readUpTo(it, MAX_IMPORT + 1) }
                when {
                    bytes == null -> getString(R.string.import_unreadable)
                    bytes.size > MAX_IMPORT -> getString(R.string.import_too_large)
                    // The same acceptance path a session uses.
                    else -> describe(core.processor.process(bytes))
                }
            } catch (e: java.io.IOException) {
                getString(R.string.import_unreadable)
            } catch (e: SecurityException) {
                getString(R.string.import_unreadable)
            }
            main.post {
                if (isDestroyed) return@post
                render()
                message(text)
            }
        }
    }

    /** Read at most [limit] bytes. (InputStream.readNBytes needs API 33.) */
    private fun readUpTo(input: java.io.InputStream, limit: Int): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        val buffer = ByteArray(8192)
        while (out.size() < limit) {
            val n = input.read(buffer, 0, minOf(buffer.size, limit - out.size()))
            if (n < 0) break
            out.write(buffer, 0, n)
        }
        return out.toByteArray()
    }

    private fun describe(result: BundleResult): String {
        val why = when (result.code) {
            ResultCode.OK -> return getString(if (result.delayed) R.string.bundle_delayed else R.string.bundle_applied)
            ResultCode.MALFORMED -> R.string.why_malformed
            ResultCode.UNSUPPORTED_VERSION, ResultCode.UNSUPPORTED_TYPE -> R.string.why_unsupported
            ResultCode.MISSING_SIGNATURE, ResultCode.UNKNOWN_KEY, ResultCode.BAD_SIGNATURE -> R.string.why_signature
            ResultCode.WRONG_DEVICE -> R.string.why_wrong_device
            ResultCode.EXPIRED -> R.string.why_expired
            ResultCode.STALE_SEQUENCE, ResultCode.SEQUENCE_IN_FUTURE -> R.string.why_sequence
            ResultCode.WRONG_STATE, ResultCode.NOT_PERMITTED -> R.string.why_state
            ResultCode.INSUFFICIENT_SIGNATURES -> R.string.why_signers
            ResultCode.INVALID_CONFIG -> R.string.why_config
            ResultCode.PENDING_ACTION_EXISTS -> R.string.why_pending
            ResultCode.APK_MISMATCH -> R.string.why_apk_mismatch
            ResultCode.APK_REJECTED -> R.string.why_apk_rejected
        }
        return getString(R.string.bundle_rejected, result.code.wire, getString(why))
    }

    private fun message(text: String) {
        AlertDialog.Builder(this).setMessage(text).setPositiveButton(android.R.string.ok, null).show()
    }

    private fun confirmArm() {
        val word = getString(R.string.arm_word)
        val input = EditText(this).apply {
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS
            isSingleLine = true
        }
        val dialog = AlertDialog.Builder(this)
            .setTitle(R.string.arm_title)
            .setMessage(getString(R.string.arm_summary, enforcer.config.dnsHost, enforcer.config.delayTier.wire, word))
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
        Enforcer.Reason.DNS_NOT_SERVING -> getString(R.string.dns_error_not_serving)
        Enforcer.Reason.DNS_SETTING_FAILED -> getString(R.string.dns_error_setting) + (failure.detail?.let { " ($it)" } ?: "")
        Enforcer.Reason.DNS_INVALID_HOST -> getString(R.string.dns_error_invalid)
        Enforcer.Reason.NO_CHROME -> getString(R.string.error_no_chrome)
        else -> failure.reason.name
    }

    /** Only after teardown has finished and device owner is cleared. */
    private fun offerUninstall() {
        if (enforcer.isDeviceOwner) return
        startActivity(Intent(Intent.ACTION_DELETE, Uri.fromParts("package", packageName, null)))
    }

    private companion object {
        const val REFRESH_MS = 1000L
        const val REQUEST_IMPORT = 1

        /** The largest envelope, plus the APK an update carries after it. */
        const val MAX_IMPORT = (1 shl 20) + 1024 + SessionServer.MAX_APK
    }
}
