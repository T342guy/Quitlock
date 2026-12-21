package org.quitlock.core

object Defaults {
    /**
     * Default DNS filter, Cloudflare's for families: adult sites and malware
     * blocked, and nothing else (docs/src/dev/platform-facts.md, item 34).
     */
    const val DNS_HOST = "family.cloudflare-dns.com"

    /**
     * Default fallback filter, on another provider than [DNS_HOST]:
     * CleanBrowsing's adult filter, which leaves sites such as Reddit and
     * YouTube open.
     */
    val DNS_FALLBACK: String? = "adult-filter-dns.cleanbrowsing.org"
}
