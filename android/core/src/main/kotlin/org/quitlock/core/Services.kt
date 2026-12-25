package org.quitlock.core

/**
 * Services that show adult content among their other posts, for the
 * settings' "Block a service" (docs/src/guide/content-in-apps.md). The DNS
 * filter works by address and cannot tell such posts from the rest, so a
 * person for whom a service is a problem has to block all of it: its app and
 * its web sites, or the same posts open in the other.
 *
 * Nothing here is blocked by itself. Choosing a service only adds to the
 * config's own lists, so the phone treats it like any other entry there.
 *
 * Kept in step with desktop/core/src/services.rs (scripts/check-invariants.sh).
 */
object Services {
    /** [sites] are hosts, which Chrome's URL lists match with their subdomains (docs/src/dev/platform-facts.md, item 40). */
    data class Service(val name: String, val packages: Set<String>, val sites: Set<String>)

    val KNOWN: List<Service> = listOf(
        Service("X (Twitter)", setOf("com.twitter.android"), setOf("x.com", "twitter.com")),
        Service("Bluesky", setOf("xyz.blueskyweb.app"), setOf("bsky.app")),
        Service("Reddit", setOf("com.reddit.frontpage"), setOf("reddit.com", "redd.it")),
        Service("Tumblr", setOf("com.tumblr"), setOf("tumblr.com")),
        Service("Pixiv", setOf("jp.pxv.android"), setOf("pixiv.net")),
    )

    /** Whether [config] already blocks all of [service]. */
    fun isBlocked(config: Config, service: Service): Boolean =
        config.appBlocklist.containsAll(service.packages) && config.urlBlocklist.containsAll(service.sites) &&
            config.urlAllowlist.none { it in service.sites }

    /**
     * [config] with [service] blocked, and everything else as it was, keys
     * this version does not know included. Its sites leave the allowed sites
     * too, since Chrome lets an allowed site win over the same one blocked.
     * An allowed part of a site (`old.reddit.com`) stays: the user chose it.
     * The result only ever tightens.
     */
    fun block(config: Json.Obj, service: Service): Json.Obj {
        val apps = config["apps"] as? Json.Obj ?: Json.Obj(emptyMap())
        val chrome = config["chrome"] as? Json.Obj ?: Json.Obj(emptyMap())
        val allowed = strings(chrome["url_allowlist"]) - service.sites
        return Json.Obj(
            config.fields +
                ("apps" to Json.Obj(apps.fields + ("blocklist" to list(strings(apps["blocklist"]) + service.packages)))) +
                ("chrome" to Json.Obj(
                    chrome.fields +
                        ("url_blocklist" to list(strings(chrome["url_blocklist"]) + service.sites)) +
                        ("url_allowlist" to list(allowed))
                ))
        )
    }

    private fun strings(value: Json?): Set<String> =
        (value as? Json.Arr)?.items.orEmpty().mapNotNull { (it as? Json.Str)?.value }.toSet()

    private fun list(items: Set<String>) = Json.Arr(items.sorted().map(Json::Str))
}
