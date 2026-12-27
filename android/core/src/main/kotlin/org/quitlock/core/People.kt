package org.quitlock.core

import org.bouncycastle.crypto.generators.Argon2BytesGenerator
import org.bouncycastle.crypto.params.Argon2Parameters
import java.security.MessageDigest
import java.security.SecureRandom

/**
 * How a person proves who they are on the phone (docs/src/design/authorisation.md,
 * "Phone secrets"): the PIN or password of their key on the computer, which
 * sends its hash in a `phone_secret` bundle.
 */
enum class SecretKind(val wire: String) {
    PIN("pin"),
    PASSWORD("password");

    companion object {
        fun of(wire: String): SecretKind? = entries.firstOrNull { it.wire == wire }
    }
}

/**
 * A phone secret as stored: never the secret, only an Argon2id hash with its
 * salt and parameters, as the computer made it (`phone_secret`).
 */
data class PhoneSecret(
    val kind: SecretKind,
    val salt: Bytes,
    val hash: Bytes,
    val memoryKib: Int,
    val iterations: Int,
) {
    companion object {
        /**
         * The parameters a `phone_secret` may carry. At least what the
         * computer's key files use, so the phone is never the weaker copy;
         * at most what a phone can check in a few seconds.
         */
        val MEMORY_KIB = 64 * 1024..256 * 1024
        val ITERATIONS = 3..16
    }
}

/** Wrong guesses for one role, and the wait before the next try. */
data class Lockout(val failures: Int = 0, val wait: Countdown? = null)

/**
 * The change that waits on the phone for approvals (docs/src/protocol/verification.md, "Waiting changes"):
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
    }
}

/**
 * Argon2id over a phone secret, the same as the computer computes it
 * (desktop/core/src/phone_secret.rs). The `phone_secret_*` vectors in
 * protocol/vectors/bundles.json are made from a known password, which
 * SessionAndProcessorTest checks against. The phone only checks: the hash comes from
 * the computer. [create] makes one the same way, for tests; tests pass small
 * parameters to stay fast.
 */
