package org.quitlock.core

import org.quitlock.core.DnsFailover.Network
import org.quitlock.core.DnsFailover.Step
import kotlin.test.Test
import kotlin.test.assertEquals

/** When Private DNS moves between the DNS filter and its fallback. */
class DnsFailoverTest {
    private val primary = "family.cloudflare-dns.com"
    private val fallback = "adult-filter-dns.cleanbrowsing.org"
    private val now = 1_800_000_000_000L
    private val hour = 60 * 60 * 1000L

    private fun facts(
        inUse: String?,
        network: Network,
        fallback: String? = this.fallback,
        switchedAtMs: Long? = null,
        fruitlessAtMs: Long? = null,
        notValidatedForMs: Long? = DnsFailover.GRACE_MS,
    ) = DnsFailover.Facts(primary, fallback, inUse, network, now, switchedAtMs, fruitlessAtMs, notValidatedForMs)

    /** Android is still checking a network it has just joined: that says nothing of either filter. */
    @Test
    fun aNetworkJustJoinedMovesNothing() {
        for (host in listOf(primary, fallback)) {
            for (time in listOf(null, 0L, DnsFailover.GRACE_MS - 1)) {
                assertEquals(Step.STAY, DnsFailover.decide(facts(host, Network.NOT_VALIDATED, notValidatedForMs = time)), "$host $time")
            }
        }
        assertEquals(Step.TO_FALLBACK, DnsFailover.decide(facts(primary, Network.NOT_VALIDATED)))
        assertEquals(Step.BACK_TO_PRIMARY, DnsFailover.decide(facts(fallback, Network.NOT_VALIDATED)))
    }

    @Test
    fun aRecheckIsWantedOnlyWhenWaitingLongerCouldMoveSomething() {
        val new = facts(primary, Network.NOT_VALIDATED, notValidatedForMs = 10_000)
        assertEquals(DnsFailover.GRACE_MS - 10_000, DnsFailover.recheckInMs(new))
        assertEquals(DnsFailover.GRACE_MS, DnsFailover.recheckInMs(new.copy(notValidatedForMs = null)))
        assertEquals(null, DnsFailover.recheckInMs(new.copy(notValidatedForMs = DnsFailover.GRACE_MS)))
        assertEquals(null, DnsFailover.recheckInMs(new.copy(network = Network.VALIDATED, notValidatedForMs = null)))
        assertEquals(null, DnsFailover.recheckInMs(new.copy(fallback = null)))
        // Resting after a fruitless try.
        assertEquals(null, DnsFailover.recheckInMs(new.copy(fruitlessAtMs = now)))
    }

    @Test
    fun onThePrimaryOnlyAFailedValidationMovesToTheFallback() {
        assertEquals(Step.TO_FALLBACK, DnsFailover.decide(facts(primary, Network.NOT_VALIDATED)))
        for (network in listOf(Network.NONE, Network.CAPTIVE, Network.VALIDATED)) {
            assertEquals(Step.STAY, DnsFailover.decide(facts(primary, network)), network.name)
        }
    }

    @Test
    fun withoutAFallbackNothingMoves() {
        for (network in Network.entries) {
            assertEquals(Step.STAY, DnsFailover.decide(facts(primary, network, fallback = null)), network.name)
        }
    }

    @Test
    fun onTheFallbackAWorkingNetworkTriesThePrimaryAndABrokenOneGoesBack() {
        assertEquals(Step.TRY_PRIMARY, DnsFailover.decide(facts(fallback, Network.VALIDATED)))
        assertEquals(Step.BACK_TO_PRIMARY, DnsFailover.decide(facts(fallback, Network.NOT_VALIDATED)))
        assertEquals(Step.STAY, DnsFailover.decide(facts(fallback, Network.NONE)))
        assertEquals(Step.STAY, DnsFailover.decide(facts(fallback, Network.CAPTIVE)))
    }

    @Test
    fun aSwitchIsGivenTimeToSettle() {
        val justNow = now - DnsFailover.SETTLE_MS + 1
        assertEquals(Step.STAY, DnsFailover.decide(facts(fallback, Network.NOT_VALIDATED, switchedAtMs = justNow)))
        assertEquals(Step.STAY, DnsFailover.decide(facts(primary, Network.NOT_VALIDATED, switchedAtMs = justNow)))
        val settled = now - DnsFailover.SETTLE_MS
        assertEquals(Step.BACK_TO_PRIMARY, DnsFailover.decide(facts(fallback, Network.NOT_VALIDATED, switchedAtMs = settled)))
    }

    /** On a network with no internet at all, the fallback does not help: it is not tried again for an hour. */
    @Test
    fun aFallbackThatDidNotHelpRestsForAnHour() {
        val recently = now - hour + 1
        assertEquals(Step.STAY, DnsFailover.decide(facts(primary, Network.NOT_VALIDATED, fruitlessAtMs = recently)))
        assertEquals(Step.TO_FALLBACK, DnsFailover.decide(facts(primary, Network.NOT_VALIDATED, fruitlessAtMs = now - hour)))
    }

    @Test
    fun aClockSetBackDoesNotHoldTheSwitchStill() {
        val later = now + hour
        assertEquals(Step.TO_FALLBACK, DnsFailover.decide(facts(primary, Network.NOT_VALIDATED, switchedAtMs = later, fruitlessAtMs = later)))
    }

    /** Any other host is the self-check's to put right. */
    @Test
    fun anotherHostIsLeftAlone() {
        for (network in Network.entries) {
            assertEquals(Step.STAY, DnsFailover.decide(facts("dns.example.org", network)), network.name)
            assertEquals(Step.STAY, DnsFailover.decide(facts(null, network)), network.name)
        }
    }
}
