package org.quitlock.core

/**
 * QuitLock's own blocklist, beside the one in the config
 * (docs/src/guide/app-lists.md): apps found to get around the DNS filter,
 * such as those with a VPN or proxy built in. Every armed phone suspends
 * them, apps installed before arming included, whatever its config says,
 * unless its `allowlist` names them. Adding a name there loosens, so it
 * waits out the delay ([AppRules.reason]).
 *
 * A release adds a name as one is found and checked. Each entry gets a
 * comment saying why, and the same reason on the page above, in the same
 * change. Empty until the owner approves the first entries.
 */
object StandardBlocklist {
    /** Package names, each with a comment saying why it is here. */
    val PACKAGES: Set<String> = emptySet()
}
