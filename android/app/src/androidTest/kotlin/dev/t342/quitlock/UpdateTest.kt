package dev.t342.quitlock

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import dev.t342.quitlock.core.sha256
import java.io.File

/**
 * The APK checks an update goes through on this Android version. Installing
 * would restart the app and end the test, so the install itself is checked
 * by hand (docs/src/dev/platform-facts.md, item 6); here the app's own APK stands in for an update:
 * same package, same signer, same version.
 */
@RunWith(AndroidJUnit4::class)
class UpdateTest {
    private val ownApk: ByteArray get() = File(Device.context.packageCodePath).readBytes()

    @Test
    fun ownApkIsAcceptedAsAnUpdate() {
        val version = Updater(Device.context).check(ownApk)
        assertEquals(BuildConfig.VERSION_NAME, version)
    }

    @Test
    fun otherFilesAreRejected() {
        val updater = Updater(Device.context)
        assertNull(updater.check(ByteArray(0)))
        assertNull(updater.check("not an apk".toByteArray()))
        // The same APK with one byte changed no longer verifies.
        val damaged = ownApk.also { it[it.size / 2] = (it[it.size / 2] + 1).toByte() }
        assertNull(updater.check(damaged))
    }

    @Test
    fun stagedApkIsDiscardedAndAWrongHashIsNotInstalled() {
        val updater = Updater(Device.context)
        val apk = ownApk
        assertTrue(updater.stage(apk))
        // A hash that does not match what is staged: nothing is installed,
        // and the staged file is gone either way.
        val wrong = sha256(apk + byteArrayOf(0))
        assertFalse(updater.install(wrong))
        assertFalse(updater.install(sha256(apk)))

        assertTrue(updater.stage(apk))
        updater.discard()
        assertFalse(updater.install(sha256(apk)))
    }
}
