package org.quitlock.core

/**
 * Apps QuitLock never suspends for where they came from
 * (docs/src/design/enforcement.md, "App rules"): parts of an app already on
 * the phone that arrive later, such as the plugin a Samsung phone's app for
 * a watch or earbuds installs when the device is paired. That app installs
 * it itself and is not a trusted installer, so the install policy would
 * suspend the plugin and the watch or earbuds would stop working.
 *
 * Signing certificates decide, never names alone: a sideloaded app can take
 * any package name that is free, and a name would let it skip the install
 * policy, as with [Stores]. The blocklist and the browser rule still apply.
 * Not to be confused with [AppRules.ESSENTIAL], the system apps the phone
 * cannot be used without, which nothing suspends.
 */
object Essentials {
    /** Apps that pass however they were installed: package to the SHA-256 of its signing certificate, lower-case hex. */
    val KNOWN: Map<String, String> = mapOf(
        // Read from a Galaxy S25 Ultra on One UI 9 (docs/src/dev/platform-facts.md, item 32).
        // Galaxy Watch7's plugin, installed by Galaxy Wearable.
        "com.samsung.wearable.watch7plugin" to SAMSUNG,
        // A Galaxy Buds plugin, installed by Samsung's preinstalled Buds manager.
        "com.samsung.accessory.paranmgr" to SAMSUNG,
    )

    /**
     * Phone makers' certificates, as SHA-256, lower-case hex. An app signed
     * with one of them that another app signed with the same one installed
     * passes: the maker's own app installed a part of itself, so plugins for
     * watches and earbuds not yet on [KNOWN] are covered too.
     */
    val MAKERS: Set<String> = setOf(SAMSUNG)

    /**
     * Whether the app [name], installed after arming as [facts] says, passes
     * the install policy as an essential app. [signedWith] asks the phone
     * whether an installed package is signed with a certificate (SHA-256,
     * hex); it answers false for a package that is not installed.
     *
     * The maker rule needs an installer the system recorded: not the adb
     * shell, not an install that may have come through adb, and not the app
     * itself, which would mean it was there before its installer can be told.
     */
    fun vouched(name: String, facts: AppRules.PackageFacts, signedWith: (pkg: String, cert: String) -> Boolean): Boolean {
        val known = KNOWN[name]
        if (known != null && signedWith(name, known)) return true
        val installer = facts.installer ?: return false
        if (facts.duringSession || installer == AppRules.SHELL || installer == name) return false
        return MAKERS.any { cert -> signedWith(name, cert) && signedWith(installer, cert) }
    }
}

/** "Samsung Cert" (`CN=Samsung Cert, OU=DMC, O=Samsung Corporation`), which signs Samsung's own apps. */
private const val SAMSUNG = "34df0e7a9f1cf1892e45c056b4973cd81ccf148a4050d11aea4ac5a65f900a42"
