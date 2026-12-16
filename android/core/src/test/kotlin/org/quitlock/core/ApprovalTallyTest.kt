package org.quitlock.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The approval bar's counting: the same cases as desktop/core/src/tally.rs. */
class ApprovalTallyTest {
    private val a = Bytes(ByteArray(32) { 7 })
    private val b = Bytes(ByteArray(32) { 8 })
    private val c = Bytes(ByteArray(32) { 9 })
    private val owner = Role.OWNER
    private val partner = Role.PARTNER

    /** Each mark as "O", "P" (no key) or the key's first byte, with a + when approved. */
    private fun ApprovalTally.shown(): List<String> = marks.map {
        val who = when {
            it.owner -> "O"
            it.partnerKey == null -> "P"
            else -> it.partnerKey.toByteArray()[0].toString()
        }
        if (it.approved) "$who+" else who
    }

    @Test
    fun waitingForTheOwnerAlone() {
        val t = ApprovalTally.of(emptySet(), setOf(owner), emptyList(), 0, emptyList())
        assertEquals(listOf("O"), t.shown())
        assertEquals(0 to 1, t.approved to t.required)
        assertTrue(t.ownerNeeded)
    }

    @Test
    fun onePartnerStillToApprove() {
        val t = ApprovalTally.of(setOf(owner), setOf(partner), emptyList(), 1, listOf(a))
        assertEquals(listOf("O+", "7"), t.shown())
        assertEquals(1 to 2, t.approved to t.required)
        assertFalse(t.aPartnerApproved)
    }

    /** The approval bar of the design: you and any 2 of 3 partners, one has. */
    @Test
    fun anyTwoOfThreePartners() {
        val t = ApprovalTally.of(setOf(owner, partner), setOf(partner), listOf(a), 1, listOf(a, b, c))
        assertEquals(listOf("O+", "7+", "8", "9"), t.shown())
        assertEquals(2 to 3, t.approved to t.required)
        assertEquals(1, t.partnersNeeded)
        assertTrue(t.aPartnerApproved)
    }

    @Test
    fun severalPartnersStillToApprove() {
        val t = ApprovalTally.of(setOf(owner), setOf(partner), emptyList(), 3, listOf(a, b, c))
        assertEquals(1 to 4, t.approved to t.required)
    }

    /** A partner known only by a phone PIN approved on the phone. */
    @Test
    fun approvedOnThePhoneWithoutAKey() {
        var t = ApprovalTally.of(setOf(owner, partner), emptySet(), emptyList(), 0, emptyList())
        assertEquals(listOf("O+", "P+"), t.shown())
        assertEquals(2 to 2, t.approved to t.required)
        // The one partner key is that partner.
        t = ApprovalTally.of(setOf(owner, partner), emptySet(), emptyList(), 0, listOf(a))
        assertEquals(listOf("O+", "7+"), t.shown())
    }

    @Test
    fun aPartnerKnownOnlyByAPhonePinIsStillNeeded() {
        val t = ApprovalTally.of(setOf(owner), setOf(partner), emptyList(), 1, emptyList())
        assertEquals(listOf("O+", "P"), t.shown())
        assertTrue(t.unnamedPartner)
    }

    /** With no partner involved, the bar shows no partners. */
    @Test
    fun partnersWhoTakeNoPartAreLeftOut() {
        val t = ApprovalTally.of(emptySet(), setOf(owner), emptyList(), 0, listOf(a, b))
        assertEquals(listOf("O"), t.shown())
    }

    /** Without a number, a needed partner counts once. */
    @Test
    fun aNeededPartnerCountsOnceWithoutANumber() {
        val t = ApprovalTally.of(setOf(owner), setOf(partner), emptyList(), 0, listOf(a, b))
        assertEquals(1 to 2, t.approved to t.required)
    }

    /** Never an approval the phone does not count. */
    @Test
    fun neededWinsOverApproved() {
        var t = ApprovalTally.of(setOf(owner), setOf(owner), emptyList(), 0, emptyList())
        assertEquals(listOf("O"), t.shown())
        assertEquals(0 to 1, t.approved to t.required)
        t = ApprovalTally.of(setOf(partner), setOf(partner), emptyList(), 1, emptyList())
        assertEquals(0 to 1, t.approved to t.required)
    }

    /** A partner key being added signs itself before it is a partner. */
    @Test
    fun aNewPartnerKeyThatSigned() {
        val t = ApprovalTally.of(setOf(partner), setOf(owner), listOf(b), 0, listOf(a))
        assertEquals(listOf("O", "7", "8+"), t.shown())
        assertEquals(1 to 2, t.approved to t.required)
    }
}
