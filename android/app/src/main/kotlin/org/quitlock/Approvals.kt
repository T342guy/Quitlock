package org.quitlock

import org.quitlock.core.Approval
import org.quitlock.core.BundleProcessor.Proof
import org.quitlock.core.ResultCode
import org.quitlock.core.Role
import org.quitlock.core.SecretChange
import org.quitlock.core.SecretCheck
import org.quitlock.core.SecretKind
import org.quitlock.core.SecretRules

/**
 * Proving who is at the phone, for any screen: a phone PIN or password on
 * QuitLock's own keypad, or the phone's screen lock through Android. The
 * PIN or password itself is checked later, off the main thread, by whatever
 * uses the proof (the processor counts wrong tries).
 */
class Approvals(private val host: QuitLockActivity) {
    val pad = SecretPad(host)

    /**
     * Ask [role], whose secret is [kind], to prove they are here, then hand
     * the proof to [then] on the main thread. Nothing happens on Cancel.
     */
    fun prove(role: Role, kind: SecretKind?, title: String, then: (Proof) -> Unit) {
        when (kind) {
            null -> host.message(host.getString(R.string.secret_not_set))
            SecretKind.SCREEN_LOCK -> host.confirmScreenLock(title) { then(Proof.ScreenLock) }
            else -> pad.ask(title, host.getString(R.string.secret_prompt, roleName(role)), kind) { then(Proof.Secret(it)) }
        }
    }

    fun roleName(role: Role) = host.getString(if (role == Role.OWNER) R.string.role_owner else R.string.role_partner)

    /** Show what went wrong, if anything did. */
    fun report(result: Any?) {
        val text = when (result) {
            is Approval.Done -> if (result.result.code == ResultCode.OK) null else host.describe(result.result)
            Approval.NothingWaiting, Approval.NotNeeded -> null
            is Approval.Refused -> refused(result.why)
            is SecretChange.Refused -> refused(result.why)
            SecretChange.Invalid -> host.getString(R.string.secret_invalid, SecretRules.PIN_MIN, SecretRules.PASSWORD_MIN)
            SecretChange.NeedsApproval -> host.getString(R.string.secret_needs_approval)
            SecretChange.NotNow -> host.getString(R.string.needs_setup)
            SecretChange.SeveralPartners -> host.getString(R.string.secret_several_partners)
            else -> null
        }
        if (text != null) host.message(text)
    }

    fun refused(why: SecretCheck): String = when (why) {
        is SecretCheck.Wrong -> host.getString(R.string.secret_wrong) +
            if (why.waitMs > 0) " " + host.getString(R.string.secret_wait, host.duration(why.waitMs)) else ""
        is SecretCheck.Locked -> host.getString(R.string.secret_locked, host.duration(why.waitMs))
        SecretCheck.NotSet -> host.getString(R.string.secret_not_set)
        SecretCheck.Right -> ""
    }
}
