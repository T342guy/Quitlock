/* A server's address as a person types it. */
package org.quitlock.circle.protocol

import java.net.URI
import java.net.URISyntaxException

/**
 * Where a group's server is. [name] is the host, with the port when it is not
 * the usual one, and goes in every signed message, so that a message for one
 * server is worth nothing to another.
 */
data class ServerAddress(val url: String, val name: String) {
    companion object {
        /**
         * The address in [text], or null if it is not one. HTTPS always,
         * except to this same computer, for trying a server out.
         */
        fun parse(text: String): ServerAddress? {
            val typed = text.trim().trimEnd('/')
            val uri = try {
                URI(if ("://" in typed) typed else "https://$typed")
            } catch (e: URISyntaxException) {
                return null
            }
            val host = uri.host?.lowercase() ?: return null
            if (!uri.rawPath.isNullOrEmpty() || uri.rawQuery != null || uri.rawFragment != null || uri.rawUserInfo != null) return null
            val scheme = uri.scheme.lowercase()
            if (scheme != "https" && !(scheme == "http" && host in THIS_COMPUTER)) return null
            val usual = if (scheme == "https") 443 else 80
            val name = if (uri.port == -1 || uri.port == usual) host else "$host:${uri.port}"
            return ServerAddress("$scheme://$name", name)
        }

        private val THIS_COMPUTER = setOf("localhost", "127.0.0.1")
    }
}
