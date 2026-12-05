package org.quitlock.core

/**
 * App stores QuitLock recognises by their signing certificate
 * (docs/src/design/enforcement.md, "App rules").
 *
 * A store in `trusted_installers` has to be installed some other way first
 * (F-Droid comes from its web site), so the install policy would suspend the
 * very store it trusts. One listed here, and signed with the certificate
 * here, runs however it was installed. Its name alone is not enough: a
 * sideloaded app can take any package name that is free, and an app that
 * passes for a trusted installer has its own installs trusted.
 */
object Stores {
    /** Package to the SHA-256 of its signing certificate, lower-case hex. */
    val KNOWN: Map<String, String> = mapOf(
        // F-Droid's client: https://f-droid.org/docs/Release_Channels_and_Signing_Keys/
        "org.fdroid.fdroid" to "43238d512c1e5eb2d6569f4a3afbf5523418b82e0a3ed1552770abb9a9c9ccab",
    )
}
