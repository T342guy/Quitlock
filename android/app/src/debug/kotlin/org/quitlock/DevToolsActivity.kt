package org.quitlock

import android.app.AlertDialog
import android.content.Intent
import android.graphics.Typeface
import android.os.Bundle
import android.os.SystemClock
import android.text.InputType
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import org.quitlock.core.Config
import org.quitlock.core.EventLog
import org.quitlock.core.Json
import org.quitlock.core.fingerprint

/**
 * Dev builds only: look inside the app and move its clocks along
 * (docs/src/dev/testing.md, "Developer tools"). In the debug source set, so
 * none of it is compiled into a release build. It shows no phone secret or
 * hash, only which kind each person has.
 */
class DevToolsActivity : QuitLockActivity() {
    private lateinit var stateText: TextView
    private lateinit var logSummary: TextView
    private lateinit var logText: TextView
    private var logFilter: String? = null

    private val enforcer get() = core.enforcer
    private val store get() = enforcer.store
    private val links get() = Links.get(this)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val column = screen(getString(R.string.dev_tools), back = true)
        column.addView(text("DEV BUILD. Not for real use: it can be removed instantly.", 13f, R.color.danger).apply { setPadding(dp(4), 0, dp(4), dp(12)) })

        val state = card(column)
        state.addView(sectionTitle("State"))
        stateText = mono()
        state.addView(stateText)
        button(state, "Refresh", Style.SECONDARY, ::refreshState)

        val time = card(column, accent = R.color.pending)
        time.addView(sectionTitle("Time and delays"))
        action(time, "Finish the countdown now") {
            val pending = core.engine.current() ?: return@action "Nothing is counting down."
            store.savePending(pending.copy(countdown = pending.countdown.copy(remainingMs = 0)))
            val applied = core.processor.runDue()
            enforcer.selfCheck()
            "Applied: ${applied?.kind?.wire ?: "nothing"}"
        }
        action(time, "Shorten the countdown to 1 minute") {
            val pending = core.engine.current() ?: return@action "Nothing is counting down."
            store.savePending(
                pending.copy(
                    countdown = pending.countdown.copy(
                        remainingMs = minOf(60_000L, pending.countdown.remainingMs),
                        wallMs = System.currentTimeMillis(),
                        elapsedMs = SystemClock.elapsedRealtime(),
                    )
                )
            )
            "${pending.kind.wire}: ${duration(core.engine.current()?.countdown?.remainingMs ?: 0)} left"
        }
        action(time, "Expire the waiting change") {
            val e = store.load()
            if (e.waiting == null) return@action "Nothing is waiting."
            store.save(e.copy(waiting = null))
            Events.get(this).record("waiting", mapOf("step" to Json.Str("expired")))
            "Dropped the waiting change."
        }
        action(time, "End the partner-ready window") {
            val e = store.load()
            val ready = e.partnerReady ?: return@action "Not waiting for a partner key."
            store.save(e.copy(partnerReady = ready.copy(remainingMs = 0)))
            core.processor.runDue()
            "Ended."
        }
        action(time, "Clear phone-secret lockouts") {
            val e = store.load()
            store.save(e.copy(lockouts = emptyMap()))
            "Cleared ${e.lockouts.size}."
        }

        val actions = card(column)
        actions.addView(sectionTitle("Actions"))
        action(actions, "Run the self-check") { enforcer.selfCheck().ifEmpty { listOf("All clear.") }.joinToString("\n") }
        action(actions, "Look for drift (read-only)") { enforcer.drift().ifEmpty { listOf("No drift.") }.joinToString("\n") }
        action(actions, "Re-apply policy") { "applyConfigChange: ${enforcer.applyConfigChange()}" }
        action(actions, "Run upkeep") { "Applied: ${core.upkeep()?.kind?.wire ?: "nothing"}" }
        action(actions, "Open an attached accessory") {
            links.accessory(null)
            "Done."
        }
        action(actions, "Listen for adb (as the CLI's wake-up does)") {
            links.wake()
            "Listening for ${Links.IDLE_MS / 1000} s."
        }
        action(actions, "Clear the update error") {
            store.lastUpdateError = null
            "Cleared."
        }
        action(actions, "Show the hello a computer gets") { pretty(links.helloForInspection()) }
        button(actions, "Crash the app now (tests the crash dump)", Style.DANGER) {
            // Off the main thread, so it does not count towards the main
            // screen's crash loop (Crashes.mainScreenLooping) and open recovery.
            Thread({ throw IllegalStateException("crash requested from the developer tools") }, "dev-crash").start()
        }

        liveLogs(column)

