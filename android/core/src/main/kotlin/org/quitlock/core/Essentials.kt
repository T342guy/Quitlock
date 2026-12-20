package org.quitlock.core

/**
 * Apps QuitLock never suspends for where they came from
 * (docs/src/design/enforcement.md, "App rules"): parts of an app already on
 * the phone that arrive later, such as the plugin a Samsung phone's app for
 * a watch or earbuds installs when the device is paired. That app installs
 * it itself and is not a trusted installer, so the install policy would
 * suspend the plugin and the watch or earbuds would stop working.
 *
 * Each is matched with its signing certificate, as [Stores] are: a
 * sideloaded app can take any package name that is free, and the name
 * alone would let it skip the install policy. The blocklist and the browser
 * rule still apply. Not to be confused with [AppRules.ESSENTIAL], the system
 * apps the phone cannot be used without, which nothing suspends.
 */
object Essentials {
    /** Package to the SHA-256 of its signing certificate, lower-case hex. */
    val KNOWN: Map<String, String> = mapOf(
        // Read from a Galaxy S25 Ultra on One UI 9 (docs/src/dev/platform-facts.md, item 32).
        // Galaxy Watch7's plugin, installed by Galaxy Wearable.
        "com.samsung.wearable.watch7plugin" to SAMSUNG,
        // A Galaxy Buds plugin, installed by Samsung's preinstalled Buds manager.
        "com.samsung.accessory.paranmgr" to SAMSUNG,
    )
}

/** "Samsung Cert", the certificate Samsung signs these apps with. */
private const val SAMSUNG = "34df0e7a9f1cf1892e45c056b4973cd81ccf148a4050d11aea4ac5a65f900a42"
