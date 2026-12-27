package org.quitlock

import android.content.ActivityNotFoundException
import android.content.Intent
import android.provider.Settings
import android.widget.LinearLayout
import org.quitlock.core.fingerprint

/**
 * The App tab of Settings (docs/src/guide/phone-app.md, "App"): how the app
 * looks and notifies, copies of what it keeps, and what this install is. None
 * of it touches what QuitLock enforces. [reload] reads the phone again.
 */
internal class AppSettings(private val host: QuitLockActivity, column: LinearLayout, reload: () -> Unit) {
    private val prefs = host.prefs
    private val copies = Copies(host)
    private var shown: SettingsSnapshot? = null

    init {
        val look = host.settingsIsland(column)
        SettingRow(host, look, R.string.look_open) { host.startActivity(Intent(host, AppearanceActivity::class.java)) }
        val rows = Prefs.HISTORY_CHOICES
        host.choiceRow(look, R.string.settings_history_rows, rows.map { it.toString() }, rows.indexOf(prefs.historyRows)) { prefs.historyRows = rows[it] }
        host.switchRow(look, R.string.settings_clock_24, null, prefs.clock24) { prefs.clock24 = it }
        host.switchRow(look, R.string.settings_screen_on, R.string.settings_screen_on_detail, prefs.keepScreenOn) { prefs.keepScreenOn = it }

        val notices = host.settingsIsland(column, R.string.settings_notices)
        SettingRow(host, notices, R.string.settings_countdown_notice) {
            Countdowns.createChannel(host)
            // Until notifications are allowed, the app's own notification
            // settings, where they can be; then the channel's.
            if (Countdowns.allowed(host)) channelSettings(Countdowns.CHANNEL)
            else noticeSettings(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS))
        }
        SettingRow(host, notices, R.string.settings_notification) {
            LinkService.createChannel(host)
            channelSettings(LinkService.CHANNEL)
        }

        val save = host.settingsIsland(column, R.string.settings_export)
        SettingRow(host, save, R.string.settings_export_log) { copies.history() }
        SettingRow(host, save, R.string.settings_export_status) { copies.status() }
        SettingRow(host, save, R.string.settings_export_dump) { copies.appLog() }

        SettingRow(host, host.settingsIsland(column), R.string.settings_about) { about() }.detail = BuildConfig.VERSION_NAME
    }

    /** Dev builds only. */
    private val dev = if (DevTools.hook != null) DevSettings(host, column, reload) else null

    fun show(snap: SettingsSnapshot) {
        shown = snap
        dev?.show(snap.lifecycle)
    }

    private fun channelSettings(channel: String) =
        noticeSettings(Intent(Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_CHANNEL_ID, channel))

    private fun noticeSettings(intent: Intent) = try {
        host.startActivity(intent.putExtra(Settings.EXTRA_APP_PACKAGE, host.packageName))
    } catch (_: ActivityNotFoundException) {
        host.message(host.getString(R.string.settings_notification_missing))
    }

    private fun about() {
        val enrolment = shown?.enrolment
        val build = when {
            BuildKind.current == BuildKind.RELEASE -> R.string.about_build_release
            TesterMode.on(host) -> R.string.about_build_dev_tester
            else -> R.string.about_build_dev
        }
        val facts = listOfNotNull(
            R.string.label_version to "${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE})",
            R.string.about_build to host.getString(build),
            R.string.about_package to host.packageName,
            enrolment?.deviceId?.let { R.string.about_device_id to it.toHex() },
            enrolment?.ownerKeys?.takeIf { it.isNotEmpty() }?.let { keys -> R.string.about_owner_keys to keys.joinToString("\n", transform = ::fingerprint) },
            enrolment?.partnerKeys?.takeIf { it.isNotEmpty() }?.let { keys -> R.string.about_partner_key to keys.joinToString("\n", transform = ::fingerprint) },
        )
        Sheet(host, host.getString(R.string.settings_about)).run {
            add(LinearLayout(host).apply {
                orientation = LinearLayout.VERTICAL
                facts.forEach { (label, value) -> addView(host.factRow(host.getString(label), value)) }
            })
            words(host.getString(R.string.about_text))
            button(android.R.string.ok, QuitLockActivity.Style.RAISED)
            show()
        }
    }
}
