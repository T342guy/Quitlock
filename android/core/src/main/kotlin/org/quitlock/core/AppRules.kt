package org.quitlock.core

/**
 * App rules (docs/src/design/enforcement.md, "App rules"): which installed apps are suspended.
 *
 * Apps installed when QuitLock was armed form the baseline and are only
 * affected by the blocklists, the browser rule and the VPN rule. Where an app
 * that appears later came from is looked at once, when first seen, and kept
 * ([PackageFacts]): an update does not change it. Whether an app is a browser
 * or has a VPN is looked at every time ([AppSigns]), since an update can make
 * it one. Whether it is suspended is then worked out from that and the config
 * in force, so a config change takes effect on apps already installed, in
 * both directions.
 */
object AppRules {

    /** Why an app is suspended, in order of precedence. */
    enum class Reason(val wire: String) {
        BLOCKLIST("blocklist"),

        /** On QuitLock's own list ([StandardBlocklist]), and not on the config's `allowlist`. */
        STANDARD_BLOCKLIST("standard_blocklist"),
        BROWSER("browser"),

        /** Has a VPN service, and is not a browser: those are judged as browsers alone. */
        VPN("vpn"),
        UNTRUSTED_SOURCE("untrusted_source"),
        NEEDS_APPROVAL("needs_approval"),
    }

    /**
     * What was found when an app installed after arming was first seen.
     * [installer] is the package that asked for the install, or null if the
     * system did not say. [duringSession] is true if the install may have
     * come through adb (see [viaAdb]).
     */
    data class PackageFacts(val installer: String?, val duringSession: Boolean, val browser: Boolean)

    /**
     * Why [packageName] must be suspended under [config], or null if it may
     * run. [facts] is null for an app in the baseline; [foundBrowser] says
     * whether any app has been found to be a browser since, and [vpn] whether
     * it has been found to have a VPN ([AppSigns.kinds]). [managed] are the
     * browsers QuitLock configures ([Browsers.managed]). [suspendBrowsers] is
     * false only in a dev build outside tester mode, where every browser may run so that
     * browsers can be tried out (docs/src/dev/building.md); the blocklist and
     * install policy still apply there. [self] is QuitLock's own package,
     * which is never suspended. [stores] are the installed apps found to be
     * a known store with its real certificate ([Stores]): one that is also
     * in `trusted_installers` passes the install policy itself. [essentials]
     * are the apps [Essentials.vouched] for: they pass the install policy
     * whatever it is. [standard] is QuitLock's own blocklist
     * ([StandardBlocklist]): like the config's, it covers the baseline, but
     * an `allowlist` entry lets an app on it run, once that change has
     * waited out the delay.
     *
     * The browser rule covers the baseline too: a browser that was there at
     * arming (a phone maker's own, say) is no more filtered than one
     * installed later. A package named in [Browsers.KNOWN] is a browser
     * whatever was found when it was first seen: Tor Browser, for one, does
     * not offer to open links from other apps. The two exemption lists are separate, as the rules
     * are: browser detection runs whatever the install policy, so only
     * `browser_allowlist` exempts a browser, and `allowlist` approves an app
     * for the install policy and the VPN rule only.
     *
     * The VPN rule covers the baseline as well. The lock on VPN settings
     * already keeps most VPNs from connecting, but not one approved before
     * arming on Android 10 and 11, nor one approved through adb
     * (docs/src/dev/platform-facts.md, item 7). A browser is judged by the
     * browser rule alone, so that a managed one, or one on
     * `browser_allowlist`, needs no second entry for a VPN of its own. The
     * [essentials], parts of the phone maker's own apps, are left alone.
     */
    fun reason(
        packageName: String,
        facts: PackageFacts?,
        config: Config,
        self: String,
        managed: Set<String>,
        foundBrowser: Boolean = false,
        stores: Set<String> = emptySet(),
        suspendBrowsers: Boolean = true,
        essentials: Set<String> = emptySet(),
        standard: Set<String> = StandardBlocklist.PACKAGES,
        vpn: Boolean = false,
    ): Reason? {
        if (packageName == self) return null
        if (packageName in config.appBlocklist) return Reason.BLOCKLIST
        if (packageName in standard && packageName !in config.appAllowlist) return Reason.STANDARD_BLOCKLIST
        val browser = facts?.browser == true || foundBrowser || Browsers.isKnown(packageName)
        if (browser && suspendBrowsers && packageName !in managed && packageName !in config.browserAllowlist) return Reason.BROWSER
        val approved = packageName in config.appAllowlist || packageName in essentials
        if (vpn && !browser && !approved) return Reason.VPN
        if (facts == null || approved) return null
        return when (config.installPolicy) {
            InstallPolicy.OPEN -> null
            InstallPolicy.TRUSTED_INSTALLERS ->
                if (trusted(facts, config) || (packageName in stores && packageName in config.trustedInstallers)) null
                else Reason.UNTRUSTED_SOURCE
            InstallPolicy.APPROVAL_REQUIRED -> Reason.NEEDS_APPROVAL
        }
    }

    /** From a trusted installer, and not possibly through adb. */
    fun trusted(facts: PackageFacts, config: Config): Boolean =
        !facts.duringSession && facts.installer != null && facts.installer != SHELL &&
            facts.installer in config.trustedInstallers

