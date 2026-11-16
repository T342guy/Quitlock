package org.quitlock.core

import org.bouncycastle.crypto.generators.Argon2BytesGenerator
import org.bouncycastle.crypto.params.Argon2Parameters
import java.security.MessageDigest
import java.security.SecureRandom

/** How a person proves who they are on the phone (spec section 6, "Phone secrets"). */
enum class SecretKind(val wire: String) {
    PIN("pin"),
    PASSWORD("password"),

    /** The phone's own screen lock, confirmed by Android. Owner only; nothing is stored. */
    SCREEN_LOCK("screen_lock");

    companion object {
        fun of(wire: String): SecretKind? = entries.firstOrNull { it.wire == wire }
    }
}

/**
 * A phone secret as stored: never the secret, only an Argon2id hash with its
 * salt and parameters. A [SecretKind.SCREEN_LOCK] has no hash.
 */
data class PhoneSecret(
    val kind: SecretKind,
    val salt: Bytes? = null,
    val hash: Bytes? = null,
    val memoryKib: Int = 0,
    val iterations: Int = 0,
)

/** Wrong guesses for one role, and the wait before the next try. */
data class Lockout(val failures: Int = 0, val wait: Countdown? = null)

/**
 * The change that waits on the phone for approvals (protocol/SPEC.md 5.1):
 * the envelope as received (payload and the signatures that verified, with no
 * APK), and the roles approved on the phone with how ([PhoneApproval]).
 */
data class Waiting(
    val envelope: Bytes,
    val phoneApprovals: Map<Role, PhoneApproval> = emptyMap(),
    /** For an update: the version of the APK staged when it arrived. */
    val updateVersion: String? = null,
)

/** How an approval on the phone was given, for the event log. */
enum class PhoneApproval(val wire: String) { SECRET("phone"), TAP("tap") }

/** Rules for what a PIN or a password may be, on the phone. */
object SecretRules {
    const val PIN_MIN = 6
    const val PIN_MAX = 32
    const val PASSWORD_MIN = 8
    const val PASSWORD_MAX = 128

    /** Five wrong tries are free; then 30 seconds, doubling, at most an hour. */
    const val FREE_TRIES = 5
    private const val FIRST_WAIT_MS = 30_000L
    private const val MAX_WAIT_MS = 60L * 60 * 1000

    /** How long the next try must wait after [failures] wrong ones in a row. */
    fun waitAfter(failures: Int): Long {
        if (failures < FREE_TRIES) return 0
        val doublings = (failures - FREE_TRIES).coerceAtMost(20)
        return (FIRST_WAIT_MS shl doublings).coerceAtMost(MAX_WAIT_MS)
    }

    /** Whether [secret] is acceptable as a new secret of [kind]. */
    fun valid(kind: SecretKind, secret: String): Boolean = when (kind) {
        SecretKind.PIN -> secret.length in PIN_MIN..PIN_MAX && secret.all { it in '0'..'9' }
        // Printable ASCII only: QuitLock's own keyboard types nothing else, and
        // it leaves no question of Unicode normalisation.
        SecretKind.PASSWORD -> secret.length in PASSWORD_MIN..PASSWORD_MAX && secret.all { it in ' '..'~' }
        SecretKind.SCREEN_LOCK -> secret.isEmpty()
    }
}

/**
 * Argon2id over a phone secret. The parameters are stored with each hash, so
 * they can be raised later; tests pass small ones to stay fast.
 */
class SecretHasher(
    private val memoryKib: Int = 64 * 1024,
    private val iterations: Int = 3,
    private val random: SecureRandom = SecureRandom(),
) {
    fun create(kind: SecretKind, secret: String): PhoneSecret {
        require(SecretRules.valid(kind, secret)) { "not a valid ${kind.wire}" }
        if (kind == SecretKind.SCREEN_LOCK) return PhoneSecret(kind)
        val salt = ByteArray(16).also(random::nextBytes)
        return PhoneSecret(kind, Bytes(salt), derive(secret, salt, memoryKib, iterations), memoryKib, iterations)
    }

    /** Whether [secret] matches [stored]. Always false for a screen lock, which Android checks. */
    fun matches(stored: PhoneSecret, secret: String): Boolean {
        val salt = stored.salt ?: return false
        val hash = stored.hash ?: return false
        // A corrupt record must not turn into a huge allocation.
        if (stored.memoryKib !in 8..(1 shl 20) || stored.iterations !in 1..64) return false
        val derived = derive(secret, salt.toByteArray(), stored.memoryKib, stored.iterations)
        return MessageDigest.isEqual(derived.toByteArray(), hash.toByteArray())
    }

    private fun derive(secret: String, salt: ByteArray, memoryKib: Int, iterations: Int): Bytes {
        val params = Argon2Parameters.Builder(Argon2Parameters.ARGON2_id)
            .withVersion(Argon2Parameters.ARGON2_VERSION_13)
            .withSalt(salt)
            .withMemoryAsKB(memoryKib)
            .withIterations(iterations)
            .withParallelism(1)
            .build()
        val out = ByteArray(32)
        val generator = Argon2BytesGenerator()
        generator.init(params)
        generator.generateBytes(secret.toByteArray(Charsets.UTF_8), out)
        return Bytes(out)
    }
}

/** The short form people compare: the first 8 bytes of the key ID, `A1B2 C3D4 E5F6 0718`. */
fun fingerprint(publicKey: Bytes): String =
    keyId(publicKey).toHex().take(16).uppercase().chunked(4).joinToString(" ")
