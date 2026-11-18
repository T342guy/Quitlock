package dev.t342.quitlock.core

/**
 * App rules (docs/src/design/enforcement.md, "App rules"): which installed apps are suspended.
 *
 * Apps installed when QuitLock was armed form the baseline and are only
 * affected by the blocklist. An app that appears later is looked at once,
 * when first seen, and what was found ([PackageFacts]) is kept: an update
 * to an app does not change its facts ("updates to an already approved app
 * are not re-checked"). Whether it is suspended is then worked out from
 * those facts and the config in force, so a config change takes effect on
 * apps already installed, in both directions.
 */
object AppRules {

    /** Why an app is suspended, in order of precedence. */
    enum class Reason(val wire: String) {
        BLOCKLIST("blocklist"),
        BROWSER("browser"),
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
     * run. [facts] is null for an app in the baseline. [self] is QuitLock's
     * own package, which is never suspended.
     *
     * The two exemption lists are separate, as the rules are: browser
     * detection runs whatever the install policy, so only `browser_allowlist`
     * exempts a browser, and `allowlist` approves an app for the install
     * policy only.
     */
    fun reason(packageName: String, facts: PackageFacts?, config: Config, self: String): Reason? {
        if (packageName == self) return null
        if (packageName in config.appBlocklist) return Reason.BLOCKLIST
        if (facts == null) return null
        if (facts.browser && packageName != CHROME && packageName !in config.browserAllowlist) return Reason.BROWSER
        if (packageName in config.appAllowlist) return null
        return when (config.installPolicy) {
            InstallPolicy.OPEN -> null
            InstallPolicy.TRUSTED_INSTALLERS ->
                if (trusted(facts, config)) null else Reason.UNTRUSTED_SOURCE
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

    const val CHROME = "com.android.chrome"
    const val SHELL = "com.android.shell"
    private const val SLACK_MS = 2_000L
}
