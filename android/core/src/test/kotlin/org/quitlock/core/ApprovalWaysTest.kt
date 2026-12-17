package org.quitlock.core

import org.quitlock.core.ApprovalWays.OwnerWay
import kotlin.test.Test
import kotlin.test.assertEquals

/** What the waiting card offers each person still to approve. */
class ApprovalWaysTest {
    private val owner = Role.OWNER
    private val partner = Role.PARTNER

    private fun ways(
        needs: Set<Role>,
        newPartnerKey: Boolean = false,
        tapAllowed: Boolean = false,
        ownerSecret: Boolean = true,
        partnerSecret: Boolean = false,
    ) = ApprovalWays.of(needs, newPartnerKey, tapAllowed, ownerSecret, partnerSecret)

    @Test
    fun aNewPartnerKeyIsAlwaysConfirmedByItsFingerprint() {
        // With the owner's phone PIN or password, then with a tap.
        assertEquals(OwnerWay.CONFIRM_PARTNER, ways(setOf(owner), newPartnerKey = true).owner)
        assertEquals(
            OwnerWay.CONFIRM_PARTNER,
            ways(setOf(owner), newPartnerKey = true, tapAllowed = true, ownerSecret = false).owner,
        )
    }

    @Test
    fun anOwnerWithoutAPhonePinApprovesOnTheirComputer() {
        val w = ways(setOf(owner), ownerSecret = false)
        assertEquals(OwnerWay.NONE, w.owner)
        assertEquals(setOf(owner), w.onComputer)
        // A new partner key once the ten minutes for a tap are over.
        assertEquals(setOf(owner), ways(setOf(owner), newPartnerKey = true, ownerSecret = false).onComputer)
    }

    @Test
    fun aPartnerWithoutAPhonePinApprovesOnTheirComputer() {
        val w = ways(setOf(partner))
        assertEquals(false, w.partnerHere)
        assertEquals(setOf(partner), w.onComputer)
        assertEquals(OwnerWay.NONE, w.owner)
    }

    @Test
    fun aPartnerWithAPhonePinApprovesHere() {
        val w = ways(setOf(owner, partner), partnerSecret = true)
        assertEquals(true, w.partnerHere)
        assertEquals(OwnerWay.SECRET, w.owner)
        assertEquals(emptySet(), w.onComputer)
    }

    @Test
    fun nobodyStillToApproveMeansNothingToOffer() {
        assertEquals(ApprovalWays(OwnerWay.NONE, false, emptySet()), ways(emptySet(), partnerSecret = true))
    }
}