    /**
     * Whether an install may have come through adb. An install the shell
     * initiated always did. Beyond that, the session window counts only where
     * the installer name can be faked ([installerSpoofable]: API 29, where
     * `adb install -i` sets it). From API 30 the system records the initiating
     * package, which adb cannot make anything but the shell, so a Play Store
     * install that happens to finish during a session is judged normally.
     */
    fun viaAdb(installer: String?, installerSpoofable: Boolean, installedAtMs: Long, sessions: List<Pair<Long, Long?>>, nowMs: Long): Boolean =
        installer == SHELL || (installerSpoofable && duringSession(installedAtMs, sessions, nowMs))

    /**
     * Whether an install at [installedAtMs] (wall clock) may have come
     * through a session. [sessions] are (start, end) times; an end of null
     * means still open. A little slack on both sides covers the gap between
     * the clocks involved.
     */
    fun duringSession(installedAtMs: Long, sessions: List<Pair<Long, Long?>>, nowMs: Long): Boolean =
        sessions.any { (start, end) ->
            installedAtMs >= start - SLACK_MS && installedAtMs <= (end ?: nowMs) + SLACK_MS
        }

    /**
     * The apps to unsuspend: those QuitLock has [suspended], and those it
     * tried to release before and the system refused ([releasing]), that the
     * rules no longer want suspended ([wanted]) and that are still installed
     * ([present]).
     */
    fun toRelease(suspended: Set<String>, releasing: Set<String>, wanted: Set<String>, present: Set<String>): Set<String> =
        ((suspended + releasing) - wanted) intersect present

    /** Why an app the rules would suspend is kept running: the phone needs it. */
    enum class Kept(val wire: String) {
        /** A system app the phone cannot work without. */
        SYSTEM("system"),

        /** A system app, or one installed before arming, that is a keyboard, home screen, dialer or SMS app in use. */
        ROLE("role"),

        /** The last keyboard, home screen, dialer or SMS app that would be left; kept whatever it is. */
        LAST_ONE("last_one"),
    }

    /**
     * What the phone needs apps for, as seen when the rules are applied.
     * [system] are system apps (preinstalled, so their names cannot be
     * claimed by a sideloaded app). [baseline] were installed before arming.
     * Each list in [roles] holds the apps that fill one role (keyboards,
     * home screens, dialers, SMS apps), the one in use first.
     */
    data class Needs(val system: Set<String>, val baseline: Set<String>, val roles: List<List<String>>)

    /**
     * Which of [wanted] (the apps the rules would suspend) must keep running,
     * and why. A blocklisted keyboard, home screen or Settings could leave the
     * phone impossible to unlock or to reach QuitLock on, and undoing that
     * would need a session, which needs the phone. So whatever the config:
     *
     * - System apps the phone cannot work without ([ESSENTIAL]) are kept.
     * - An app filling a role is kept if it is a system app or was there at
     *   arming. An app installed later gets no such protection, so a new
     *   browser cannot escape the browser rule by also being a keyboard.
     * - If every app filling a role would be suspended, the first (the one in
     *   use) is kept whatever it is. Being locked out is worse than that
     *   gap, and the status screen names the app.
     */
    fun kept(wanted: Set<String>, needs: Needs): Map<String, Kept> {
        val kept = LinkedHashMap<String, Kept>()
        val roleHolders = needs.roles.flatten().toSet()
        for (name in wanted.sorted()) {
            val system = name in needs.system
            when {
                system && name in ESSENTIAL -> kept[name] = Kept.SYSTEM
                name in roleHolders && (system || name in needs.baseline) -> kept[name] = Kept.ROLE
            }
        }
        for (role in needs.roles) {
            if (role.isEmpty()) continue
            val leftRunning = role.any { it !in wanted || it in kept }
            if (!leftRunning) kept[role.first()] = Kept.LAST_ONE
        }
        return kept
    }

    /**
     * System apps never suspended. Only ever matched against system apps:
     * a sideloaded app with one of these names would get no protection.
     */
    val ESSENTIAL: Set<String> = setOf(
        "android",
        "com.android.systemui",
        "com.android.settings",
        "com.android.phone",
        "com.android.server.telecom",
        "com.android.providers.telephony",
        "com.android.emergency",
        "com.google.android.emergency",
        "com.android.permissioncontroller",
        "com.google.android.permissioncontroller",
        "com.android.packageinstaller",
        "com.google.android.packageinstaller",
    )

    /**
     * The suspended apps as the status reply lists them
     * (docs/src/protocol/sessions.md): `package` and `reason`, and the app's
     * own name as `label` where [titles] has one, sorted by package so the
     * reply does not depend on the order they were found in.
     */
    fun suspendedJson(suspended: Map<String, Reason>, titles: Map<String, String> = emptyMap()): Json.Arr = Json.Arr(
        suspended.toSortedMap().map { (name, reason) ->
            val fields = mapOf("package" to Json.Str(name), "reason" to Json.Str(reason.wire))
            Json.Obj(titles[name]?.let { fields + ("label" to Json.Str(it)) } ?: fields)
        }
    )

    const val SHELL = "com.android.shell"
    private const val SLACK_MS = 2_000L
}
