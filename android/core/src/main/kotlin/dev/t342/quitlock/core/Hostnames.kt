package dev.t342.quitlock.core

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
}
