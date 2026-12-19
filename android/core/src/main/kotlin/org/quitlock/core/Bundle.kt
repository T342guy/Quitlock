package org.quitlock.core

import org.bouncycastle.math.ec.rfc8032.Ed25519
import java.security.MessageDigest

/** Key roles. */
enum class Role(val wire: String) { OWNER("owner"), PARTNER("partner") }

/** A 32-byte value (public key, key ID, hash) with value equality. */
class Bytes(bytes: ByteArray) {
    private val data = bytes.copyOf()
    val size: Int get() = data.size
    fun toByteArray(): ByteArray = data.copyOf()
    fun toHex(): String = data.joinToString("") { "%02x".format(it) }
    override fun equals(other: Any?): Boolean = other is Bytes && data.contentEquals(other.data)
    override fun hashCode(): Int = data.contentHashCode()
    override fun toString(): String = toHex()

    companion object {
        /** Lowercase hex of exactly [byteLength] bytes, or null. */
        fun fromHex(text: String, byteLength: Int): Bytes? {
            if (text.length != byteLength * 2) return null
            if (!text.all { it in '0'..'9' || it in 'a'..'f' }) return null
            return Bytes(ByteArray(byteLength) { text.substring(it * 2, it * 2 + 2).toInt(16).toByte() })
        }
    }
}

fun sha256(bytes: ByteArray): Bytes = Bytes(MessageDigest.getInstance("SHA-256").digest(bytes))

/** A key is identified by the SHA-256 of its public key. */
fun keyId(publicKey: Bytes): Bytes = sha256(publicKey.toByteArray())

class SignatureEntry(val keyId: Bytes, val signature: ByteArray)

/** The binary frame: payload bytes exactly as received, and the signatures over them. */
class Envelope(val payload: ByteArray, val signatures: List<SignatureEntry>, val trailingBytes: Int) {
    companion object {
        private val MAGIC = byteArrayOf(0x51, 0x4c, 0x42, 0x31) // "QLB1"
        const val MAX_PAYLOAD = 1 shl 20
        /** Enough for an owner, ten partners and a partner key being added. */
        const val MAX_SIGNATURES = 16

        /** Owner keys an enrolment may list. */
        const val MAX_OWNER_KEYS = 8
        private const val KEY_ID_LENGTH = 32
        private const val SIGNATURE_LENGTH = 64

        /** Null if [bytes] does not start with a well-formed envelope. */
        fun decode(bytes: ByteArray): Envelope? {
            if (bytes.size < 9) return null
            for (i in MAGIC.indices) if (bytes[i] != MAGIC[i]) return null
            // Read as unsigned 32-bit, in a Long so it cannot go negative.
            var length = 0L
            for (i in 4 until 8) length = (length shl 8) or (bytes[i].toLong() and 0xff)
            if (length > MAX_PAYLOAD) return null
            val payloadEnd = 8 + length.toInt()
            if (bytes.size < payloadEnd + 1) return null
            val count = bytes[payloadEnd].toInt() and 0xff
            if (count > MAX_SIGNATURES) return null
            var at = payloadEnd + 1
            if (bytes.size < at + count * (KEY_ID_LENGTH + SIGNATURE_LENGTH)) return null
            val signatures = List(count) {
                val id = Bytes(bytes.copyOfRange(at, at + KEY_ID_LENGTH))
                val sig = bytes.copyOfRange(at + KEY_ID_LENGTH, at + KEY_ID_LENGTH + SIGNATURE_LENGTH)
                at += KEY_ID_LENGTH + SIGNATURE_LENGTH
                SignatureEntry(id, sig)
            }
            return Envelope(bytes.copyOfRange(8, payloadEnd), signatures, bytes.size - at)
        }

        /** The envelope for [payload] with [signatures], in the order given. */
        fun encode(payload: ByteArray, signatures: List<SignatureEntry>): ByteArray {
            require(payload.size <= MAX_PAYLOAD && signatures.size <= MAX_SIGNATURES)
            val out = java.io.ByteArrayOutputStream()
            out.write(MAGIC)
            val n = payload.size
            out.write(byteArrayOf((n ushr 24).toByte(), (n ushr 16).toByte(), (n ushr 8).toByte(), n.toByte()))
            out.write(payload)
            out.write(signatures.size)
            for (s in signatures) {
                out.write(s.keyId.toByteArray())
                out.write(s.signature)
            }
            return out.toByteArray()
        }
    }
}

