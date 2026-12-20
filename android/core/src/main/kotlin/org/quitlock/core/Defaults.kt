package org.quitlock.core

object Defaults {
    /** Default filtering resolver: adult content blocked, SafeSearch enforced. */
    const val DNS_HOST = "family-filter-dns.cleanbrowsing.org"

    /** Default fallback filter, on another provider than [DNS_HOST]: none until the defaults change. */
    val DNS_FALLBACK: String? = null
}
