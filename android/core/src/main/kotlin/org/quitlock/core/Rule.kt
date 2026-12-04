package org.quitlock.core

/**
 * How many partners a phone's changes need (docs/src/protocol/verification.md,
 * "Who may do what"). Only a phone with partners has one.
 *
 * - [delayed]: partners who, with the owner, let a loosening change apply
 *   after the delay. At least 1.
 * - [atOnce]: partners who, with the owner, let it apply at once. 0 means
 *   never; otherwise at least [delayed].
 * - [tighten]: partners who may tighten the config without the owner. 0 means
 *   they may not.
 */
data class Rule(val delayed: Int, val atOnce: Int, val tighten: Int) {

    /** Whether this rule can be met by [partners] partners. */
    fun fits(partners: Int): Boolean =
        delayed in 1..partners && (atOnce == 0 || atOnce in delayed..partners) && tighten in 0..partners

    /** This rule with every number brought down to [partners], so it can always be met. */
    fun clampedTo(partners: Int): Rule {
        val d = delayed.coerceIn(1, partners.coerceAtLeast(1))
        val n = if (atOnce == 0) 0 else atOnce.coerceIn(d, partners.coerceAtLeast(d))
        val t = tighten.coerceIn(0, partners.coerceAtLeast(0))
        return Rule(d, n, t)
    }

    /**
     * Whether [proposed] protects at least as much as this rule: no fewer
     * partners to loosen, at once no easier, and partners no less able to
     * tighten. Such a change is tightening; anything else loosens.
     */
    fun isTighteningTo(proposed: Rule): Boolean =
        proposed.delayed >= delayed &&
            never(proposed.atOnce) >= never(atOnce) &&
            never(proposed.tighten) <= never(tighten)

    fun toJson(): Json.Obj = Json.Obj(
        mapOf(
            "at_once" to Json.Num(atOnce.toLong()),
            "delayed" to Json.Num(delayed.toLong()),
            "tighten" to Json.Num(tighten.toLong()),
        )
    )

    companion object {
        /** Today's partner mode: you and one partner, then the delay. */
        val DEFAULT = Rule(delayed = 1, atOnce = 0, tighten = 0)

        const val MAX_PARTNERS = 10

        /** The strictest rule for [partners]: all of them, never at once, no tightening alone. */
        fun strictest(partners: Int) = Rule(partners.coerceAtLeast(1), 0, 0)

        private fun never(n: Int): Int = if (n == 0) Int.MAX_VALUE else n

        /**
         * A rule object exactly as on the wire, with values that make sense on
         * their own; whether it fits the phone's partners is checked later.
         */
        fun parse(json: Json?): Rule? {
            val o = json as? Json.Obj ?: return null
            if (o.fields.keys != setOf("at_once", "delayed", "tighten")) return null
            fun n(k: String) = (o[k] as? Json.Num)?.value?.takeIf { it in 0..MAX_PARTNERS.toLong() }?.toInt()
            val rule = Rule(n("delayed") ?: return null, n("at_once") ?: return null, n("tighten") ?: return null)
            return rule.takeIf { it.fits(MAX_PARTNERS) }
        }
    }
}