class SecretHasher(
    private val memoryKib: Int = 64 * 1024,
    private val iterations: Int = 3,
    private val random: SecureRandom = SecureRandom(),
) {
    fun create(kind: SecretKind, secret: String): PhoneSecret {
        require(SecretRules.valid(kind, secret)) { "not a valid ${kind.wire}" }
        val salt = ByteArray(16).also(random::nextBytes)
        return PhoneSecret(kind, Bytes(salt), derive(secret, salt, memoryKib, iterations), memoryKib, iterations)
    }

    /** Whether [secret] matches [stored]. */
    fun matches(stored: PhoneSecret, secret: String): Boolean {
        // A corrupt record must not turn into a huge allocation.
        if (stored.memoryKib !in 8..(1 shl 20) || stored.iterations !in 1..64) return false
        val derived = derive(secret, stored.salt.toByteArray(), stored.memoryKib, stored.iterations)
        return MessageDigest.isEqual(derived.toByteArray(), stored.hash.toByteArray())
    }

    fun derive(secret: String, salt: ByteArray, memoryKib: Int, iterations: Int): Bytes {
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

/**
 * The people part of an [Enrolment] (phone secrets, the waiting change, the
 * short windows and lockouts) as one canonical JSON object, for storage. It
 * is saved together with the rest of the enrolment, in one commit.
 */
object PeopleCodec {
    private fun countdown(c: Countdown) = Json.Obj(
        mapOf(
            "remaining_ms" to Json.Num(c.remainingMs.coerceAtLeast(0)),
            "wall_ms" to Json.Num(c.wallMs.coerceAtLeast(0)),
            "elapsed_ms" to Json.Num(c.elapsedMs.coerceAtLeast(0)),
            "boot_count" to Json.Num(c.bootCount.coerceAtLeast(0)),
        )
    )

    private fun countdown(j: Json?): Countdown? {
        val o = j as? Json.Obj ?: return null
        fun n(k: String) = (o[k] as? Json.Num)?.value
        return Countdown(n("remaining_ms") ?: return null, n("wall_ms") ?: return null, n("elapsed_ms") ?: return null, n("boot_count") ?: return null)
    }

    /** The same fields as a `phone_secret` body has, without the role. */
    fun secret(s: PhoneSecret): Json.Obj = Json.Obj(
        linkedMapOf(
            "kind" to Json.Str(s.kind.wire),
            "salt" to Json.Str(s.salt.toHex()),
            "hash" to Json.Str(s.hash.toHex()),
            "memory_kib" to Json.Num(s.memoryKib.toLong()),
            "iterations" to Json.Num(s.iterations.toLong()),
        )
    )

    /** A stored secret; null if any part is missing or unreadable (the screen lock some earlier dev builds stored, say). */
    fun secret(j: Json?): PhoneSecret? {
        val o = j as? Json.Obj ?: return null
        val kind = SecretKind.of((o["kind"] as? Json.Str)?.value ?: return null) ?: return null
        return PhoneSecret(
            kind,
            (o["salt"] as? Json.Str)?.let { Bytes.fromHex(it.value, 16) } ?: return null,
            (o["hash"] as? Json.Str)?.let { Bytes.fromHex(it.value, 32) } ?: return null,
            ((o["memory_kib"] as? Json.Num)?.value ?: return null).toInt(),
            ((o["iterations"] as? Json.Num)?.value ?: return null).toInt(),
        )
    }

    private fun <T> byRole(map: Map<Role, T>, encode: (T) -> Json) = Json.Obj(map.entries.associate { (r, v) -> r.wire to encode(v) })
    private fun <T> byRole(j: Json?, decode: (Json?) -> T?): Map<Role, T> =
        (j as? Json.Obj)?.fields?.mapNotNull { (k, v) -> Role.entries.firstOrNull { it.wire == k }?.let { r -> decode(v)?.let { r to it } } }?.toMap().orEmpty()

    private fun hex(bytes: Bytes): String = bytes.toHex()
    private fun unhex(text: String): Bytes? {
        if (text.length % 2 != 0 || !text.all { it in '0'..'9' || it in 'a'..'f' }) return null
        return Bytes(ByteArray(text.length / 2) { text.substring(it * 2, it * 2 + 2).toInt(16).toByte() })
    }

    fun encode(e: Enrolment): Json.Obj {
        val f = linkedMapOf<String, Json>()
        e.ownerSecret?.let { f["owner_secret"] = secret(it) }
        e.partnerSecret?.let { f["partner_secret"] = secret(it) }
        if (e.ownerScreenLock) f["owner_screen_lock"] = Json.Bool(true)
        e.waiting?.let { w ->
            val wf = linkedMapOf<String, Json>(
                "envelope" to Json.Str(hex(w.envelope)),
                "approvals" to byRole(w.phoneApprovals) { Json.Str(it.wire) },
            )
            w.updateVersion?.let { wf["update_version"] = Json.Str(it) }
            f["waiting"] = Json.Obj(wf)
        }
        e.partnerReady?.let { f["partner_ready"] = countdown(it) }
        if (e.lockouts.isNotEmpty()) {
            f["lockouts"] = byRole(e.lockouts) { l ->
                val lf = linkedMapOf<String, Json>("failures" to Json.Num(l.failures.toLong()))
                l.wait?.let { lf["wait"] = countdown(it) }
                Json.Obj(lf)
            }
        }
        return Json.Obj(f)
    }

    /** [base] with the people fields from [j]. Anything unreadable is left out, never guessed. */
    fun decode(j: Json.Obj, base: Enrolment): Enrolment {
        val w = j["waiting"] as? Json.Obj
        val waiting = w?.let {
            val envelope = (it["envelope"] as? Json.Str)?.value?.let(::unhex) ?: return@let null
            Waiting(
                envelope,
                byRole(it["approvals"]) { a -> PhoneApproval.entries.firstOrNull { p -> p.wire == (a as? Json.Str)?.value } },
                (it["update_version"] as? Json.Str)?.value,
            )
        }
        val ownerSecret = secret(j["owner_secret"])
        return base.copy(
            ownerSecret = ownerSecret,
            partnerSecret = secret(j["partner_secret"]),
            // Off in a store from before it existed, and never without the secret it stands in for.
            ownerScreenLock = ownerSecret != null && j["owner_screen_lock"] == Json.Bool(true),
            waiting = waiting,
            partnerReady = countdown(j["partner_ready"]),
            lockouts = byRole(j["lockouts"]) { l ->
                val o = l as? Json.Obj ?: return@byRole null
                Lockout(((o["failures"] as? Json.Num)?.value ?: 0).toInt(), countdown(o["wait"]))
            },
        )
    }
}
