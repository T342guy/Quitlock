package org.quitlock.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The partners' rule on its own; the bundles it decides are in the shared vectors. */
class RuleTest {

    @Test
    fun aRuleFitsOnlyAsManyPartnersAsThereAre() {
        assertTrue(Rule.DEFAULT.fits(1))
        assertTrue(Rule(1, 2, 2).fits(2))
        assertFalse(Rule(1, 2, 2).fits(1))
        assertFalse(Rule(0, 0, 0).fits(3), "loosening always needs a partner")
        assertFalse(Rule(2, 1, 0).fits(3), "at once cannot need fewer than the delay")
        assertTrue(Rule(2, 0, 3).fits(3))
        assertFalse(Rule(1, 0, 4).fits(3))
    }

    @Test
    fun removingPartnersBringsTheRuleDownSoItCanStillBeMet() {
        assertEquals(Rule(1, 1, 1), Rule(1, 2, 2).clampedTo(1))
        assertEquals(Rule(2, 0, 0), Rule(3, 0, 0).clampedTo(2))
        assertEquals(Rule(2, 2, 2), Rule(2, 3, 3).clampedTo(2))
        assertEquals(Rule(1, 2, 0), Rule(1, 2, 0).clampedTo(5), "a rule that fits is left alone")
        for (n in 1..Rule.MAX_PARTNERS) {
            assertTrue(Rule(10, 10, 10).clampedTo(n).fits(n))
        }
    }

    @Test
    fun stricterMeansMorePartnersAndLessAtOnce() {
        val rule = Rule(1, 2, 2)
        assertTrue(rule.isTighteningTo(rule), "the same rule asks no less")
        assertTrue(rule.isTighteningTo(Rule(2, 2, 2)))
        assertTrue(rule.isTighteningTo(Rule(1, 0, 2)), "turning at once off")
        assertTrue(rule.isTighteningTo(Rule(1, 2, 1)), "letting more partners tighten alone")
        assertFalse(rule.isTighteningTo(Rule(1, 1, 2)), "at once with fewer partners")
        assertFalse(rule.isTighteningTo(Rule(1, 2, 0)), "partners no longer able to tighten")
        assertFalse(Rule(2, 0, 0).isTighteningTo(Rule(1, 0, 0)))
        assertFalse(Rule(1, 0, 0).isTighteningTo(Rule(1, 2, 0)), "turning at once on")
    }

    @Test
    fun aRuleReadsOnlyInItsExactForm() {
        val rule = Rule(1, 2, 2)
        assertEquals(rule, Rule.parse(rule.toJson()))
        assertNull(Rule.parse(Json.Obj(mapOf("delayed" to Json.Num(1), "at_once" to Json.Num(0)))))
        assertNull(Rule.parse(Json.Obj(rule.toJson().fields + ("extra" to Json.Num(0)))))
        assertNull(Rule.parse(Json.Obj(rule.toJson().fields + ("delayed" to Json.Num(11)))))
        assertNull(Rule.parse(Json.Obj(rule.toJson().fields + ("delayed" to Json.Str("1")))))
        assertNull(Rule.parse(Json.Str("1,2,2")))
    }

    @Test
    fun aDamagedStoreTakesTheStrictestRule() {
        val partner = Bytes(ByteArray(32) { 1 })
        val other = Bytes(ByteArray(32) { 2 })
        val state = DeviceState(
            Lifecycle.ARMED, null, listOf(Bytes(ByteArray(32))), listOf(partner, other), 0, false, null,
            rule = Rule(1, 2, 2), damaged = true,
        )
        assertEquals(Rule(2, 0, 0), state.effectiveRule)
        assertEquals(Rule(1, 2, 2), state.copy(damaged = false).effectiveRule)
        assertNull(state.copy(partnerKeys = emptyList(), damaged = false).effectiveRule, "solo mode has no rule")
    }
}
