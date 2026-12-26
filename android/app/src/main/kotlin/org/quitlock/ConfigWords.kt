package org.quitlock

import org.quitlock.core.Config
import org.quitlock.core.ConfigChange
import org.quitlock.core.DelayTier
import org.quitlock.core.InstallPolicy
import org.quitlock.core.Setting

/** A config and its changes in plain words, for the waiting card, Settings and the config editor. */
class ConfigWords(private val host: QuitLockActivity) {

    fun settingName(setting: Setting): String = host.getString(
        when (setting) {
            Setting.DNS_HOST -> R.string.setting_dns
            Setting.DNS_FALLBACK -> R.string.setting_dns_fallback
            Setting.DELAY_TIER -> R.string.setting_delay
            Setting.INSTALL_POLICY -> R.string.setting_installs
            Setting.TRUSTED_INSTALLERS -> R.string.setting_trusted
            Setting.APP_BLOCKLIST -> R.string.setting_app_blocklist
            Setting.APP_ALLOWLIST -> R.string.setting_app_allowlist
            Setting.BROWSER_ALLOWLIST -> R.string.setting_browsers
            Setting.SAFESEARCH -> R.string.setting_safesearch
            Setting.NO_INCOGNITO -> R.string.setting_incognito
            Setting.SAFE_SITES -> R.string.setting_safe_sites
            Setting.WIFI -> R.string.setting_wifi
            Setting.URL_BLOCKLIST -> R.string.setting_url_blocklist
            Setting.URL_ALLOWLIST -> R.string.setting_url_allowlist
            Setting.UNKNOWN -> R.string.setting_unknown
        }
    )

    fun policyName(policy: InstallPolicy): String = host.getString(
        when (policy) {
            InstallPolicy.OPEN -> R.string.policy_open
            InstallPolicy.TRUSTED_INSTALLERS -> R.string.policy_trusted
            InstallPolicy.APPROVAL_REQUIRED -> R.string.policy_approval
        }
    )

    /**
     * A change in two lines for the review: "Allow Firefox", "org.mozilla.firefox · Allowed browsers".
     * [app] names an app. Its package is always there too: an app can call
     * itself anything, and the package is what gets approved.
     */
    fun line(change: ConfigChange, app: (String) -> String): Pair<String, String> {
        val added = change.op == ConfigChange.Op.ADDED
        val verb = when (change.setting) {
            Setting.APP_BLOCKLIST -> if (added) R.string.review_block else R.string.review_unblock
            Setting.APP_ALLOWLIST, Setting.BROWSER_ALLOWLIST -> if (added) R.string.review_allow else R.string.review_disallow
            else -> return settingName(change.setting) to what(change)
        }
        // An app can be on both lists that allow it, so they say which one.
        val list = if (change.setting == Setting.APP_BLOCKLIST) "" else " · " + settingName(change.setting)
        return host.getString(verb, app(change.value)) to change.value + list
    }

    /** "Tightens · Blocked apps: adds com.example". */
    fun describe(change: ConfigChange): String {
        val tag = host.getString(if (change.tightening) R.string.change_tightens else R.string.change_loosens)
        val what = what(change)
        val setting = settingName(change.setting)
        return if (what.isEmpty()) "$tag · $setting" else "$tag · $setting: $what"
    }

    private fun what(change: ConfigChange): String {
        val value = when (change.setting) {
            Setting.DELAY_TIER -> DelayTier.entries.firstOrNull { it.wire == change.value }?.let(host::tierText) ?: change.value
            Setting.INSTALL_POLICY -> InstallPolicy.entries.firstOrNull { it.wire == change.value }?.let(::policyName) ?: change.value
            Setting.SAFESEARCH, Setting.NO_INCOGNITO, Setting.SAFE_SITES, Setting.WIFI -> onOff(change.value == "on")
            Setting.DNS_FALLBACK -> fallbackText(change.value.ifEmpty { null })
            else -> change.value
        }
        return when (change.op) {
            ConfigChange.Op.ADDED -> host.getString(R.string.change_added, value)
            ConfigChange.Op.REMOVED -> host.getString(R.string.change_removed, value)
            ConfigChange.Op.SET -> if (change.setting == Setting.UNKNOWN) "" else host.getString(R.string.change_set, value)
        }
    }

    /** One bullet per change. */
    fun lines(changes: List<ConfigChange>): String = changes.joinToString("\n") { "•  " + describe(it) }

    /** The [changes] to [current], one a line, and when they would take effect: for someone about to approve them. */
    fun review(changes: List<ConfigChange>, current: Config, armed: Boolean): String {
        if (changes.isEmpty()) return host.getString(R.string.waiting_no_changes)
        return lines(changes) + "\n\n" + when {
            !armed -> host.getString(R.string.waiting_unarmed)
            changes.any { !it.tightening } -> host.getString(R.string.waiting_loosening, host.hours(current.delayTier))
            else -> host.getString(R.string.waiting_tightening)
        }
    }

    fun onOff(on: Boolean) = host.getString(if (on) R.string.on else R.string.off)

    /** The fallback DNS filter, or "None". */
    fun fallbackText(fallback: String?) = fallback ?: host.getString(R.string.dns_fallback_none)

    /** Every setting of [config], as label and value, in the order the config file has them. */
    fun facts(config: Config): List<Pair<String, String>> {
        fun list(items: Set<String>) = if (items.isEmpty()) host.getString(R.string.list_empty) else items.sorted().joinToString("\n")
        return listOf(
            settingName(Setting.DNS_HOST) to config.dnsHost,
            settingName(Setting.DNS_FALLBACK) to fallbackText(config.dnsFallback),
            settingName(Setting.DELAY_TIER) to host.tierText(config.delayTier),
            settingName(Setting.INSTALL_POLICY) to policyName(config.installPolicy),
            settingName(Setting.TRUSTED_INSTALLERS) to list(config.trustedInstallers),
            settingName(Setting.APP_BLOCKLIST) to list(config.appBlocklist),
            settingName(Setting.APP_ALLOWLIST) to list(config.appAllowlist),
            settingName(Setting.BROWSER_ALLOWLIST) to list(config.browserAllowlist),
            settingName(Setting.SAFESEARCH) to onOff(config.forceSafeSearch),
            settingName(Setting.NO_INCOGNITO) to onOff(config.disableIncognito),
            settingName(Setting.SAFE_SITES) to onOff(config.safeSites),
            settingName(Setting.URL_BLOCKLIST) to list(config.urlBlocklist),
            settingName(Setting.URL_ALLOWLIST) to list(config.urlAllowlist),
            settingName(Setting.WIFI) to onOff(config.wifi),
        )
    }
}
