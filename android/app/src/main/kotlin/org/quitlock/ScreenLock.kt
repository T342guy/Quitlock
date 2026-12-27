package org.quitlock

import android.annotation.TargetApi
import android.app.Activity
import android.app.KeyguardManager
import android.content.Context
import android.hardware.biometrics.BiometricManager.Authenticators
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.security.keystore.UserNotAuthenticatedException
import dev.t342.tracemark.logger
import org.quitlock.core.ScreenLockOff
import org.quitlock.core.SecretCheck
import java.security.GeneralSecurityException
import java.security.KeyStore
import java.security.ProviderException
import java.security.UnrecoverableKeyException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey

/** What Android's dialog answered, never what was typed or touched there. */
private val trace = logger("ScreenLock")

/**
 * The phone's screen lock standing in for the owner's phone PIN or password
 * (docs/src/design/authorisation.md, "The screen lock"): Android's own dialog
 * for a fingerprint, face, pattern or passcode, which tells QuitLock only
 * whether it was right.
 *
 * It holds only for the screen lock there was when the owner turned it on.
 * With that lock removed, whoever holds the phone could set one of their own,
 * so a key in Android's keystore marks it: Android destroys such a key when
 * the screen lock is removed, and keeps it when a PIN or pattern is changed,
 * which takes the old one (docs/src/dev/platform-facts.md, item 47). The key
 * protects nothing and is never used.
 */
object ScreenLock {
    private const val KEYSTORE = "AndroidKeyStore"
    private const val MARKER = "quitlock.screen_lock"
    private const val CIPHER = "AES/GCM/NoPadding"

    /** Whether the phone has a pattern, PIN or password. */
    fun isSet(context: Context): Boolean = context.getSystemService(KeyguardManager::class.java)?.isDeviceSecure == true

    /**
     * Turn it on with the owner's [secret]. Null if the phone could not keep
     * the marker; it is then off. Slow: call it off the main thread.
     */
    fun turnOn(core: Core, secret: String): SecretCheck? {
        val check = core.processor.turnOnScreenLock(secret)
        // Only after the right secret, or a wrong one could renew the marker of a lock that is gone.
        if (check != SecretCheck.Right) return check
        return try {
            mark()
            check
        } catch (e: GeneralSecurityException) {
            notMarked(core, e)
        } catch (e: ProviderException) {
            notMarked(core, e)
        }
    }

    private fun notMarked(core: Core, e: Exception): SecretCheck? {
        trace.error("could not mark the screen lock", "then" to "it stays off, and the phone PIN or password approves", cause = e)
        core.processor.turnOffScreenLock(ScreenLockOff.TURNED_OFF)
        return null
    }

    /**
     * Whether the screen lock may approve for the owner now. Turns that off
     * for good if the lock it was turned on with is gone. Call it off the
     * main thread, each time before [ask].
     */
    fun on(core: Core): Boolean {
        if (!core.processor.people().ownerScreenLock) return false
        val marked = try {
            markerHolds()
        } catch (e: GeneralSecurityException) {
            return unreadable(e)
        } catch (e: ProviderException) {
            return unreadable(e)
        }
        if (!marked) core.processor.turnOffScreenLock(ScreenLockOff.LOCK_REMOVED)
        return marked
    }

    private fun unreadable(e: Exception): Boolean {
        trace.warn("could not read the screen lock's marker", "then" to "the phone PIN or password is asked for this time", cause = e)
        return false
    }

    private fun mark() {
        val spec = KeyGenParameterSpec.Builder(MARKER, KeyProperties.PURPOSE_ENCRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setUserAuthenticationRequired(true)
        // For a time, not each use: a key for each use also needs a fingerprint or face to be set up.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            spec.setUserAuthenticationParameters(1, KeyProperties.AUTH_BIOMETRIC_STRONG or KeyProperties.AUTH_DEVICE_CREDENTIAL)
        } else {
            @Suppress("DEPRECATION")
            spec.setUserAuthenticationValidityDurationSeconds(1)
        }
        KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE).run {
            init(spec.build())
            generateKey()
        }
    }

    /** Android 10 keeps a destroyed key's name and fails to read the key; later versions drop the name too. */
    private fun markerHolds(): Boolean {
        val store = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        return try {
            val key = store.getKey(MARKER, null) as? SecretKey ?: return false
            Cipher.getInstance(CIPHER).init(Cipher.ENCRYPT_MODE, key)
            true
        } catch (_: UserNotAuthenticatedException) {
            true // It is there, and nobody has just unlocked the phone.
        } catch (_: KeyPermanentlyInvalidatedException) {
            false
        } catch (_: UnrecoverableKeyException) {
            false
        }
    }

    /**
     * Android's dialog over [host], with [title]. [answer] gets whether the
     * screen lock was confirmed, on the main thread: false for Cancel and for
     * any fault. It gets nothing if the screen was left meanwhile. Android
     * counts wrong tries itself.
     */
    fun ask(host: QuitLockActivity, title: String, detail: String, answer: (Boolean) -> Unit) {
        if (host.screenLockDialog != null) return // A second tap on the button behind it.
        trace.info("screen lock asked for", "screen" to host.javaClass.simpleName)
        val dialog = CancellationSignal()
        host.screenLockDialog = dialog
        val done = { right: Boolean ->
            host.screenLockDialog = null
            if (!host.isDestroyed) answer(right)
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) prompt(host, title, detail, dialog, done) else confirm(host, title, detail, done)
    }

    @TargetApi(Build.VERSION_CODES.R)
    private fun prompt(host: QuitLockActivity, title: String, detail: String, dialog: CancellationSignal, done: (Boolean) -> Unit) {
        BiometricPrompt.Builder(host).setTitle(title).setSubtitle(detail)
            .setAllowedAuthenticators(Authenticators.BIOMETRIC_STRONG or Authenticators.DEVICE_CREDENTIAL)
            .build()
            .authenticate(dialog, host.mainExecutor, object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    trace.info("screen lock confirmed")
                    done(true)
                }

                override fun onAuthenticationError(code: Int, words: CharSequence?) {
                    val left = !host.onScreen
                    trace.info("screen lock not confirmed", "code" to code, "then" to if (left) "nothing: the screen was left" else "the phone PIN or password is asked for")
                    // Opened now, the panel would wait there for whoever opens QuitLock next.
                    if (left) host.screenLockDialog = null else done(false)
                }
            })
    }

    /**
     * Android 10. BiometricPrompt has the same dialog there, but reports a
     * cancel as soon as someone with a fingerprint chooses their PIN
     * instead, and never says that the PIN was right (platform facts, item 47).
     */
    private fun confirm(host: QuitLockActivity, title: String, detail: String, done: (Boolean) -> Unit) {
        @Suppress("DEPRECATION")
        val intent = host.getSystemService(KeyguardManager::class.java)?.createConfirmDeviceCredentialIntent(title, detail)
        val asked = intent != null && host.startForResult(intent) { code, _ ->
            trace.info("screen lock answered", "result" to code)
            // The answer comes just before this screen is back, and QuitLock's own panel needs it to be.
            host.main.post { done(code == Activity.RESULT_OK) }
        }
        if (!asked) {
            trace.warn("Android has no screen for the screen lock", "then" to "the phone PIN or password is asked for")
            done(false)
        }
    }
}
