package org.quitlock.core

import java.io.File
import java.io.IOException
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.quitlock.core.AppSigns.Contents
import org.quitlock.core.AppSigns.Sign

/** [AppSigns]: telling a browser by what its files contain. The names are of real apps, from the survey in platform facts, item 45. */
class AppSignsTest {
    private fun apk(vararg entries: String): File = File.createTempFile("app", ".apk").apply {
        deleteOnExit()
        ZipOutputStream(outputStream()).use { zip -> entries.forEach { zip.putNextEntry(ZipEntry(it)) } }
    }

    private fun contents(vararg entries: String) = AppSigns.contentsOf(listOf(apk("AndroidManifest.xml", *entries)))

    private val tor = Contents(gecko = false, tor = true)

    @Test
    fun librariesTellWhatAnAppContains() {
        assertEquals(Contents(gecko = true, tor = true), contents("lib/arm64-v8a/libxul.so", "lib/arm64-v8a/libTor.so")) // Tor Browser
        assertEquals(tor, contents("lib/arm64-v8a/libtor.so")) // Briar
        assertEquals(tor, contents("lib/arm64-v8a/libtor.arm64.so")) // Anonymous Messenger
        assertEquals(tor, contents("lib/arm64-v8a/libtor_ffi_plugin.so")) // Skylight Wallet
        // Names that only look alike: LibreTorrent, PyTorch, and Chromium's zlib in Status.
        assertEquals(Contents.NONE, contents("lib/arm64-v8a/libtorrent4j.so", "lib/x86_64/libtorch.so", "lib/x86_64/libchrome_zlib.cr.so"))
        // Only libraries count, not a file of the same name elsewhere.
        assertEquals(Contents.NONE, contents("assets/libtor.so", "res/raw/libxul.so"))
        assertEquals(Contents.NONE, contents())
    }

    /** The Play Store delivers libraries in an APK of their own. */
    @Test
    fun theAppsOtherPartsAreReadToo() {
        assertEquals(tor, AppSigns.contentsOf(listOf(apk("classes.dex"), apk("lib/arm64-v8a/libtor.so"), apk("res/a.png"))))
    }

    @Test
    fun aFileThatCannotBeReadIsAnErrorNotAnAnswer() {
        assertFailsWith<IOException> { AppSigns.contentsOf(listOf(File("/nonexistent/base.apk"))) }
        val broken = File.createTempFile("app", ".apk").apply { deleteOnExit(); writeText("not an apk") }
        assertFailsWith<IOException> { AppSigns.contentsOf(listOf(broken)) }
    }

    @Test
    fun aBrowserEngineMakesABrowser() {
        assertTrue(AppSigns.isBrowser(Contents(gecko = true, tor = false), "com.example.app", null))
        assertFalse(AppSigns.isBrowser(Contents.NONE, "com.example.browser", "Example Browser"))
    }

    @Test
    fun appsAreSortedByTheirSigns() {
        val kinds = AppSigns.kinds(
            links = setOf("a.browser", "maker.browser"),
            customTabs = setOf("a.browser", "a.quiet"),
            vpnServices = setOf("a.vpn", "a.browser"),
            contents = mapOf(
                "a.gecko" to Contents(gecko = true, tor = false), "a.wallet" to tor, "a.onion" to tor,
                "a.browser" to Contents(gecko = true, tor = false), "a.plain" to Contents.NONE,
            ),
            preinstalled = setOf("maker.browser"),
            title = { mapOf("a.onion" to "Dark Web", "a.wallet" to "Wallet")[it] },
        )
        assertEquals(
            mapOf(
                "a.browser" to Sign.LINKS, "maker.browser" to Sign.LINKS, "a.quiet" to Sign.CUSTOM_TABS,
                "a.gecko" to Sign.CONTENTS, "a.onion" to Sign.CONTENTS,
            ),
            kinds.browsers,
        )
        assertEquals(setOf("a.vpn", "a.browser"), kinds.withVpn)
    }

    /** Suspending the wrong one of the phone's own apps could break it, so only the plainest sign counts there. */
    @Test
    fun whatCameWithThePhoneIsLeftAloneUnlessItOpensWebLinks() {
        val own = setOf("maker.vpn", "maker.search", "maker.app")
        val kinds = AppSigns.kinds(
            links = emptySet(), customTabs = setOf("maker.search"), vpnServices = setOf("maker.vpn"),
            contents = mapOf("maker.app" to Contents(gecko = true, tor = true)), preinstalled = own, title = { "Browser" },
        )
        assertEquals(AppSigns.Kinds(emptyMap(), emptySet()), kinds)
    }

    /** Tor alone must not suspend someone's wallet or messenger. */
    @Test
    fun torMakesABrowserOnlyOfAnAppThatCallsItselfOne() {
        val browsers = listOf(
            "com.example.torbrowser" to "Example",
            "birapp.dark.web" to null,
            "com.example.app" to "Dark Web Private",
            "com.example.app" to "Private Onion BROWSER",
        )
        for ((name, title) in browsers) assertTrue(AppSigns.isBrowser(tor, name, title), "$name $title")
        val others = listOf(
            "org.briarproject.briar.android" to "Briar",
            "io.horizontalsystems.bankwallet" to "Unstoppable",
            "org.magicgrants.skylight" to "Skylight Wallet",
            "de.dennysubke.oniondrop.standalone" to "OnionDrop",
            "app.michaelwuensch.bitbanana" to null,
        )
        for ((name, title) in others) assertFalse(AppSigns.isBrowser(tor, name, title), "$name $title")
    }
}
