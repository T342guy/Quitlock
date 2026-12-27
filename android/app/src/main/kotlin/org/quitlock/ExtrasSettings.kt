package org.quitlock

import android.content.Intent
import android.widget.LinearLayout
import org.quitlock.core.Role
import org.quitlock.core.ScreenLockOff
import org.quitlock.core.SecretCheck

/**
 * The Extras tab of Settings (docs/src/guide/phone-app.md, "Extras"): what
 * QuitLock can do besides protecting, each turned on or opened in one place
 * and none of them needed. [reload] reads the phone again.
 */
internal class ExtrasSettings(private val host: QuitLockActivity, column: LinearLayout, private val reload: () -> Unit) {
    private val core get() = host.core
    private val approvals = Approvals(host)
    private var snap: SettingsSnapshot? = null

    private val island = host.settingsIsland(column)
    private val wifi = SettingRow(host, island, R.string.setting_wifi, SettingRow.End.SWITCH, onTap = ::toggleWifi)
    private val forgetWifi = SettingRow(host, island, R.string.settings_wifi_forget, onTap = ::forgetWifiComputers)
    private val screenLock = SettingRow(host, island, R.string.screen_lock_turn_on, SettingRow.End.SWITCH, onTap = ::toggleScreenLock)
    private val group = SettingRow(host, island, R.string.group_title, beta = true) { host.startActivity(Intent(host, GroupActivity::class.java)) }

    init {
        wifi.detail = host.getString(R.string.wifi_detail)
        forgetWifi.shown = false
        screenLock.detail = host.getString(R.string.screen_lock_detail)
        host.switchRow(island, R.string.settings_update_reminder, R.string.settings_update_reminder_detail, host.prefs.updateReminder) {
            host.prefs.updateReminder = it
            if (!it) UpdateNotice.clear(host)
        }
    }

    fun show(snap: SettingsSnapshot) {
        this.snap = snap
        wifi.on = snap.wifi
        wifi.detail = host.getString(if (snap.wifi) R.string.wifi_detail_on else R.string.wifi_detail)
        forgetWifi.shown = snap.wifi
        screenLock.on = snap.enrolment.ownerScreenLock
        val link = snap.group
        group.detail = when {
            link == null -> host.getString(R.string.group_settings_detail)
            !link.joined -> host.getString(R.string.group_row_asked)
            else -> link.group.orEmpty()
        }
    }

    /** What is to be turned on belongs to the owner, so there has to be one. */
    private fun setUp(): Boolean {
        if (snap?.ready == true) return true
        host.message(host.getString(R.string.settings_needs_setup))
        return false
    }

    /** Connecting over Wi-Fi ([Links.turnWifi]): at once, both ways. */
    private fun toggleWifi() {
        if (!setUp()) return
        val on = snap?.wifi == false
        host.background({ Links.get(host).turnWifi(on) }, markBusy = true) {
            // Android 17 and later: asked here, where the reason is plain, and not again by itself on the main screen.
            if (on && !WifiListener.allowed(host)) {
                host.prefs.wifiAsked = true
                host.requestPermissions(arrayOf(WifiListener.PERMISSION), WIFI_REQUEST)
            }
            reload()
        }
    }

    /**
     * Approving with the phone's screen lock
     * (docs/src/design/authorisation.md, "The screen lock"). Turning it on
     * takes the owner's phone PIN or password; turning it off takes nothing.
     */
    private fun toggleScreenLock() {
        if (!setUp()) return
        val owner = snap?.enrolment ?: return
        if (owner.ownerScreenLock) {
            host.background({ core.processor.turnOffScreenLock(ScreenLockOff.TURNED_OFF) }, markBusy = true) { reload() }
            return
        }
        // It stands in for the phone PIN or password, so there has to be one.
        val kind = owner.ownerSecret?.kind ?: return host.message(host.getString(R.string.owner_secret_how_message))
        if (!ScreenLock.isSet(host)) return host.message(host.getString(R.string.screen_lock_none))
        val title = host.getString(R.string.screen_lock_turn_on)
        host.question(title, host.getString(R.string.screen_lock_message), R.string.screen_lock_action) {
            approvals.pad.ask(title, host.getString(R.string.secret_prompt, approvals.roleName(Role.OWNER)), kind) { secret ->
                host.background({ ScreenLock.turnOn(core, secret) }, markBusy = true) { check ->
                    if (check == null) host.message(host.getString(R.string.screen_lock_failed))
                    else if (check != SecretCheck.Right) host.message(approvals.refused(check))
                    reload()
                }
            }
        }
    }

    private fun forgetWifiComputers() {
        host.question(host.getString(R.string.settings_wifi_forget), host.getString(R.string.wifi_forget_message), R.string.wifi_forget_action) {
            host.background({ Links.get(host).forgetWifiComputers() }, markBusy = true) { host.message(host.getString(R.string.wifi_forget_done)) }
        }
    }

    private companion object {
        const val WIFI_REQUEST = 1
    }
}
