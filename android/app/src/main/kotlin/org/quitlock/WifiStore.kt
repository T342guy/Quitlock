package org.quitlock

import android.content.Context
import dev.t342.tracemark.logger
import org.quitlock.core.Bytes
import org.quitlock.core.LinkCert
import org.quitlock.core.X25519Keys

/** The developer log (docs/src/dev/debugging.md): a key made, computers forgotten. Never the key. */
private val trace = logger("WifiStore")

/**
 * What the phone keeps for the Wi-Fi link (docs/src/protocol/wifi.md): the
 * key that proves to a computer that it reached this phone, and when
 * computers were last forgotten. In a file of its own in device-protected
 * storage, as [CircleStore] is, so that a removal finishing before the first
 * unlock can clear it, and out of backups like everything QuitLock stores
 * (res/xml/data_extraction_rules.xml). The key changes nothing on the phone.
 */
class WifiStore(context: Context) {
    private val prefs = context.applicationContext.createDeviceProtectedStorageContext()
        .getSharedPreferences(FILE, Context.MODE_PRIVATE)

    /** The phone's X25519 private key, made the first time it is needed. */
    fun privateKey(): ByteArray = synchronized(LOCK) {
        val stored = prefs.all[KEY_PRIVATE]
        (stored as? String)?.let { Bytes.fromHex(it, X25519Keys.SIZE) }?.let { return it.toByteArray() }
        if (stored != null) trace.error("the stored Wi-Fi key could not be read", "then" to "a new one is made; computers must connect by cable once")
        val made = X25519Keys.newPrivate()
        check(prefs.edit().putString(KEY_PRIVATE, Bytes(made).toHex()).commit()) { "could not save the Wi-Fi key" }
        trace.info("made this phone's Wi-Fi key")
        made
    }

    /**
     * The public key a computer remembers (the hello's `wifi_key`), or null
     * if there is none and one cannot be saved: connecting by cable must
     * work even then.
     */
    fun publicKey(): Bytes? = try {
        Bytes(X25519Keys.publicOf(privateKey()))
    } catch (e: RuntimeException) {
        trace.error("no Wi-Fi key for the hello", "then" to "the computer is not told of the Wi-Fi link", cause = e)
        null
    }

    /** Certificates made before this no longer admit a computer; null if computers were never forgotten. */
    val forgetMs: Long?
        get() = long(KEY_FORGET)

    /** A certificate made at [issuedMs] admitted a computer. */
    fun admitted(issuedMs: Long) = synchronized(LOCK) {
        if (issuedMs > (long(KEY_LAST_ISSUED) ?: 0)) save { putLong(KEY_LAST_ISSUED, issuedMs) }
    }

    /** **Forget computers on Wi-Fi**: every certificate made until now ([nowMs]) stops working. */
    fun forgetComputers(nowMs: Long) = synchronized(LOCK) {
        save { putLong(KEY_FORGET, LinkCert.forgetTime(nowMs, long(KEY_LAST_ISSUED))) }
        trace.info("computers on Wi-Fi forgotten")
    }

    /** Part of a removal, which nothing here may stop: never throws. */
    fun clear() = synchronized(LOCK) {
        try {
            save { clear() }
        } catch (e: RuntimeException) {
            trace.error("could not clear the Wi-Fi link's state", "then" to "the removal goes on; without an enrolment nothing listens", cause = e)
        }
    }

    private fun long(name: String): Long? = prefs.all[name] as? Long

    private inline fun save(change: android.content.SharedPreferences.Editor.() -> Unit) {
        check(prefs.edit().apply(change).commit()) { "could not save the Wi-Fi link's state" }
    }

    internal companion object {
        const val FILE = "quitlock_wifi"
        const val KEY_PRIVATE = "private_key"
        const val KEY_FORGET = "forget_ms"
        const val KEY_LAST_ISSUED = "last_issued_ms"

        /** One for every instance: they share the file. */
        val LOCK = Any()
    }
}
