package org.quitlock.core

/** What applying an action needs from the device. */
interface Effects {
    /**
     * Make the stored config take effect now. Returns false if it could not
     * be enforced.
     */
    fun enforce(): Boolean

    /** Disarm and tear down: the end of QuitLock on this phone. */
    fun exit()

    /**
     * Keys and a config were just enrolled. The owner chose to set the phone
     * up, so a removal left unfinished must not go on and wipe it.
     */
    fun enrolled() {}

    /**
     * Whether [apk] may replace the installed app: same package, signed with
     * the same certificate, version not lower. Returns its version name, or
     * null if it may not. [apk] is untrusted bytes.
     */
    fun checkUpdate(apk: ByteArray): String?

    /** Keep [apk] durably until it is installed or discarded. Returns false on failure. */
    fun stageUpdate(apk: ByteArray): Boolean

    /**
     * Install the staged APK if its SHA-256 is still [sha256], and discard it
     * either way. The install may finish after this returns, and the app is
     * restarted when it does. Returns false if it could not be started.
     */
    fun installUpdate(sha256: Bytes): Boolean

    /** Delete a staged APK, if there is one. Called often; must be cheap when there is none. */
    fun discardUpdate()
}
