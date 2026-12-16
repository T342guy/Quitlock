package org.quitlock.core

/**
 * The enrolment as the app stores it: a flat map of named values, the way
 * Android's SharedPreferences hands them back (String, Long, Boolean).
 *
 * Decoding never throws. A damaged file must not stop the app from starting:
 * on an armed phone that would leave every policy in place with nothing to
 * check it and no way out but a factory reset. A value that cannot be read
 * is replaced by the strictest safe one and named in [Decoded.damaged]:
 *
 * - a key: dropped (a re-pair then replaces the keys);
 * - the sequence number: [Decoded] uses the time now, so no bundle signed
 *   before the damage can be replayed;
 * - the config: the defaults, which are what the phone enforces without one;
 * - the people (phone secrets, the waiting change): none.
 *
 * Damage also sets [Enrolment.damaged], which assumes a partner until the
 * next enrolment.
 */
object StoredEnrolment {
    const val DEVICE_ID = "device_id"
    const val OWNER_KEYS = "owner_keys"
    /**
     * One partner key, from development builds before several partners;
     * never released. Not read as a key: found, it is damage, which assumes
     * a partner. Always cleared on save.
     */
    const val PARTNER_KEY = "partner_key"
    const val PARTNER_KEYS = "partner_keys"
    const val RULE = "rule"
    const val LAST_SEQ = "last_seq"
    const val CONFIG = "config"
    const val AWAITING = "awaiting_re_enrolment"
    const val PEOPLE = "people"
    const val DAMAGED = "damaged"

    val KEYS = listOf(DEVICE_ID, OWNER_KEYS, PARTNER_KEY, PARTNER_KEYS, RULE, LAST_SEQ, CONFIG, AWAITING, PEOPLE, DAMAGED)

    class Decoded(val enrolment: Enrolment, val damaged: List<String>) {
        /** Whether anything at all was stored. */
        val empty: Boolean get() = enrolment == Enrolment()
    }

    /** The values to store; null means remove the key. */
    fun encode(e: Enrolment): Map<String, Any?> = linkedMapOf(
        DEVICE_ID to e.deviceId?.toHex(),
        OWNER_KEYS to e.ownerKeys.joinToString(",") { it.toHex() }.ifEmpty { null },
        PARTNER_KEY to null,
        PARTNER_KEYS to e.partnerKeys.joinToString(",") { it.toHex() }.ifEmpty { null },
        RULE to e.rule?.let { String(CanonicalJson.encode(it.toJson()), Charsets.UTF_8) },
        LAST_SEQ to e.lastSeq,
        CONFIG to e.config?.let { String(CanonicalJson.encode(it), Charsets.UTF_8) },
        AWAITING to e.awaitingReEnrolment,
        PEOPLE to String(CanonicalJson.encode(PeopleCodec.encode(e)), Charsets.UTF_8),
        DAMAGED to if (e.damaged) true else null,
    )

    fun decode(values: Map<String, *>, nowMs: Long): Decoded {
        val damaged = mutableListOf<String>()
        fun <T> field(name: String, absent: T, damagedValue: T, read: (Any) -> T?): T {
            val raw = values[name] ?: return absent
            return try {
                read(raw)
            } catch (e: Exception) {
                null
            } ?: damagedValue.also { damaged += name }
        }
        fun key(text: String, size: Int) = Bytes.fromHex(text, size)

        val deviceId = field<Bytes?>(DEVICE_ID, null, null) { (it as? String)?.let { t -> key(t, 16) } }
        val ownerKeys = field(OWNER_KEYS, emptyList(), emptyList()) { raw ->
            val parts = (raw as? String)?.split(',')?.filter { it.isNotEmpty() } ?: return@field null
            val keys = parts.mapNotNull { key(it, 32) }
            // Keep the readable ones, but say a key was lost.
            if (keys.size != parts.size) {
                damaged += OWNER_KEYS
                keys.ifEmpty { null }
            } else keys
        }
        // Strict rather than dropped: a phone with this left over may have had a partner.
        if (values[PARTNER_KEY] != null) damaged += PARTNER_KEY
        val partnerKeys = field(PARTNER_KEYS, emptyList(), emptyList()) { raw ->
            val parts = (raw as? String)?.split(',')?.filter { it.isNotEmpty() } ?: return@field null
            val keys = parts.mapNotNull { key(it, 32) }.distinct()
            // Keep the readable ones, but say a key was lost: damage assumes a partner anyway.
            if (keys.size != parts.size) damaged += PARTNER_KEYS
            keys.take(Rule.MAX_PARTNERS)
        }
        // A rule that cannot be read leaves the strictest one in force (damage, below).
        val rule = field<Rule?>(RULE, null, null) { raw ->
            (raw as? String)?.let { Rule.parse(CanonicalJson.parse(it.toByteArray(Charsets.UTF_8))) }
        }
        val lastSeq = field(LAST_SEQ, 0L, nowMs) { it as? Long }
        val config = field<Json.Obj?>(CONFIG, null, Config.DEFAULT.toJson()) { raw ->
            val json = (raw as? String)?.let { CanonicalJson.parse(it.toByteArray(Charsets.UTF_8)) } as? Json.Obj
            json?.takeIf { Config.parse(it) != null }
        }
        val awaiting = field(AWAITING, false, false) { it as? Boolean }
        val marked = values[DAMAGED] == true

        val base = Enrolment(
            deviceId = deviceId,
            ownerKeys = ownerKeys,
            partnerKeys = partnerKeys,
            rule = rule,
            lastSeq = lastSeq,
            config = config,
            awaitingReEnrolment = awaiting,
        )
        val withPeople = field(PEOPLE, base, base) { raw ->
            val json = (raw as? String)?.let { CanonicalJson.parse(it.toByteArray(Charsets.UTF_8)) } as? Json.Obj
            json?.let { PeopleCodec.decode(it, base) }
        }
        val list = damaged.distinct()
        return Decoded(withPeople.copy(damaged = marked || list.isNotEmpty()), list)
    }
}
