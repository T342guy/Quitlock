package org.quitlock.core

/**
 * How each person still to approve a waiting change can do it on this
 * phone, or that they must do it on their computer instead, for the
 * waiting card (docs/src/guide/phone-app.md). For display only: the
 * processor checks every approval itself.
 */
data class ApprovalWays(
    /** The owner's button. */
    val owner: OwnerWay,
    /** The partner approves here, with their phone PIN or password. */
    val partnerHere: Boolean,
    /** Who still has to approve but cannot on this phone, so does it on their computer. */
    val onComputer: Set<Role>,
) {
    enum class OwnerWay {
        /** The owner has nothing to do here. */
        NONE,

        /** Approve with the owner's phone PIN or password. */
        SECRET,

        /** A new partner key: check its fingerprint first, then a tap or the owner's phone PIN or password. */
        CONFIRM_PARTNER,
    }

    companion object {
        /**
         * The ways for a change that [needs] these roles still. [newPartnerKey]
         * when it adds a partner key; [tapAllowed] as the processor says
         * ([WaitingInfo.tapAllowed]); and whether each role has a phone PIN
         * or password.
         */
        fun of(
            needs: Set<Role>,
            newPartnerKey: Boolean,
            tapAllowed: Boolean,
            ownerSecret: Boolean,
            partnerSecret: Boolean,
        ): ApprovalWays {
            val ownerCan = tapAllowed || ownerSecret
            val owner = when {
                Role.OWNER !in needs || !ownerCan -> OwnerWay.NONE
                newPartnerKey -> OwnerWay.CONFIRM_PARTNER
                else -> OwnerWay.SECRET
            }
            val partnerHere = Role.PARTNER in needs && partnerSecret
            val onComputer = buildSet {
                if (Role.OWNER in needs && !ownerCan) add(Role.OWNER)
                if (Role.PARTNER in needs && !partnerSecret) add(Role.PARTNER)
            }
            return ApprovalWays(owner, partnerHere, onComputer)
        }

        /** The ways for [info], with the phone PINs or passwords in [people]. */
        fun of(info: WaitingInfo, people: People): ApprovalWays = of(
            needs = info.needs,
            newPartnerKey = (info.payload.body as? Body.KeyAdd)?.role == Role.PARTNER,
            tapAllowed = info.tapAllowed,
            ownerSecret = people.ownerSecret != null,
            partnerSecret = people.partnerSecret != null,
        )
    }
}
