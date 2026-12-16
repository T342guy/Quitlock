package org.quitlock.core

/**
 * Who has approved the change waiting on the phone: one mark for the owner
 * and one for each partner, and how many approvals it takes in all, for the
 * approval bar. It counts the same way as the desktop app
 * (desktop/core/src/tally.rs), and only shows: the phone decides by its rule
 * when a change has the approvals it needs, never by this.
 */
class ApprovalTally private constructor(
    /** The owner first, then the partners in the phone's order. */
    val marks: List<Mark>,
    /** Approvals so far. */
    val approved: Int,
    /** Approvals it takes: those so far and those still needed. */
    val required: Int,
    /** Whether the owner still has to approve. */
    val ownerNeeded: Boolean,
    /** How many more partners must approve. */
    val partnersNeeded: Int,
) {
    /** The owner, or a partner by key ([partnerKey] null: known only by a phone PIN or password). */
    data class Mark(val owner: Boolean, val partnerKey: Bytes?, val approved: Boolean)

    /** Whether a partner known only by a phone PIN or password takes part: "the partner". */
    val unnamedPartner: Boolean get() = marks.any { !it.owner && it.partnerKey == null }

    /** Whether any partner has approved, so those still needed are "more". */
    val aPartnerApproved: Boolean get() = marks.any { !it.owner && it.approved }

    companion object {
        /**
         * Count a waiting change's approvals: the roles that [approved] and
         * that it still [needs], the partner keys that signed it, how many
         * more partners it needs, and the phone's partner keys.
         */
        fun of(
            approved: Set<Role>,
            needs: Set<Role>,
            partnersSigned: List<Bytes>,
            partnersNeeded: Int,
            partnerKeys: List<Bytes>,
        ): ApprovalTally {
            val marks = mutableListOf<Mark>()
            // A role both approved and needed counts as needed: the bar never
            // shows an approval the phone does not count.
            val ownerNeeded = Role.OWNER in needs
            val ownerApproved = Role.OWNER in approved && !ownerNeeded
            if (ownerApproved || ownerNeeded) marks += Mark(owner = true, partnerKey = null, approved = ownerApproved)

            val partners = partnerKeys.map { Mark(owner = false, partnerKey = it, approved = it in partnersSigned) }.toMutableList()
            // A key that signed but is not yet one of the partners, such as a
            // partner key being added, which signs itself.
            partnersSigned.filter { it !in partnerKeys }.forEach { partners += Mark(owner = false, partnerKey = it, approved = true) }
            val partnerNeeded = Role.PARTNER in needs
            var signed = partners.count { it.approved }
            if (signed == 0 && Role.PARTNER in approved && !partnerNeeded) {
                // Approved on the phone with a partner PIN or password, not a key.
                if (partners.size == 1) {
                    partners[0] = partners[0].copy(approved = true)
                } else {
                    partners += Mark(owner = false, partnerKey = null, approved = true)
                }
                signed = 1
            }
            val stillNeeded = if (partnerNeeded) partnersNeeded.coerceAtLeast(1) else 0
            // Partners take part only when one has approved or one is needed.
            if (signed > 0 || stillNeeded > 0) {
                if (partners.isEmpty()) partners += Mark(owner = false, partnerKey = null, approved = false)
                marks += partners
            } else {
                signed = 0
            }
            val done = (if (ownerApproved) 1 else 0) + signed
            return ApprovalTally(
                marks = marks,
                approved = done,
                required = done + (if (ownerNeeded) 1 else 0) + stillNeeded,
                ownerNeeded = ownerNeeded,
                partnersNeeded = stillNeeded,
            )
        }
    }
}
