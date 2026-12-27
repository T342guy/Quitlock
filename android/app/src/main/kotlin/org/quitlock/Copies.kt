package org.quitlock

import android.content.Intent
import android.net.Uri
import android.os.Build
import org.quitlock.core.fingerprint
import java.io.IOException
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Saving what QuitLock keeps as a file (docs/src/guide/phone-app.md, "App"):
 * its history, a status report, or the app log. Android's own dialog asks
 * where, so no storage permission is needed.
 */
internal class Copies(private val host: QuitLockActivity) {
    private val core get() = host.core

    fun history() = save("quitlock-history-${stamp()}.jsonl", "application/octet-stream") { Events.lines(host).joinToString("") { it + "\n" } }

    fun status() = save("quitlock-status-${stamp()}.txt", "text/plain", ::report)

    /** The one copy that names things the screens do not, so it says what is in it first. */
    fun appLog() = host.question(host.getString(R.string.settings_export_dump), host.getString(R.string.settings_export_dump_detail), R.string.settings_export_save) {
        save("quitlock-log-${stamp()}.txt", "text/plain") { Logs.report() }
    }

    private fun stamp() = SimpleDateFormat("yyyyMMdd-HHmm", Locale.ROOT).format(Date())

    /** Ask where to save [name], then write what [content] makes there. */
    private fun save(name: String, type: String, content: () -> String) {
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType(type)
            .putExtra(Intent.EXTRA_TITLE, name)
        val started = host.startForResult(intent) { code, data ->
            val uri = data?.data
            if (code == android.app.Activity.RESULT_OK && uri != null) write(uri, content)
        }
        if (!started) host.message(host.getString(R.string.no_file_picker))
    }

    private fun write(uri: Uri, content: () -> String) {
        host.background({
            try {
                val out = host.contentResolver.openOutputStream(uri, "wt") ?: throw IOException()
                out.use { it.write(content().toByteArray(Charsets.UTF_8)) }
                true
            } catch (e: IOException) {
                false
            } catch (e: SecurityException) {
                false
            }
        }, markBusy = true) { ok -> host.message(host.getString(if (ok) R.string.settings_export_done else R.string.settings_export_failed)) }
    }

    /** A plain-text summary for someone helping: no secrets, nothing that is not shown on screen already. */
    private fun report(): String {
        val enforcer = core.enforcer
        val enrolment = enforcer.store.load()
        val config = enforcer.config
        val pending = core.engine.current()
        // Read only: the self-check would re-apply policy and write to the history.
        val drift = enforcer.drift()
        return buildString {
            appendLine("QuitLock ${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE}${if (BuildKind.current != BuildKind.RELEASE) ", ${BuildKind.current.wire} build" else ""})")
            appendLine("Written: ${Date()}")
            appendLine("Android: ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}), ${Build.MANUFACTURER} ${Build.MODEL}")
            appendLine("State: ${enforcer.lifecycle.name.lowercase()}; mode: ${enrolment.mode}")
            enrolment.deviceId?.let { appendLine("Device ID: ${it.toHex()}") }
            enrolment.ownerKeys.forEach { appendLine("Owner key: ${fingerprint(it)}") }
            enrolment.partnerKeys.forEach { appendLine("Partner key: ${fingerprint(it)}") }
            enrolment.ruleInForce?.let { appendLine("Partners' rule: delayed ${it.delayed}, at once ${it.atOnce}, tighten ${it.tighten}") }
            appendLine("Owner phone secret: ${enrolment.ownerSecret?.kind?.wire ?: "none"}; partner phone secret: ${enrolment.partnerSecret?.kind?.wire ?: "none"}")
            appendLine("Owner approves with the screen lock: ${if (enrolment.ownerScreenLock) "yes" else "no"}")
            appendLine()
            appendLine("Config in force:")
            ConfigWords(host).facts(config).forEach { (label, value) -> appendLine("  $label: ${value.replace("\n", ", ")}") }
            appendLine()
            appendLine("Counting down: " + (pending?.let { "${it.kind.wire}, ${host.duration(it.countdown.remainingMs)} left" } ?: "nothing"))
            appendLine("Waiting for approval: " + (enrolment.waiting?.let { "yes" } ?: "nothing"))
            appendLine("Connecting over Wi-Fi: ${if (Links.get(host).wifiOn) "on" else "off"}")
            appendLine("In a group: " + (Circle.get(host).state?.let { if (it.joined) "yes" else "asked to join" } ?: "no"))
            appendLine("Last update error: ${enforcer.store.lastUpdateError ?: "none"}")
            appendLine("Battery optimization: ${if (Battery.exempt(host)) "exempt" else "not exempt"}")
            appendLine("Settings not as QuitLock left them: " + if (drift.isEmpty()) "none" else drift.joinToString(", "))
        }
    }
}
