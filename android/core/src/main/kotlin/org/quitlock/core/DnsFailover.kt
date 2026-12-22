package org.quitlock.core

/**
 * When Private DNS moves between the DNS filter and its fallback
 * (docs/src/design/enforcement.md, "DNS"). The app gathers the facts and
 * carries out the step; the rules are here, where they can be tested.
 *
 * Android's Private DNS takes one host. In strict mode, every lookup goes
 * to it, so while it does not answer the phone can look nothing up, not
 * even the fallback's own name (docs/src/dev/platform-facts.md, item 33).
 * The one sign Android gives an app is that the network is connected but
 * failed validation. A network just joined looks the same while Android is
 * still checking it, so the state counts only once it has lasted
 * [GRACE_MS]. It also happens on a network with no working
 * internet, so a fallback that does not help either is given up on for an
 * hour rather than tried again and again.
 */
object DnsFailover {

    /** The default network, as Android reports it. */
    enum class Network {
        /** No network: nothing to judge. */
        NONE,

        /** A sign-in page stands in the way; the DNS filter is not to blame. */
        CAPTIVE,

        /** Connected, and Android reached the internet through it. */
        VALIDATED,

        /** Connected, but Android could not reach the internet: in strict mode, the DNS filter may not answer. */
        NOT_VALIDATED,
    }

    /**
     * What is known now. [inUse] is the Private DNS host set on the phone.
     * [switchedAtMs] is when QuitLock last moved between the two, and
     * [fruitlessAtMs] when it last went back because the fallback did not
     * help; both wall clock, or null. [notValidatedForMs] is how long the
     * network has been [Network.NOT_VALIDATED], as far as QuitLock has seen;
     * null when it is not, or that is unknown.
     */
    data class Facts(
        val primary: String,
        val fallback: String?,
        val inUse: String?,
        val network: Network,
        val nowMs: Long,
        val switchedAtMs: Long?,
        val fruitlessAtMs: Long?,
        val notValidatedForMs: Long?,
    )

    enum class Step {
        STAY,

        /** The primary does not answer: set the fallback, without testing it, since its name cannot be looked up. */
        TO_FALLBACK,

        /** On the fallback with a working network: test the primary, and set it if it answers. */
        TRY_PRIMARY,

        /** On the fallback, and it does not answer either: set the primary again and give the fallback a rest. */
        BACK_TO_PRIMARY,
    }

    /**
     * The step to take. A host that is neither the primary nor the fallback
     * is the self-check's to put right, not this.
     */
    fun decide(facts: Facts): Step {
        val fallback = facts.fallback ?: return Step.STAY
        if (facts.network == Network.NOT_VALIDATED && (facts.notValidatedForMs ?: 0) < GRACE_MS) return Step.STAY
        // Android validates a newly set host over a few seconds; judging
        // before then would undo every switch.
        if (within(facts.switchedAtMs, facts.nowMs, SETTLE_MS)) return Step.STAY
        return when (facts.inUse) {
            facts.primary ->
                if (facts.network == Network.NOT_VALIDATED && !within(facts.fruitlessAtMs, facts.nowMs, REST_MS)) Step.TO_FALLBACK
                else Step.STAY
            fallback -> when (facts.network) {
                Network.VALIDATED -> Step.TRY_PRIMARY
                Network.NOT_VALIDATED -> Step.BACK_TO_PRIMARY
                Network.NONE, Network.CAPTIVE -> Step.STAY
            }
            else -> Step.STAY
        }
    }

    /**
     * How long until [decide] would move, if the network stays as it is:
     * null unless [GRACE_MS] not having passed is all that holds it.
     */
    fun recheckInMs(facts: Facts): Long? {
        if (facts.network != Network.NOT_VALIDATED) return null
        val left = GRACE_MS - (facts.notValidatedForMs ?: 0)
        if (left <= 0) return null
        return left.takeIf { decide(facts.copy(notValidatedForMs = GRACE_MS)) != Step.STAY }
    }

    /**
     * Whether [atMs] is set and [nowMs] is less than [spanMs] after it. A
     * clock set back to before [atMs] counts as outside, so it cannot hold
     * the switch still until it catches up.
     */
    private fun within(atMs: Long?, nowMs: Long, spanMs: Long): Boolean =
        atMs != null && nowMs >= atMs && nowMs - atMs < spanMs

    /** How long a network must stay not validated before it counts: Android checks a network it has just joined. */
    const val GRACE_MS = 30 * 1000L

    /** How long a switch is given to settle before the network is judged again. */
    const val SETTLE_MS = 2 * 60 * 1000L

    /** How long the fallback rests after it did not help. */
    const val REST_MS = 60 * 60 * 1000L
}
