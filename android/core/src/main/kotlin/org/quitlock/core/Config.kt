package org.quitlock.core

/** Delay tiers (docs/src/design/delays.md). Declared shortest first: a higher ordinal is stricter. */
enum class DelayTier(val wire: String, val millis: Long) {
    SHORT("short", 3 * HOUR),
    MEDIUM("medium", 12 * HOUR),
    LONG("long", 24 * HOUR),
    VERY_LONG("very_long", 72 * HOUR),
}

/** Install policies (docs/src/design/enforcement.md, "App rules"). Declared loosest first: a higher ordinal is stricter. */
enum class InstallPolicy(val wire: String) {
    OPEN("open"),
    TRUSTED_INSTALLERS("trusted_installers"),
    APPROVAL_REQUIRED("approval_required"),
}

private const val HOUR = 60L * 60 * 1000

/**
 * A config, schema 1 (docs/src/design/config.md; wire form in docs/src/protocol/bundles.md).
 * Lists are sets: order and repetition mean nothing.
 */
data class Config(
    val dnsHost: String,
    /**
     * The filter Private DNS switches to while [dnsHost] does not answer, or
     * null for none (docs/src/design/enforcement.md, "DNS"). Optional on the
     * wire and written only when set, like [safeSites], so older apps see it
     * only when it is used. A valid config never names the same provider
     * for both ([isValid]).
     */
    val dnsFallback: String?,
    val delayTier: DelayTier,
    val installPolicy: InstallPolicy,
    val trustedInstallers: Set<String>,
    val appBlocklist: Set<String>,
    val appAllowlist: Set<String>,
    val browserAllowlist: Set<String>,
    val forceSafeSearch: Boolean,
    val disableIncognito: Boolean,
    /**
     * Chrome's own adult-site filter (`SafeSitesFilterBehavior`). Optional on
     * the wire: absent means off, and it is written only when on, so configs
     * from before it existed read as they did and older apps see it only when
     * it is used.
     */
    val safeSites: Boolean,
    val urlBlocklist: Set<String>,
    val urlAllowlist: Set<String>,
    /**
     * Whether a linked computer may connect over Wi-Fi while QuitLock is open
     * (docs/src/protocol/wifi.md). Optional on the wire, in its own section
     * `connect`: absent means off, and it is written only when on, so a phone
     * from before it existed sees it only when it is used, and then treats
     * the change as loosening.
     */
    val wifi: Boolean,
    /**
     * True if the wire form had a key this version does not know. Such a
     * config is valid, but any change involving it counts as loosening.
     */
    val hasUnknownKeys: Boolean,
) {
    /** The wire form (docs/src/protocol/bundles.md), lists sorted. A config with unknown keys loses them. */
    fun toJson(): Json.Obj {
        fun list(items: Set<String>) = Json.Arr(items.sorted().map { Json.Str(it) })
        val chrome = linkedMapOf<String, Json>(
            "disable_incognito" to Json.Bool(disableIncognito),
            "force_safesearch" to Json.Bool(forceSafeSearch),
            "url_allowlist" to list(urlAllowlist),
            "url_blocklist" to list(urlBlocklist),
        )
        if (safeSites) chrome["safe_sites"] = Json.Bool(true)
        val sections = linkedMapOf<String, Json>(
            "apps" to Json.Obj(
                mapOf(
                    "allowlist" to list(appAllowlist),
                    "blocklist" to list(appBlocklist),
                    "browser_allowlist" to list(browserAllowlist),
                    "install_policy" to Json.Str(installPolicy.wire),
                    "trusted_installers" to list(trustedInstallers),
                )
            ),
            "chrome" to Json.Obj(chrome),
            "delay" to Json.Obj(mapOf("tier" to Json.Str(delayTier.wire))),
            "dns" to Json.Obj(
                buildMap {
                    dnsFallback?.let { put("fallback_host", Json.Str(it)) }
                    put("provider_host", Json.Str(dnsHost))
                }
            ),
            "schema" to Json.Num(1),
        )
        if (wifi) sections["connect"] = Json.Obj(mapOf("wifi" to Json.Bool(true)))
        return Json.Obj(sections)
    }

    companion object {
        /** The defaults from docs/src/design/config.md. */
        val DEFAULT = Config(
            dnsHost = Defaults.DNS_HOST,
            dnsFallback = Defaults.DNS_FALLBACK,
            delayTier = DelayTier.LONG,
            installPolicy = InstallPolicy.TRUSTED_INSTALLERS,
            trustedInstallers = setOf("com.android.vending", "org.fdroid.fdroid"),
            appBlocklist = emptySet(),
            appAllowlist = emptySet(),
            browserAllowlist = emptySet(),
            forceSafeSearch = true,
            disableIncognito = true,
            safeSites = true,
            urlBlocklist = emptySet(),
            urlAllowlist = emptySet(),
            wifi = false,
            hasUnknownKeys = false,
        )

        /** The most entries a list may have. */
        internal const val MAX_LIST = 1000
        private const val MAX_ENTRY = 2048
        private val PACKAGE = Regex("[A-Za-z][A-Za-z0-9_]*(\\.[A-Za-z][A-Za-z0-9_]*)+")

        private val SECTIONS = mapOf(
            "dns" to setOf("provider_host", "fallback_host"),
            "delay" to setOf("tier"),
            "apps" to setOf("install_policy", "trusted_installers", "blocklist", "allowlist", "browser_allowlist"),
            "chrome" to setOf("force_safesearch", "disable_incognito", "safe_sites", "url_blocklist", "url_allowlist"),
            "connect" to setOf("wifi"),
        )

        /**
         * The config, or null if it is invalid: a known key missing, of the
         * wrong type, or holding a value that is not allowed.
         *
         * A fallback on the same provider as the primary still parses: a
         * stored config must always read back (StoredEnrolment), and an older
         * app may have kept one as an unknown key. [isValid] refuses it in a
         * config that arrives.
         */
        fun parse(json: Json.Obj): Config? {
            if ((json["schema"] as? Json.Num)?.value != 1L) return null
            var unknown = json.fields.keys.any { it != "schema" && it !in SECTIONS }

            fun section(name: String): Json.Obj? {
                val obj = json[name] as? Json.Obj ?: return null
                if (obj.fields.keys.any { it !in SECTIONS.getValue(name) }) unknown = true
                return obj
            }
            fun text(obj: Json.Obj, key: String) = (obj[key] as? Json.Str)?.value
            fun flag(obj: Json.Obj, key: String) = (obj[key] as? Json.Bool)?.value
            fun list(obj: Json.Obj, key: String, entryOk: (String) -> Boolean): Set<String>? {
                val items = (obj[key] as? Json.Arr)?.items ?: return null
                if (items.size > MAX_LIST) return null
                return items.map { item ->
                    val value = (item as? Json.Str)?.value ?: return null
                    if (value.isEmpty() || value.length > MAX_ENTRY || !entryOk(value)) return null
                    value
                }.toSet()
            }
            val packageName: (String) -> Boolean = { PACKAGE.matches(it) && it.length <= 255 }
            val urlPattern: (String) -> Boolean = { pattern -> pattern.none { it.isWhitespace() } }

            val dns = section("dns") ?: return null
            val delay = section("delay") ?: return null
            val apps = section("apps") ?: return null
            val chrome = section("chrome") ?: return null
            // Optional: an absent section is all off, but a present one must be a section.
            val connect = if (json["connect"] == null) Json.Obj(emptyMap()) else section("connect") ?: return null

            val host = text(dns, "provider_host")?.takeIf(Hostnames::isValid) ?: return null
            // Optional: absent is none, but present must be a host name.
            val fallback = if (dns["fallback_host"] == null) null else text(dns, "fallback_host")?.takeIf(Hostnames::isValid) ?: return null
            val tier = DelayTier.entries.firstOrNull { it.wire == text(delay, "tier") } ?: return null
            val policy = InstallPolicy.entries.firstOrNull { it.wire == text(apps, "install_policy") } ?: return null

            return Config(
                dnsHost = host,
                dnsFallback = fallback,
                delayTier = tier,
                installPolicy = policy,
                trustedInstallers = list(apps, "trusted_installers", packageName) ?: return null,
                appBlocklist = list(apps, "blocklist", packageName) ?: return null,
                appAllowlist = list(apps, "allowlist", packageName) ?: return null,
                browserAllowlist = list(apps, "browser_allowlist", packageName) ?: return null,
                forceSafeSearch = flag(chrome, "force_safesearch") ?: return null,
                disableIncognito = flag(chrome, "disable_incognito") ?: return null,
                // Optional: absent is off, but present must be a boolean.
                safeSites = if (chrome["safe_sites"] == null) false else flag(chrome, "safe_sites") ?: return null,
                urlBlocklist = list(chrome, "url_blocklist", urlPattern) ?: return null,
                urlAllowlist = list(chrome, "url_allowlist", urlPattern) ?: return null,
                wifi = if (connect["wifi"] == null) false else flag(connect, "wifi") ?: return null,
                hasUnknownKeys = unknown,
            )
        }

        /**
         * The classifier (docs/src/design/authorisation.md). True only if every difference
         * between [current] and [proposed] makes protection stricter. A bug
         * here is a bypass, so every branch that is not clearly tightening
         * answers false.
         */
        fun isTightening(current: Config, proposed: Config): Boolean {
            // An unrecognised field might mean anything.
            if (current.hasUnknownKeys || proposed.hasUnknownKeys) return false
            // Changing a resolver is never tightening, whichever way it goes,
            // and that includes adding or removing the fallback.
            if (proposed.dnsHost != current.dnsHost) return false
            if (proposed.dnsFallback != current.dnsFallback) return false
            if (proposed.delayTier.ordinal < current.delayTier.ordinal) return false
            if (proposed.installPolicy.ordinal < current.installPolicy.ordinal) return false
            // Blocklists may only grow.
            if (!proposed.appBlocklist.containsAll(current.appBlocklist)) return false
            if (!proposed.urlBlocklist.containsAll(current.urlBlocklist)) return false
            // Lists that grant something may only shrink.
            if (!current.appAllowlist.containsAll(proposed.appAllowlist)) return false
            if (!current.browserAllowlist.containsAll(proposed.browserAllowlist)) return false
            if (!current.trustedInstallers.containsAll(proposed.trustedInstallers)) return false
            if (!current.urlAllowlist.containsAll(proposed.urlAllowlist)) return false
            // Safety flags may be turned on, never off.
            if (current.forceSafeSearch && !proposed.forceSafeSearch) return false
            if (current.disableIncognito && !proposed.disableIncognito) return false
            if (current.safeSites && !proposed.safeSites) return false
            // Letting computers reach the phone over Wi-Fi widens who can reach it.
            if (!current.wifi && proposed.wifi) return false
            return true
        }

        /**
         * Whether a config that arrives may be accepted: it parses, and its
         * fallback, if any, is not on the same provider as the primary.
         */
        fun isValid(json: Json.Obj): Boolean {
            val config = parse(json) ?: return false
            val fallback = config.dnsFallback ?: return true
            return !Hostnames.sameProvider(config.dnsHost, fallback)
        }
    }
}

/** The real config rules for the verifier. */
object ConfigRulesV1 : ConfigRules {
    override fun isValid(config: Json.Obj): Boolean = Config.isValid(config)

    override fun isTightening(current: Json.Obj, proposed: Json.Obj): Boolean {
        // If either side cannot be read, be safe: loosening.
        val from = Config.parse(current) ?: return false
        val to = Config.parse(proposed) ?: return false
        return Config.isTightening(from, to)
    }
}
