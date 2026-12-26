package org.quitlock.core

import java.io.File
import java.util.zip.ZipFile

/**
 * Tells browsers and apps with a VPN from the others, by what they declare
 * and what their files contain (docs/src/design/enforcement.md, "App rules").
 *
 * An app with a VPN always shows it: Android starts a VPN only for an app
 * that declares a service for it. A browser usually does, by offering to open
 * any web link, but not always: Tor Browser is one that does not, and so may
 * be apps built like it that [Browsers] does not name. The other signs are
 * for those. A browser that leaves showing pages to Android itself and says
 * nothing about it has no sign to go by, since most ordinary apps show a page
 * that way too.
 *
 * Each sign was checked against 735 apps before it was used
 * (docs/src/dev/platform-facts.md, item 45). Tor by itself is not one: wallets
 * and messengers carry it too, and suspending those would do harm.
 */
object AppSigns {
    /** What gave a browser away; [wire] is for the log. */
    enum class Sign(val wire: String) {
        /** Offers to open any web link. */
        LINKS("links"),

        /** Offers other apps its Custom Tabs: pages shown inside those apps. */
        CUSTOM_TABS("custom_tabs"),

        /** Its files contain a browser ([isBrowser]). */
        CONTENTS("contents"),
    }

    /** The phone's [browsers], each with the first sign of it, and the apps [withVpn]. */
    data class Kinds(val browsers: Map<String, Sign>, val withVpn: Set<String>)

    /**
     * Sorts what was found on the phone. [links] are the apps that open any
     * web link, [customTabs] and [vpnServices] those that declare such a
     * service, and [contents] what the files of the others contain. [title]
     * is asked for an app's own name only where it matters.
     *
     * For the [preinstalled], which came with the phone, web links are the
     * only sign that counts. What each maker's own apps declare cannot be
     * known for every phone, and suspending the wrong one could break it
     * (docs/src/design/invariants.md, "The phone stays usable").
     */
    fun kinds(
        links: Set<String>,
        customTabs: Set<String>,
        vpnServices: Set<String>,
        contents: Map<String, Contents>,
        preinstalled: Set<String>,
        title: (String) -> String?,
    ): Kinds {
        val browsers = LinkedHashMap<String, Sign>()
        links.forEach { browsers[it] = Sign.LINKS }
        (customTabs - preinstalled).forEach { browsers.putIfAbsent(it, Sign.CUSTOM_TABS) }
        for ((name, found) in contents) {
            // Asking for a title takes the phone a moment, and only an app with Tor needs it.
            if (name !in preinstalled && isBrowser(found, name, if (found.tor) title(name) else null)) browsers.putIfAbsent(name, Sign.CONTENTS)
        }
        return Kinds(browsers, vpnServices - preinstalled)
    }

    /** What an app's files contain. [gecko] is Firefox's engine, which only browsers were found to bring along. */
    data class Contents(val gecko: Boolean, val tor: Boolean) {
        companion object {
            val NONE = Contents(gecko = false, tor = false)
        }
    }

    /** What [contentsOf] looks for, so that what it found is looked up again when a new version looks for something else. */
    val looksFor: String get() = "$GECKO $TOR"

    private const val GECKO = "libxul.so"

    /** `libtor.so`, `libTor.so`, `libtor.arm64.so`, `libtor_ffi_plugin.so`; not `libtorrent4j.so` or `libtorch.so`. */
    private val TOR = Regex("libtor([^a-z].*)?\\.so", RegexOption.IGNORE_CASE)

    private val BROWSER_NAME = Regex("browser|(dark|deep)[ ._-]?web", RegexOption.IGNORE_CASE)

    /**
     * What the app made of [apks] contains: its own APK and the parts a store
     * splits off. Only each file's table of contents is read. Throws an
     * `IOException` if one cannot be read, such as while it is being updated.
     */
    fun contentsOf(apks: List<File>): Contents = apks.fold(Contents.NONE) { found, apk ->
        ZipFile(apk).use { zip ->
            zip.entries().asSequence().map { it.name }
                .filter { it.startsWith("lib/") }
                .map { it.substringAfterLast('/') }
                .fold(found) { sofar, library ->
                    Contents(gecko = sofar.gecko || library == GECKO, tor = sofar.tor || TOR.matches(library))
                }
        }
    }

    /**
     * Whether an app with these [contents] is a browser: it has a browser's
     * engine, or it has Tor and calls itself a browser or a dark web app, in
     * its package name or [title].
     */
    fun isBrowser(contents: Contents, packageName: String, title: String?): Boolean =
        contents.gecko || (contents.tor && (BROWSER_NAME.containsMatchIn(packageName) || title != null && BROWSER_NAME.containsMatchIn(title)))
}
