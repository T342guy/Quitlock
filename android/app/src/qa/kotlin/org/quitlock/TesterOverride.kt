package org.quitlock

import android.content.Context
import java.security.MessageDigest

/**
 * Tester builds only (build type qa, so source set src/qa): the override code removes QuitLock at once, armed or
 * not. The APK holds only the code's SHA-256, set by app/build.gradle.kts
 * from android/tester-code.txt on the computer that built it. The code has
 * 100 random bits, so the hash cannot be worked back to it.
 */
object TesterOverride {
    val hook: TesterOverrideHook? = object : TesterOverrideHook {
        override fun removeNow(context: Context, typed: String): Enforcer.Result? {
            if (!matches(typed)) return null
            return InstantRemoval.run(context, "tester_override")
        }
    }

    // Crockford's base32, read as build.gradle.kts writes it.
    private const val ALPHABET = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"

    private fun matches(typed: String): Boolean {
        val code = typed.uppercase().replace('O', '0').replace('I', '1').replace('L', '1').filter { it in ALPHABET }
        val hash = MessageDigest.getInstance("SHA-256").digest("quitlock tester override\n$code".toByteArray())
        val expected = BuildConfig.TESTER_CODE_SHA256.chunked(2).map { it.toInt(16).toByte() }.toByteArray()
        return expected.size == 32 && MessageDigest.isEqual(hash, expected)
    }
}
