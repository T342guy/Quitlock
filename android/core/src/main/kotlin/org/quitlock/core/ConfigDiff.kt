package org.quitlock.core

/** The settings a config change can touch, for showing a change on the phone. */
enum class Setting {
    DNS_HOST, DNS_FALLBACK, DELAY_TIER, INSTALL_POLICY, TRUSTED_INSTALLERS, APP_BLOCKLIST, APP_ALLOWLIST,
    BROWSER_ALLOWLIST, SAFESEARCH, NO_INCOGNITO, SAFE_SITES, URL_BLOCKLIST, URL_ALLOWLIST, WIFI,

    /** A setting this version does not know: shown, and treated as loosening. */
    UNKNOWN,
}

/** One difference between two configs. [value] is what was added, removed or set. */
data class ConfigChange(val setting: Setting, val op: Op, val value: String, val tightening: Boolean) {
    enum class Op { ADDED, REMOVED, SET }
}

/**
 * The differences between two configs, each marked tightening or loosening by
 * the same rules as the classifier ([Config.isTightening]): a change is
 * tightening as a whole exactly when every item here is. The phone shows this
 * to a person approving a waiting change.
 */
object ConfigDiff {
    fun of(current: Config, proposed: Config): List<ConfigChange> {
        val out = mutableListOf<ConfigChange>()
        fun set(setting: Setting, from: String, to: String, tightening: Boolean) {
            if (from != to) out += ConfigChange(setting, ConfigChange.Op.SET, to, tightening)
        }
        fun list(setting: Setting, from: Set<String>, to: Set<String>, growingTightens: Boolean) {
            (to - from).sorted().forEach { out += ConfigChange(setting, ConfigChange.Op.ADDED, it, growingTightens) }
            (from - to).sorted().forEach { out += ConfigChange(setting, ConfigChange.Op.REMOVED, it, !growingTightens) }
        }
        fun flag(setting: Setting, from: Boolean, to: Boolean) {
            if (from != to) out += ConfigChange(setting, ConfigChange.Op.SET, if (to) "on" else "off", to)
        }
        set(Setting.DNS_HOST, current.dnsHost, proposed.dnsHost, tightening = false)
        // "" for none: the phone shows it as such (ConfigWords).
        set(Setting.DNS_FALLBACK, current.dnsFallback ?: "", proposed.dnsFallback ?: "", tightening = false)
        set(Setting.DELAY_TIER, current.delayTier.wire, proposed.delayTier.wire, proposed.delayTier > current.delayTier)
        set(Setting.INSTALL_POLICY, current.installPolicy.wire, proposed.installPolicy.wire, proposed.installPolicy > current.installPolicy)
        list(Setting.APP_BLOCKLIST, current.appBlocklist, proposed.appBlocklist, growingTightens = true)
        list(Setting.URL_BLOCKLIST, current.urlBlocklist, proposed.urlBlocklist, growingTightens = true)
        list(Setting.APP_ALLOWLIST, current.appAllowlist, proposed.appAllowlist, growingTightens = false)
        list(Setting.BROWSER_ALLOWLIST, current.browserAllowlist, proposed.browserAllowlist, growingTightens = false)
        list(Setting.TRUSTED_INSTALLERS, current.trustedInstallers, proposed.trustedInstallers, growingTightens = false)
        list(Setting.URL_ALLOWLIST, current.urlAllowlist, proposed.urlAllowlist, growingTightens = false)
        flag(Setting.SAFESEARCH, current.forceSafeSearch, proposed.forceSafeSearch)
        flag(Setting.NO_INCOGNITO, current.disableIncognito, proposed.disableIncognito)
        flag(Setting.SAFE_SITES, current.safeSites, proposed.safeSites)
        // The other way round: turning Wi-Fi on loosens.
        if (current.wifi != proposed.wifi) {
            out += ConfigChange(Setting.WIFI, ConfigChange.Op.SET, if (proposed.wifi) "on" else "off", tightening = !proposed.wifi)
        }
        if (current.hasUnknownKeys || proposed.hasUnknownKeys) {
            out += ConfigChange(Setting.UNKNOWN, ConfigChange.Op.SET, "", tightening = false)
        }
        return out
    }
}
