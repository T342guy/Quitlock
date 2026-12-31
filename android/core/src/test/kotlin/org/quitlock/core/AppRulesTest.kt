package org.quitlock.core

import org.quitlock.core.AppRules.PackageFacts
import org.quitlock.core.AppRules.Reason
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class AppRulesTest {
    private val self = "org.quitlock"
    private val play = PackageFacts(installer = "com.android.vending", duringSession = false, browser = false)
    private val sideloaded = PackageFacts(installer = "com.android.packageinstaller", duringSession = false, browser = false)
    private val viaAdb = PackageFacts(installer = AppRules.SHELL, duringSession = true, browser = false)

    private fun config(
        policy: InstallPolicy = InstallPolicy.TRUSTED_INSTALLERS,
        blocklist: Set<String> = emptySet(),
        allowlist: Set<String> = emptySet(),
        browsers: Set<String> = emptySet(),
        trusted: Set<String> = Config.DEFAULT.trustedInstallers,
    ) = Config.DEFAULT.copy(
        installPolicy = policy, appBlocklist = blocklist, appAllowlist = allowlist,
        browserAllowlist = browsers, trustedInstallers = trusted,
    )

    private val managed = Browsers.managed(trustCandidates = false)

    private fun reason(name: String, facts: PackageFacts?, config: Config) = AppRules.reason(name, facts, config, self, managed)

    @Test
    fun baselineAppsAreTouchedOnlyByTheBlocklist() {
        for (policy in InstallPolicy.entries) {
            assertNull(reason("a.b", null, config(policy)))
            assertEquals(Reason.BLOCKLIST, reason("a.b", null, config(policy, blocklist = setOf("a.b"))))
        }
    }

    @Test
    fun theBlocklistBeatsEveryExemption() {
        val all = config(blocklist = setOf("a.b"), allowlist = setOf("a.b"), browsers = setOf("a.b"))
        assertEquals(Reason.BLOCKLIST, reason("a.b", play, all))
        assertEquals(Reason.BLOCKLIST, reason("a.b", play.copy(browser = true), all))
    }

    /** QuitLock's own list: the baseline too, whatever the policy, until the allowlist names the app. */
    @Test
    fun theStandardBlocklistGivesWayOnlyToTheAllowlist() {
        val standard = setOf("vpn.inside")
        fun standard(name: String, facts: PackageFacts?, config: Config) =
            AppRules.reason(name, facts, config, self, managed, standard = standard)
        for (policy in InstallPolicy.entries) {
            assertEquals(Reason.STANDARD_BLOCKLIST, standard("vpn.inside", null, config(policy)), policy.name)
            assertEquals(Reason.STANDARD_BLOCKLIST, standard("vpn.inside", play, config(policy)), policy.name)
            assertNull(standard("vpn.inside", null, config(policy, allowlist = setOf("vpn.inside"))), policy.name)
        }
        // browser_allowlist is for the browser rule only.
        assertEquals(Reason.STANDARD_BLOCKLIST, standard("vpn.inside", play.copy(browser = true), config(browsers = setOf("vpn.inside"))))
        // The owner's own blocklist still comes first, and other apps are untouched.
        assertEquals(Reason.BLOCKLIST, standard("vpn.inside", play, config(blocklist = setOf("vpn.inside"))))
        assertNull(standard("a.b", play, config()))
        assertNull(AppRules.reason(self, null, config(), self, managed, standard = setOf(self)))
    }

    /** F-Droid and the Play Store are trusted, so nothing but their names stops these. */
    @Test
    fun appsWithTheirOwnDnsOrSystemAreSuspendedEvenFromATrustedStore() {
        val named = setOf(
            "com.amanoteam.kahon", "com.gent8.taison", "io.github.landwarderer.futon", "org.draken.usagi", "org.haziffe.dropsauce",
            "com.prajwalch.torrentsearch", "com.mrl.pixiv", "org.mhatta.rakkyo", "ru.evgeniy.dpitunnelcli",
            "com.clone.android.dual.space", "com.redfinger.global",
            "tech.ula", "com.devwithzachary.completelinuxinstaller", "com.ivarna.fluxlinux", "com.limbo.emu.main",
            "com.thothterm.arch", "com.thothterm.debian", "com.thothterm.security", "com.thothterm.ubuntu",
        )
        for (installer in Config.DEFAULT.trustedInstallers) for (name in named) {
            val facts = play.copy(installer = installer)
            assertEquals(Reason.STANDARD_BLOCKLIST, reason(name, facts, config()), name)
            assertEquals(Reason.STANDARD_BLOCKLIST, reason(name, null, config()), "$name, there before arming")
            assertNull(reason(name, facts, config(allowlist = setOf(name))), name)
        }
    }

    /** The way out for an app on QuitLock's list is the allowlist, so every entry must fit there. */
    @Test
    fun everyStandardEntryCanBeAllowed() {
        val allowing = Config.DEFAULT.copy(appAllowlist = StandardBlocklist.PACKAGES).toJson()
        assertEquals(StandardBlocklist.PACKAGES, Config.parse(allowing)?.appAllowlist)
    }

    /** The list must not fight the lists that let apps in by name, nor reach QuitLock or a store. */
    @Test
    fun theStandardBlocklistNamesNothingLetInByName() {
        val letIn = AppRules.ESSENTIAL + Essentials.KNOWN.keys + Stores.KNOWN.keys +
            Browsers.KNOWN.map { it.pkg } + Config.DEFAULT.trustedInstallers + self
        assertEquals(emptySet(), StandardBlocklist.PACKAGES intersect letIn)
    }

    @Test
    fun quitLockItselfIsNeverSuspended() {
        assertNull(reason(self, viaAdb.copy(browser = true), config(InstallPolicy.APPROVAL_REQUIRED, blocklist = setOf(self))))
    }

    @Test
    fun installPolicies() {
        // Open: anything that is not a browser.
        assertNull(reason("a.b", viaAdb, config(InstallPolicy.OPEN)))
        // Trusted installers.
        assertNull(reason("a.b", play, config()))
        assertEquals(Reason.UNTRUSTED_SOURCE, reason("a.b", sideloaded, config()))
        assertEquals(Reason.UNTRUSTED_SOURCE, reason("a.b", viaAdb, config()))
        assertEquals(Reason.UNTRUSTED_SOURCE, reason("a.b", play.copy(installer = null), config()))
        assertEquals(Reason.UNTRUSTED_SOURCE, reason("a.b", play, config(trusted = setOf("org.fdroid.fdroid"))))
        // Approval required: every new app, whatever its source.
        assertEquals(Reason.NEEDS_APPROVAL, reason("a.b", play, config(InstallPolicy.APPROVAL_REQUIRED)))
        // The allowlist approves.
        assertNull(reason("a.b", sideloaded, config(allowlist = setOf("a.b"))))
        assertNull(reason("a.b", play, config(InstallPolicy.APPROVAL_REQUIRED, allowlist = setOf("a.b"))))
    }

    @Test
    fun anInstallThatMayHaveComeThroughAdbIsNeverTrusted() {
        // Even with a trusted installer name (adb install -i can claim one on older Android).
        val claimed = play.copy(duringSession = true)
        assertFalse(AppRules.trusted(claimed, config()))
        assertEquals(Reason.UNTRUSTED_SOURCE, reason("a.b", claimed, config()))
        // And the shell itself cannot be made trusted by listing it.
        assertFalse(AppRules.trusted(viaAdb.copy(duringSession = false), config(trusted = setOf(AppRules.SHELL))))
    }

    @Test
    fun browsersNeedTheBrowserAllowlistWhateverThePolicy() {
        val browser = play.copy(browser = true)
        for (policy in InstallPolicy.entries) {
            assertEquals(Reason.BROWSER, reason("a.b", browser, config(policy)), policy.wire)
            // The general allowlist does not exempt a browser.
            assertEquals(Reason.BROWSER, reason("a.b", browser, config(policy, allowlist = setOf("a.b"))), policy.wire)
        }
        assertNull(reason("a.b", browser, config(InstallPolicy.OPEN, browsers = setOf("a.b"))))
        assertNull(reason("a.b", browser, config(browsers = setOf("a.b"))))
        // Exempt from the browser rule is not exempt from the install policy.
        assertEquals(Reason.UNTRUSTED_SOURCE, reason("a.b", sideloaded.copy(browser = true), config(browsers = setOf("a.b"))))
        // Chrome is a managed browser.
        assertNull(reason(Browsers.CHROME, browser, config()))
    }

    @Test
    fun browsersThereAtArmingAreJudgedToo() {
        val samsung = "com.sec.android.app.sbrowser"
        for (policy in InstallPolicy.entries) {
            // Samsung Internet came with the phone: it is in the baseline, and still suspended.
            assertEquals(Reason.BROWSER, AppRules.reason(samsung, null, config(policy), self, managed, foundBrowser = true), policy.wire)
            // Unless listed in browser_allowlist.
            assertNull(AppRules.reason(samsung, null, config(policy, browsers = setOf(samsung)), self, managed, foundBrowser = true))
            // A managed browser in the baseline runs.
            assertNull(AppRules.reason(Browsers.CHROME, null, config(policy), self, managed, foundBrowser = true))
            // A baseline app that is not a browser is still touched only by the blocklist.
            assertNull(AppRules.reason("a.b", null, config(policy), self, managed, foundBrowser = false))
        }
    }

    /** An update can make a browser of an app that was none when first seen. */
    @Test
    fun anAppFoundToBeABrowserLaterIsJudgedAsOne() {
        assertNull(reason("a.b", play, config()))
        assertEquals(Reason.BROWSER, AppRules.reason("a.b", play, config(), self, managed, foundBrowser = true))
        // Once a browser, always one: what was found first is not undone by a query that misses it.
        assertEquals(Reason.BROWSER, AppRules.reason("a.b", play.copy(browser = true), config(), self, managed, foundBrowser = false))
    }

    /** A VPN app: the baseline too, whatever the policy, until the allowlist names it. */
    @Test
    fun anAppWithAVpnNeedsTheAllowlist() {
        fun vpn(facts: PackageFacts?, config: Config, name: String = "a.vpn", essentials: Set<String> = emptySet()) =
            AppRules.reason(name, facts, config, self, managed, essentials = essentials, vpn = true)
        for (policy in InstallPolicy.entries) for (facts in listOf(null, play, sideloaded)) {
            assertEquals(Reason.VPN, vpn(facts, config(policy)), "$policy $facts")
            assertNull(vpn(facts, config(policy, allowlist = setOf("a.vpn"))), "$policy $facts")
            // browser_allowlist is for browsers only.
            assertEquals(Reason.VPN, vpn(facts, config(policy, browsers = setOf("a.vpn"))), "$policy $facts")
        }
        assertEquals(Reason.BLOCKLIST, vpn(play, config(blocklist = setOf("a.vpn"), allowlist = setOf("a.vpn"))))
        assertNull(vpn(null, config(), name = self))
        // A part of the phone maker's own apps is left alone.
        assertNull(vpn(sideloaded, config(), essentials = setOf("a.vpn")))
    }

    /** Brave has a VPN of its own: a supported or allowed browser needs no second entry for it. */
    @Test
    fun aBrowserWithAVpnIsJudgedAsABrowserAlone() {
        val browser = play.copy(browser = true)
        fun r(name: String, config: Config, managed: Set<String> = this.managed, suspendBrowsers: Boolean = true) =
            AppRules.reason(name, browser, config, self, managed, suspendBrowsers = suspendBrowsers, vpn = true)
        assertNull(r("com.brave.browser", config(), managed = Browsers.managed(trustCandidates = true)))
        assertEquals(Reason.BROWSER, r("a.b", config()))
        assertEquals(Reason.BROWSER, r("a.b", config(allowlist = setOf("a.b"))))
        assertNull(r("a.b", config(browsers = setOf("a.b"))))
        // A dev build outside tester mode lets every browser run, with a VPN or without.
        assertNull(r("a.b", config(), suspendBrowsers = false))
    }

    @Test
    fun aTrustedStoreWithItsRealCertificateRunsHoweverItWasInstalled() {
        val fdroid = "org.fdroid.fdroid"
        val verified = setOf(fdroid)
        fun r(facts: PackageFacts, config: Config, stores: Set<String>) =
            AppRules.reason(fdroid, facts, config, self, managed, stores = stores)
        // F-Droid comes from its web site, through the package installer.
        assertNull(r(sideloaded, config(), verified))
        assertNull(r(viaAdb, config(), verified))
        // The name alone is not enough.
        assertEquals(Reason.UNTRUSTED_SOURCE, r(sideloaded, config(), emptySet()))
        // Nor is the certificate, when the config does not trust it.
        assertEquals(Reason.UNTRUSTED_SOURCE, r(sideloaded, config(trusted = setOf("com.android.vending")), verified))
        // Approval required still means every new app.
        assertEquals(Reason.NEEDS_APPROVAL, r(play, config(InstallPolicy.APPROVAL_REQUIRED), verified))
        // The blocklist still wins.
        assertEquals(Reason.BLOCKLIST, r(sideloaded, config(blocklist = setOf(fdroid)), verified))
        assertTrue(Stores.KNOWN.values.all { Regex("[0-9a-f]{64}").matches(it) })
    }

    @Test
    fun anEssentialAppWithItsRealCertificateRunsHoweverItWasInstalled() {
        val plugin = "com.example.watchplugin"
        val verified = setOf(plugin)
        // Installed by its companion app, which is no trusted installer.
        val byItsApp = PackageFacts(installer = "com.example.wearable", duringSession = false, browser = false)
        fun r(facts: PackageFacts, config: Config, essentials: Set<String>) =
            AppRules.reason(plugin, facts, config, self, managed, essentials = essentials)
        for (policy in InstallPolicy.entries) {
            assertNull(r(byItsApp, config(policy), verified), policy.wire)
            assertNull(r(viaAdb, config(policy), verified), policy.wire)
        }
        // The name alone is not enough.
        assertEquals(Reason.UNTRUSTED_SOURCE, r(byItsApp, config(), emptySet()))
        assertEquals(Reason.NEEDS_APPROVAL, r(byItsApp, config(InstallPolicy.APPROVAL_REQUIRED), emptySet()))
        // The blocklist and the browser rule still win.
        assertEquals(Reason.BLOCKLIST, r(byItsApp, config(blocklist = setOf(plugin)), verified))
        assertEquals(Reason.BROWSER, r(byItsApp.copy(browser = true), config(), verified))
        assertTrue((Essentials.KNOWN.values + Essentials.MAKERS).all { Regex("[0-9a-f]{64}").matches(it) })
        assertTrue(Essentials.KNOWN.keys.none { it in AppRules.ESSENTIAL || it in Stores.KNOWN })
    }

    @Test
    fun essentialsGoByCertificate() {
        val maker = Essentials.MAKERS.first()
        val other = "00".repeat(32)
        val (listed, listedCert) = Essentials.KNOWN.entries.first()
        // What each made-up package is signed with.
        val certs = mapOf(
            listed to listedCert, "maker.plugin" to maker, "maker.manager" to maker,
            "other.app" to other, "other.store" to other,
        )
        fun vouched(name: String, installer: String?, duringSession: Boolean = false) = Essentials.vouched(
            name, PackageFacts(installer, duringSession, browser = false),
        ) { pkg, cert -> certs[pkg] == cert }

        // A listed app with its certificate, however it came.
        assertTrue(vouched(listed, installer = null))
        assertTrue(vouched(listed, installer = AppRules.SHELL, duringSession = true))
        // A maker's app installed by another of the same maker's apps.
        assertTrue(vouched("maker.plugin", "maker.manager"))
        // Not by someone else's app, nor by the adb shell, nor by itself.
        assertFalse(vouched("maker.plugin", "other.store"))
        assertFalse(vouched("maker.plugin", AppRules.SHELL))
        assertFalse(vouched("maker.plugin", "maker.manager", duringSession = true))
        assertFalse(vouched("maker.plugin", "maker.plugin"))
        assertFalse(vouched("maker.plugin", installer = null))
        // Someone else's app installed by the maker's: the app's own certificate decides.
        assertFalse(vouched("other.app", "maker.manager"))
        // A listed name signed with another certificate is just a name.
        assertFalse(Essentials.vouched(listed, PackageFacts(null, false, false)) { _, cert -> cert == other })
    }

    /** A dev build outside tester mode lets every browser run; the other rules still hold. */
    @Test
    fun aDevBuildOutsideTesterModeSuspendsNoBrowser() {
        val tor = "org.torproject.torbrowser"
        val browser = PackageFacts(installer = "com.android.vending", duringSession = false, browser = true)
        fun dev(name: String, facts: PackageFacts?, config: Config, baseline: Boolean = false) =
            AppRules.reason(name, facts, config, self, managed, foundBrowser = baseline, suspendBrowsers = false)
        assertNull(dev(tor, null, config()))
        assertNull(dev("com.example.browser", browser, config(InstallPolicy.OPEN)))
        assertNull(dev("com.sec.android.app.sbrowser", null, config(), baseline = true))
        assertEquals(Reason.BLOCKLIST, dev(tor, null, config(blocklist = setOf(tor))))
        assertEquals(Reason.NEEDS_APPROVAL, dev("com.example.browser", browser, config(InstallPolicy.APPROVAL_REQUIRED)))
    }

    @Test
    fun aKnownBrowserIsABrowserWhateverLinksItOpens() {
        // Tor Browser does not offer to open links, so detection says "not a browser".
        for (tor in listOf("org.torproject.torbrowser", "com.ornet.torbrowser")) {
            assertEquals(Reason.BROWSER, reason(tor, play, config(InstallPolicy.OPEN)), tor)
            // Installed before arming, or before QuitLock knew its name.
            assertEquals(Reason.BROWSER, AppRules.reason(tor, null, config(), self, managed, foundBrowser = false), tor)
            // Allowed apps is not enough: it is a browser.
            assertEquals(Reason.BROWSER, reason(tor, play, config(allowlist = setOf(tor))), tor)
            assertNull(reason(tor, play, config(InstallPolicy.OPEN, browsers = setOf(tor))), tor)
        }
        // A managed one named in the table still runs.
        assertNull(AppRules.reason(Browsers.CHROME, null, config(), self, managed, foundBrowser = false))
    }

    /** Most of them would be found by their signs as well ([AppSigns]); the names are there in case one is not. */
    @Test
    fun theAppsWithTorOnThePlayStoreAreSuspendedByName() {
        val named = listOf("com.deveem.private.browser", "birapp.dark.web", "com.torry", "com.staroweb.app", "dev.montzr.shadowbrowser")
        for (name in named) assertEquals(Reason.BROWSER, reason(name, null, config(InstallPolicy.OPEN)), name)
        // Not a browser, so it is on the standard blocklist instead.
        assertEquals(Reason.STANDARD_BLOCKLIST, reason("pan.alexander.tordnscrypt.gp", null, config(InstallPolicy.OPEN)))
    }

    @Test
    fun candidateBrowsersAreManagedOnlyWhenTrusted() {
        val browser = play.copy(browser = true)
        for (candidate in listOf("com.brave.browser", "com.opera.browser", "com.opera.browser.beta", "com.opera.gx")) {
            // A release build suspends it until a phone test has passed.
            assertEquals(Reason.BROWSER, AppRules.reason(candidate, browser, config(), self, Browsers.managed(trustCandidates = false)), candidate)
            assertNull(AppRules.reason(candidate, browser, config(), self, Browsers.managed(trustCandidates = true)), candidate)
        }
        // Unsupported browsers are never managed, whatever the build.
        assertEquals(
            Reason.BROWSER,
            AppRules.reason("org.mozilla.firefox", browser, config(), self, Browsers.managed(trustCandidates = true)),
        )
    }

    @Test
    fun theBrowserTableIsConsistent() {
        assertEquals(Browsers.KNOWN.size, Browsers.KNOWN.map { it.pkg }.toSet().size, "a package is listed twice")
        assertTrue(Browsers.CHROME in Browsers.managed(trustCandidates = false))
        assertEquals(Browsers.configured, Browsers.managed(trustCandidates = true))
        for (b in Browsers.KNOWN) {
            assertTrue(Regex("[A-Za-z][A-Za-z0-9_]*(\\.[A-Za-z][A-Za-z0-9_]*)+").matches(b.pkg), b.pkg)
            // Every unsupported browser says why; the others need not.
            assertEquals(b.support == Browsers.Support.UNSUPPORTED, b.why != null, b.pkg)
        }
    }

    @Test
    fun tighteningChangesNeverSuspendLess() {
        // For every app and every tightening step, the set of suspended apps can only grow.
        val apps = mapOf("p.play" to play, "p.side" to sideloaded, "p.adb" to viaAdb, "p.browser" to play.copy(browser = true), "p.base" to null)
        val base = config(InstallPolicy.OPEN, allowlist = apps.keys, browsers = apps.keys, trusted = setOf("com.android.vending", "x.y"))
        val steps = listOf<(Config) -> Config>(
            { it.copy(installPolicy = InstallPolicy.TRUSTED_INSTALLERS) },
            { it.copy(installPolicy = InstallPolicy.APPROVAL_REQUIRED) },
            { it.copy(appAllowlist = it.appAllowlist - "p.side") },
            { it.copy(browserAllowlist = emptySet()) },
            { it.copy(trustedInstallers = setOf("x.y")) },
            { it.copy(appAllowlist = emptySet()) },
            { it.copy(appBlocklist = setOf("p.base")) },
        )
        var current = base
        for (step in steps) {
            val next = step(current)
            assertTrue(Config.isTightening(current, next), "the step must be tightening")
            for ((name, facts) in apps) for (vpn in listOf(false, true)) {
                fun suspended(under: Config) = AppRules.reason(name, facts, under, self, managed, vpn = vpn) != null
                if (suspended(current)) assertTrue(suspended(next), name)
            }
            current = next
        }
    }

    @Test
    fun sessionWindows() {
        val sessions = listOf(1_000_000L to 1_300_000L, 5_000_000L to null)
        assertTrue(AppRules.duringSession(1_100_000, sessions, nowMs = 9_000_000))
        assertTrue(AppRules.duringSession(999_000, sessions, nowMs = 9_000_000)) // within the slack
        assertFalse(AppRules.duringSession(2_000_000, sessions, nowMs = 9_000_000))
        // An open session runs until now.
        assertTrue(AppRules.duringSession(8_000_000, sessions, nowMs = 9_000_000))
        assertFalse(AppRules.duringSession(8_000_000, emptyList(), nowMs = 9_000_000))
    }

    @Test
    fun theSessionWindowCountsOnlyWhereTheInstallerCanBeFaked() {
        val play = "com.android.vending"
        val open = listOf(1_000_000L to null)
        val now = 2_000_000L
        // The shell is adb on every API level, session or not.
        assertTrue(AppRules.viaAdb(AppRules.SHELL, installerSpoofable = false, 5, emptyList(), now))
        // API 29: a store name during a session may be `adb install -i`.
        assertTrue(AppRules.viaAdb(play, installerSpoofable = true, 1_500_000, open, now))
        assertFalse(AppRules.viaAdb(play, installerSpoofable = true, 500_000, open, now))
        // API 30 and later: the initiating package cannot be faked, so a Play
        // install that finishes during a session is not held against it.
        assertFalse(AppRules.viaAdb(play, installerSpoofable = false, 1_500_000, open, now))
    }

    // --- What the phone needs is never suspended ---------------------------

    private val gboard = "com.google.android.inputmethod.latin"
    private val launcher = "com.google.android.apps.nexuslauncher"
    private val newKeyboard = "com.example.keyboard"

    private fun needs(
        system: Set<String> = setOf("com.android.settings", "com.android.systemui", gboard, launcher),
        baseline: Set<String> = emptySet(),
        keyboards: List<String> = listOf(gboard),
        homes: List<String> = listOf(launcher),
    ) = AppRules.Needs(system, baseline, listOf(keyboards, homes, emptyList(), emptyList()))

    @Test
    fun essentialSystemAppsAreKeptWhateverTheBlocklist() {
        val kept = AppRules.kept(setOf("com.android.settings", "com.android.systemui", "a.b"), needs())
        assertEquals(mapOf("com.android.settings" to AppRules.Kept.SYSTEM, "com.android.systemui" to AppRules.Kept.SYSTEM), kept)
    }

    @Test
    fun anEssentialNameOnASideloadedAppEarnsNothing() {
        // On a phone without that system app, anyone could take the name.
        assertTrue(AppRules.kept(setOf("com.android.settings"), needs(system = emptySet())).isEmpty())
    }

    @Test
    fun theKeyboardAndHomeScreenInUseAreKept() {
        val kept = AppRules.kept(setOf(gboard, launcher), needs())
        assertEquals(AppRules.Kept.ROLE, kept[gboard])
        assertEquals(AppRules.Kept.ROLE, kept[launcher])
    }

    @Test
    fun aRoleHolderFromBeforeArmingIsKept() {
        val kept = AppRules.kept(setOf(newKeyboard), needs(baseline = setOf(newKeyboard), keyboards = listOf(newKeyboard, gboard)))
        assertEquals(mapOf(newKeyboard to AppRules.Kept.ROLE), kept)
    }

    @Test
    fun aNewAppGetsNoProtectionFromFillingARoleWhileAnotherIsLeft() {
        // A browser that is also a keyboard, installed after arming, is still suspended while Gboard remains.
        assertTrue(AppRules.kept(setOf(newKeyboard), needs(keyboards = listOf(newKeyboard, gboard))).isEmpty())
    }

    @Test
    fun theLastKeyboardIsKeptWhateverItIs() {
        val kept = AppRules.kept(setOf(newKeyboard), needs(keyboards = listOf(newKeyboard)))
        assertEquals(mapOf(newKeyboard to AppRules.Kept.LAST_ONE), kept)
    }

    @Test
    fun whenEveryKeyboardWouldGoTheOneInUseStays() {
        val other = "com.example.other"
        val kept = AppRules.kept(setOf(newKeyboard, other), needs(keyboards = listOf(other, newKeyboard)))
        assertEquals(mapOf(other to AppRules.Kept.LAST_ONE), kept)
    }

    @Test
    fun aRoleWithNobodyInItKeepsNothing() {
        assertTrue(AppRules.kept(setOf("a.b"), needs(keyboards = emptyList(), homes = emptyList())).isEmpty())
    }

    @Test
    fun anAppTheSystemWouldNotReleaseIsTriedAgain() {
        val both = setOf("a.new", "b.refused")
        assertEquals(both, AppRules.toRelease(setOf("a.new"), setOf("b.refused"), wanted = emptySet(), present = both))
        // Not once the rules want it suspended again, or it is gone.
        assertEquals(setOf("a.new"), AppRules.toRelease(setOf("a.new"), setOf("b.refused"), wanted = setOf("b.refused"), present = both))
        assertEquals(setOf("a.new"), AppRules.toRelease(setOf("a.new"), setOf("b.refused"), wanted = emptySet(), present = setOf("a.new")))
    }

    @Test
    fun suspendedAppsAreListedSortedWithTheirReason() {
        val json = AppRules.suspendedJson(mapOf("org.b.browser" to Reason.BROWSER, "com.a.app" to Reason.UNTRUSTED_SOURCE))
        assertEquals(
            """[{"package":"com.a.app","reason":"untrusted_source"},{"package":"org.b.browser","reason":"browser"}]""",
            String(CanonicalJson.encode(json), Charsets.UTF_8),
        )
        assertEquals("[]", String(CanonicalJson.encode(AppRules.suspendedJson(emptyMap())), Charsets.UTF_8))
        val named = AppRules.suspendedJson(mapOf("com.a.app" to Reason.UNTRUSTED_SOURCE), mapOf("com.a.app" to "An app"))
        assertEquals("""[{"label":"An app","package":"com.a.app","reason":"untrusted_source"}]""", String(CanonicalJson.encode(named), Charsets.UTF_8))
    }
}