object Signatures {
    private val PREFIX = "QuitLock bundle v1".toByteArray(Charsets.US_ASCII) + byteArrayOf(0)

    /**
     * Verify over the domain-separation prefix followed by the exact payload
     * bytes. [prefix] is a bundle's unless given: a Wi-Fi link certificate
     * has its own, so neither signature can stand for the other.
     */
    fun verify(payload: ByteArray, publicKey: Bytes, signature: ByteArray, prefix: ByteArray = PREFIX): Boolean {
        if (publicKey.size != Ed25519.PUBLIC_KEY_SIZE || signature.size != Ed25519.SIGNATURE_SIZE) return false
        val message = prefix + payload
        return try {
            Ed25519.verify(signature, 0, publicKey.toByteArray(), 0, message, 0, message.size)
        } catch (e: RuntimeException) {
            false
        }
    }
}

/** What a bundle asks for, with its shape already checked (docs/src/protocol/bundles.md, "Payload"). */
sealed interface Body {
    /** [rule] is present only with partners, and fits their number. */
    data class Enrol(
        val ownerKeys: List<Bytes>,
        val partnerKeys: List<Bytes>,
        val config: Json.Obj,
        val rule: Rule? = null,
    ) : Body
    /**
     * [replaces], if present, is the config this one is meant to replace: the
     * phone accepts the bundle only while that is the config in force, so
     * whoever approves the bundle sees exactly what changes.
     */
    data class Config(val config: Json.Obj, val replaces: Json.Obj? = null) : Body
    data class Update(val apkSha256: Bytes, val apkSize: Long) : Body
    data class KeyAdd(val publicKey: Bytes, val role: Role) : Body
    data class KeyRemove(val publicKey: Bytes, val role: Role) : Body
    /** Removes [publicKey], or with none, the one partner (key and phone secret). */
    data class PartnerRemove(val publicKey: Bytes? = null) : Body

    /** A new [Rule] for the phone's partners. */
    data class SetRule(val rule: Rule) : Body
    /**
     * [role]'s phone secret, as the computer hashed it from that person's key
     * password (docs/src/protocol/bundles.md). Replaces any secret that role had.
     */
    data class PhoneSecret(val role: Role, val secret: org.quitlock.core.PhoneSecret) : Body
    data object Exit : Body
}

/** The bundle type of a body, as on the wire. */
val Body.wireType: String get() = when (this) {
    is Body.Enrol -> "enrol"
    is Body.Config -> "config"
    is Body.Update -> "update"
    is Body.KeyAdd -> "key_add"
    is Body.KeyRemove -> "key_remove"
    is Body.PartnerRemove -> "partner_remove"
    is Body.SetRule -> "rule"
    is Body.PhoneSecret -> "phone_secret"
    Body.Exit -> "exit"
}

