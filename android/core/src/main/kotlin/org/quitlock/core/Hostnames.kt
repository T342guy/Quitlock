package org.quitlock.core

/**
 * DNS host names as the config holds them (docs/src/design/config.md): the
 * DNS filter and its fallback. The desktop library has the same rules
 * (`desktop/core/src/config.rs`), and both pass protocol/vectors/classifier.json.
 */
object Hostnames {
    private val label = Regex("[A-Za-z0-9]([A-Za-z0-9-]{0,61}[A-Za-z0-9])?")

    /**
     * A fully qualified DNS host name: at least two labels, each of letters,
     * digits and inner hyphens, 253 characters at most, and not an IP address.
     */
    fun isValid(host: String): Boolean {
        if (host.isEmpty() || host.length > 253) return false
        val labels = host.split('.')
        if (labels.size < 2 || !labels.all(label::matches)) return false
        // A top-level label that is all digits means a dotted IPv4 address.
        return !labels.last().all(Char::isDigit)
    }

    /**
     * Who runs [host], as far as its name tells: its registered domain, in
     * lower case. That is the last two labels (`cleanbrowsing.org`), or the
     * last three under a country's generic second level (`example.co.uk`). A
     * provider known to use two domains is named by one of them ([ALIASES]).
     *
     * A fallback filter on the same provider as the primary would most likely
     * fail with it, which is what the fallback is for
     * (docs/src/design/config.md, "Fields"). [host] must be [isValid].
     */
    fun provider(host: String): String {
        val labels = host.lowercase().split('.')
        val n = labels.size
        val countryGeneric = n >= 3 && labels[n - 1].length == 2 && labels[n - 2] in COUNTRY_SECOND_LEVELS
        val domain = labels.takeLast(if (countryGeneric) 3 else 2).joinToString(".")
        return ALIASES[domain] ?: domain
    }

    /** Whether [a] and [b] look like the same provider ([provider]). */
    fun sameProvider(a: String, b: String): Boolean = provider(a) == provider(b)

    /** Generic second levels under country domains, as in `co.uk` or `com.au`. */
    private val COUNTRY_SECOND_LEVELS = setOf(
        "ac", "co", "com", "edu", "go", "gob", "gov", "ltd", "mil", "ne", "net", "nic", "or", "org", "plc",
    )

    /** Providers with resolvers under more than one domain: domain to the one that names the provider. */
    private val ALIASES = mapOf(
        // Cloudflare's resolver is also one.one.one.one (1.1.1.1).
        "one.one" to "cloudflare-dns.com",
    )
}