        val log = card(column)
        log.addView(sectionTitle("Event log"))
        logSummary = text("", 14f, R.color.text).apply { setPadding(0, dp(6), 0, 0) }
        log.addView(logSummary)
        button(log, "Filter by kind", Style.SECONDARY, ::chooseFilter)
        button(log, "Share as text", Style.SECONDARY) {
            background({ Events.lines(this).joinToString("\n") }) { all ->
                val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, all)
                startActivity(Intent.createChooser(send, "QuitLock event log"))
            }
        }
        logText = mono()
        log.addView(logText)
    }

    override fun onResume() {
        super.onResume()
        refreshState()
        refreshLog()
    }

    /** Send the log to tracemark-server on a computer ([LogStream]). */
    private fun liveLogs(column: LinearLayout) {
        val card = card(column)
        card.addView(sectionTitle("Live logs"))
        card.addView(text("Sends the log to tracemark-server on your computer, on the same network: tracemark-server --host 0.0.0.0 --token <token>. Over USB instead: adb reverse tcp:4318 tcp:4318, then http://127.0.0.1:4318.", 13f, R.color.text_muted))
        val endpoint = field("http://192.168.1.20:4318", InputType.TYPE_TEXT_VARIATION_URI)
        val token = field("Token (optional)", InputType.TYPE_TEXT_VARIATION_PASSWORD)
        card.addView(endpoint)
        card.addView(token)
        action(card, "Start") { LogStream.start(this, endpoint.text.toString(), token.text.toString()) }
        action(card, "Stop") { LogStream.stop(this) }
        action(card, "Status") { LogStream.status(this) }
    }

    private fun field(hint: String, variation: Int) = EditText(this).apply {
        this.hint = hint
        isSingleLine = true
        inputType = InputType.TYPE_CLASS_TEXT or variation
    }

    private fun mono() = text("", 12f, R.color.text).apply {
        typeface = Typeface.MONOSPACE
        setTextIsSelectable(true)
        setPadding(0, dp(8), 0, 0)
    }

    /** A button that runs [work] on the worker and shows what it returns. */
    private fun action(parent: LinearLayout, label: String, work: () -> String) {
        button(parent, label, Style.SECONDARY) {
            background(work, markBusy = true) { result ->
                AlertDialog.Builder(this).setTitle(label).setMessage(result).setPositiveButton(android.R.string.ok, null).show()
                // Only here, not in afterWork: the refreshes are background
                // work too, so refreshing after every job never stops.
                refreshState()
                refreshLog()
            }
        }
    }

    private fun refreshState() {
        background({ readState() }) { stateText.text = it }
    }

    private fun readState(): String = buildString {
        val e = store.load()
        fun line(label: String, value: Any?) = appendLine("${label.padEnd(18)} $value")
        line("lifecycle", enforcer.lifecycle)
        line("device owner", enforcer.isDeviceOwner)
        line("armed flag", store.armed)
        line("keeps adb off", enforcer.keepsAdbOff)
        line("can arm", enforcer.canArm)
        line("battery exempt", Battery.exempt(this@DevToolsActivity))
        appendLine()
        line("device id", e.deviceId?.toHex())
        e.ownerKeys.forEach { line("owner key", fingerprint(it)) }
        line("partner keys", e.partnerKeys.joinToString(", ") { fingerprint(it) }.ifEmpty { null })
        line("rule", e.ruleInForce?.let { "${it.delayed}/${it.atOnce}/${it.tighten}" })
        line("mode", e.mode)
        line("last seq", e.lastSeq)
        line("awaiting re-pair", e.awaitingReEnrolment)
        line("owner secret", e.ownerSecret?.kind?.wire)
        line("partner secret", e.partnerSecret?.kind?.wire)
        line("lockouts", e.lockouts.entries.joinToString { "${it.key.wire}: ${it.value.failures}" })
        line("secret allow", e.secretAllow.keys.joinToString { it.wire })
        line("partner ready", e.partnerReady?.remainingMs?.let { "${it / 1000} s" })
        appendLine()
        val pending = core.engine.current()
        line("pending", pending?.let { "${it.kind.wire}, ${it.countdown.remainingMs / 1000} s of ${it.totalMs / 1000} s, boot ${it.countdown.bootCount}" })
        line("waiting", e.waiting?.let { w -> "approved by " + w.phoneApprovals.keys.joinToString { it.wire } })
        line("update error", store.lastUpdateError)
        appendLine()
        links.inspect().forEach { (label, value) -> line("link $label", value) }
        DebugWindow.get(this@DevToolsActivity).inspect().forEach { (label, value) -> line("debugging $label", value) }
        appendLine()
        appendLine("config in force:")
        append(e.config?.let { pretty(it) } ?: "  none")
        appendLine()
        if (e.config != null && Config.parse(e.config!!) == null) appendLine("  (does not parse!)")
    }

    private fun refreshLog() {
        val filter = logFilter
        background({
            val lines = Events.lines(this)
            val broken = EventLog.verify(lines)
            val shown = lines.asReversed()
                .filter { filter == null || it.contains("\"kind\":\"$filter\"") }
                .take(SHOWN)
            Triple(lines.size, broken, shown)
        }) { (count, broken, shown) ->
            logSummary.text = "$count entries; chain " +
                (if (broken == null) "unbroken" else "BROKEN at line $broken") +
                (filter?.let { "; showing $it" } ?: "") + "; newest first, up to $SHOWN"
            logText.text = shown.joinToString("\n\n")
        }
    }

    private fun chooseFilter() {
        background({
            Events.lines(this).mapNotNull { line ->
                ((org.quitlock.core.CanonicalJson.parse(line.toByteArray()) as? Json.Obj)?.get("kind") as? Json.Str)?.value
            }.distinct().sorted()
        }) { kinds ->
            val options = listOf("(all)") + kinds
            AlertDialog.Builder(this)
                .setTitle("Show")
                .setItems(options.toTypedArray()) { _, which ->
                    logFilter = if (which == 0) null else options[which]
                    refreshLog()
                }
                .show()
        }
    }

    /** Indented JSON, for reading. */
    private fun pretty(value: Json, indent: String = ""): String = when (value) {
        is Json.Obj -> if (value.fields.isEmpty()) "{}" else value.fields.entries.joinToString(",\n", "{\n", "\n$indent}") { (k, v) ->
            "$indent  \"$k\": " + pretty(v, "$indent  ")
        }
        is Json.Arr -> if (value.items.isEmpty()) "[]" else value.items.joinToString(", ", "[", "]") { pretty(it, indent) }
        else -> String(org.quitlock.core.CanonicalJson.encode(value), Charsets.UTF_8)
    }

    private companion object {
        const val SHOWN = 200
    }
}