data class Payload(val deviceId: Bytes, val seq: Long, val expires: Long, val body: Body) {
    companion object {
        private val TOP_LEVEL = setOf("v", "type", "device_id", "seq", "expires", "body")

        sealed interface Parsed {
            data class Ok(val payload: Payload) : Parsed
            data class Failed(val code: ResultCode) : Parsed
        }

        private fun hex(value: Json?, bytes: Int): Bytes? = (value as? Json.Str)?.let { Bytes.fromHex(it.value, bytes) }

        /** Steps 2a to 2e of the acceptance procedure. */
        fun parse(bytes: ByteArray): Parsed {
            val malformed = Parsed.Failed(ResultCode.MALFORMED)
            val root = CanonicalJson.parse(bytes) as? Json.Obj ?: return malformed
            val version = root["v"] as? Json.Num ?: return malformed
            if (version.value != 1L) return Parsed.Failed(ResultCode.UNSUPPORTED_VERSION)
            if (root.fields.keys != TOP_LEVEL) return malformed
            val type = root["type"] as? Json.Str ?: return malformed
            val deviceId = hex(root["device_id"], 16) ?: return malformed
            val seq = root["seq"] as? Json.Num ?: return malformed
            val expires = root["expires"] as? Json.Num ?: return malformed
            val body = root["body"] as? Json.Obj ?: return malformed
            if (expires.value <= seq.value) return malformed

            val parsedBody: Body = when (type.value) {
                "enrol" -> enrol(body, deviceId)
                "config" -> config(body)
                "update" -> {
                    val hash = hex(body["apk_sha256"], 32)
                    val size = body["apk_size"] as? Json.Num
                    if (body.fields.keys == setOf("apk_sha256", "apk_size") && hash != null && size != null) {
                        Body.Update(hash, size.value)
                    } else null
                }
                "key_add" -> keyAndRole(body)?.let { (key, role) -> Body.KeyAdd(key, role) }
                "key_remove" -> keyAndRole(body)?.let { (key, role) -> Body.KeyRemove(key, role) }
                "partner_remove" -> when (body.fields.keys) {
                    emptySet<String>() -> Body.PartnerRemove()
                    setOf("public_key") -> hex(body["public_key"], 32)?.let { Body.PartnerRemove(it) }
                    else -> null
                }
                "rule" -> if (body.fields.keys == setOf("rule")) Rule.parse(body["rule"])?.let(Body::SetRule) else null
                "phone_secret" -> phoneSecret(body)
                "exit" -> if (body.fields.isEmpty()) Body.Exit else null
                else -> return Parsed.Failed(ResultCode.UNSUPPORTED_TYPE)
            } ?: return malformed

            return Parsed.Ok(Payload(deviceId, seq.value, expires.value, parsedBody))
        }

        private val PHONE_SECRET_KEYS = setOf("role", "kind", "salt", "hash", "memory_kib", "iterations")

        /** A `phone_secret` body: every field present and well formed, and parameters in range. */
        private fun phoneSecret(body: Json.Obj): Body? {
            if (body.fields.keys != PHONE_SECRET_KEYS) return null
            val role = Role.entries.firstOrNull { it.wire == (body["role"] as? Json.Str)?.value } ?: return null
            val secret = PeopleCodec.secret(Json.Obj(body.fields - "role")) ?: return null
            if (secret.memoryKib !in PhoneSecret.MEMORY_KIB || secret.iterations !in PhoneSecret.ITERATIONS) return null
            return Body.PhoneSecret(role, secret)
        }

        private fun config(body: Json.Obj): Body? {
            if (!setOf("config", "replaces").containsAll(body.fields.keys)) return null
            val config = body["config"] as? Json.Obj ?: return null
            val replaces = body["replaces"]
            if (replaces != null && replaces !is Json.Obj) return null
            return Body.Config(config, replaces)
        }

        private fun enrol(body: Json.Obj, deviceId: Bytes): Body? {
            val keys = body.fields.keys
            if (!keys.containsAll(setOf("device_id", "owner_keys", "config"))) return null
            if (!setOf("device_id", "owner_keys", "config", "partner_keys", "rule").containsAll(keys)) return null
            if (hex(body["device_id"], 16) != deviceId) return null
            val listed = (body["owner_keys"] as? Json.Arr)?.items ?: return null
            if (listed.isEmpty() || listed.size > Envelope.MAX_OWNER_KEYS) return null
            val owners = listed.map { hex(it, 32) ?: return null }
            if (owners.toSet().size != owners.size) return null
            val partners = if ("partner_keys" in keys) {
                val items = (body["partner_keys"] as? Json.Arr)?.items ?: return null
                if (items.isEmpty() || items.size > Rule.MAX_PARTNERS) return null
                items.map { hex(it, 32) ?: return null }
            } else emptyList()
            if (partners.toSet().size != partners.size || partners.any { it in owners }) return null
            val rule = if ("rule" in keys) {
                // A rule only with partners, and one they can meet.
                Rule.parse(body["rule"])?.takeIf { partners.isNotEmpty() && it.fits(partners.size) } ?: return null
            } else null
            val config = body["config"] as? Json.Obj ?: return null
            return Body.Enrol(owners, partners, config, rule)
        }

        private fun keyAndRole(body: Json.Obj): Pair<Bytes, Role>? {
            if (body.fields.keys != setOf("public_key", "role")) return null
            val key = hex(body["public_key"], 32) ?: return null
            val role = Role.entries.firstOrNull { it.wire == (body["role"] as? Json.Str)?.value } ?: return null
            return key to role
        }
    }
}
