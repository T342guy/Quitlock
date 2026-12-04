package org.quitlock

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import org.quitlock.core.Bytes
import org.quitlock.core.Json
import java.io.File
import java.io.IOException
import java.security.MessageDigest

/**
 * Installs app updates that arrived in an accepted `update` bundle
 * (docs/src/protocol/bundles.md, "update"). This is the only way the app replaces
 * itself (invariant 10). As device owner it installs without a prompt.
 *
 * The staged APK lives in device-protected storage so a countdown that ends
 * before the first unlock after a reboot can still install it.
 */
class Updater(context: Context) {
    private val context = context.applicationContext
    private val dir = File(this.context.createDeviceProtectedStorageContext().noBackupFilesDir, "update")
    private val staged = File(dir, "staged.apk")
    private val main = Handler(Looper.getMainLooper())

    private val store get() = StateStore(context)

    /**
     * The APK's version name if it may replace this app: same package, the
     * same signing certificates, and a version code not lower than the
     * installed one. Null otherwise. Nothing is trusted from [apk] before this.
     */
    fun check(apk: ByteArray): String? {
        dir.mkdirs()
        val probe = File(dir, "check.apk")
        return try {
            probe.writeBytes(apk)
            val theirs = archiveInfo(probe) ?: return null
            val ours = installedInfo()
            if (theirs.packageName != context.packageName) return null
            if (theirs.longVersionCode < ours.longVersionCode) return null
            if (signers(theirs) != signers(ours) || signers(ours).isEmpty()) return null
            theirs.versionName ?: theirs.longVersionCode.toString()
        } catch (e: IOException) {
            null
        } finally {
            probe.delete()
        }
    }

    fun stage(apk: ByteArray): Boolean = try {
        dir.mkdirs()
        val partial = File(dir, "staged.apk.part")
        partial.writeBytes(apk)
        partial.renameTo(staged)
    } catch (e: IOException) {
        false
    }

    fun discard() {
        if (staged.exists()) staged.delete()
    }

    /**
     * Copy the staged APK into an installer session, checking its hash on
     * the way, so the bytes installed are exactly the bytes hashed. The
     * commit comes a moment later, so the computer gets its result before
     * the app restarts, and never while USB debugging is allowed. The
     * session's ID is stored, so a process that dies meanwhile does not
     * lose the update: upkeep commits it on the next start.
     */
    fun install(sha256: Bytes): Boolean {
        if (!staged.exists()) return false
        val installer = context.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
            setAppPackageName(context.packageName)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
            }
        }
        var id: Int? = null
        try {
            id = installer.createSession(params)
            installer.openSession(id).use { session ->
                val digest = MessageDigest.getInstance("SHA-256")
                session.openWrite("base.apk", 0, staged.length()).use { out ->
                    staged.inputStream().use { input ->
                        val buffer = ByteArray(64 * 1024)
                        while (true) {
                            val n = input.read(buffer)
                            if (n < 0) break
                            digest.update(buffer, 0, n)
                            out.write(buffer, 0, n)
                        }
                    }
                    session.fsync(out)
                }
                if (Bytes(digest.digest()) != sha256) {
                    session.abandon()
                    return false
                }
            }
        } catch (e: IOException) {
            id?.let { abandonQuietly(installer, it) }
            return false
        } catch (e: SecurityException) {
            id?.let { abandonQuietly(installer, it) }
            return false
        } finally {
            staged.delete()
        }
        val store = store
        store.updateSession?.takeIf { it != id }?.let { abandonQuietly(installer, it) }
        store.updateSession = id
        store.lastUpdateError = null
        // Give a result dialog or the RESULT frame a moment before the restart.
        main.postDelayed(::commitIfFree, COMMIT_DELAY_MS)
        return true
    }

    /**
     * Commit a written install session, unless USB debugging is allowed right
     * now: the restart would cut the window short with adb on until the new
     * version starts. Closing the window runs upkeep, which calls this again.
     */
    fun commitIfFree() {
        if (DebugWindow.isOpen) return
        val store = store
        val id = synchronized(this) {
            // Forgotten before the commit: a commit that works restarts the
            // app before any line after it runs.
            store.updateSession.also { if (it != null) store.updateSession = null }
        } ?: return
        val installer = context.packageManager.packageInstaller
        if (installer.getSessionInfo(id) == null) {
            store.lastUpdateError = "the written update was gone before it could be installed; send it again"
            return
        }
        val intent = Intent(context, UpdateResultReceiver::class.java)
        // Mutable: the installer adds the status extras to it.
        val callback = PendingIntent.getBroadcast(
            context, id, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_MUTABLE,
        )
        try {
            installer.openSession(id).use { it.commit(callback.intentSender) }
        } catch (e: IOException) {
            store.lastUpdateError = e.toString()
        } catch (e: SecurityException) {
            store.lastUpdateError = e.toString()
        }
    }

    private fun abandonQuietly(installer: PackageInstaller, id: Int) {
        try {
            installer.abandonSession(id)
        } catch (e: SecurityException) {
            // Already gone.
        }
    }

    @Suppress("DEPRECATION") // The int-flag overloads are the ones available on API 29 to 32.
    private fun archiveInfo(file: File): PackageInfo? =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            context.packageManager.getPackageArchiveInfo(
                file.path, PackageManager.PackageInfoFlags.of(PackageManager.GET_SIGNING_CERTIFICATES.toLong()),
            )
        } else {
            // Before API 33 an archive's certificates are only collected when
            // GET_SIGNATURES is asked for too; with GET_SIGNING_CERTIFICATES
            // alone, signingInfo comes back null (seen on API 29).
            context.packageManager.getPackageArchiveInfo(
                file.path, PackageManager.GET_SIGNING_CERTIFICATES or PackageManager.GET_SIGNATURES,
            )
        }

    @Suppress("DEPRECATION")
    private fun installedInfo(): PackageInfo =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            context.packageManager.getPackageInfo(
                context.packageName, PackageManager.PackageInfoFlags.of(PackageManager.GET_SIGNING_CERTIFICATES.toLong()),
            )
        } else {
            context.packageManager.getPackageInfo(context.packageName, PackageManager.GET_SIGNING_CERTIFICATES)
        }

    /** The certificates that sign the APK's contents, as hex, so they compare by value. */
    private fun signers(info: PackageInfo): Set<String> =
        info.signingInfo?.apkContentsSigners.orEmpty().map { it.toCharsString() }.toSet()

    private companion object {
        const val COMMIT_DELAY_MS = 1500L
    }
}

/** Where the installer reports how an update went. On success the app has already restarted. */
class UpdateResultReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
        if (status == PackageInstaller.STATUS_SUCCESS) return
        val message = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)
        val error = "status $status" + (message?.let { ": $it" } ?: "")
        StateStore(context).lastUpdateError = error
        Events.get(context).record("update", mapOf("step" to Json.Str("failed"), "error" to Json.Str(error.take(300))))
    }
}
