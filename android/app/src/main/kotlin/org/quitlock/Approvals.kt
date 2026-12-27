package org.quitlock

import org.quitlock.core.Approval
import org.quitlock.core.BundleProcessor.Proof
import org.quitlock.core.ResultCode
import org.quitlock.core.Role
import org.quitlock.core.SecretChange
import org.quitlock.core.SecretCheck
import org.quitlock.core.SecretKind

/**
 * Proving who is at the phone, for any screen: a phone PIN or password, the
 * same as that person's key's, on QuitLock's own keypad, or for an owner who
 * turned it on, the phone's screen lock ([ScreenLock]). The PIN or password
 * itself is checked later, off the main thread, by whatever uses the proof
 * (the processor counts wrong tries).
 */
class Approvals(private val host: QuitLockActivity) {
    val pad = SecretPad(host)

    /**
     * Ask [role], whose secret is [kind], to prove they are here, then hand
     * the proof to [then] on the main thread. Nothing happens on Cancel.
     * [screenLock]: the owner may use the phone's screen lock, which is then
     * asked for first; cancelled or failed, their secret is asked for as ever.
     */
    fun prove(role: Role, kind: SecretKind?, title: String, screenLock: Boolean = false, then: (Proof) -> Unit) {
        if (kind == null) {
            host.message(host.getString(R.string.secret_not_set))
            return
        }
        val detail = host.getString(R.string.secret_prompt, roleName(role))
        fun type() = pad.ask(title, detail, kind) { then(Proof.Secret(it)) }
        if (!screenLock || role != Role.OWNER) return type()
        host.background({ ScreenLock.on(host.core) }, markBusy = true) { on ->
            if (!on) type()
            else ScreenLock.ask(host, title, detail) { right ->
                if (right) then(Proof.ScreenLock) else type()
            }
        }
    }

    /** Ask the owner to prove they are here, as [prove] does, and go on to [then] only if they are. */
    fun proveOwner(kind: SecretKind, title: String, screenLock: Boolean, then: () -> Unit) {
        prove(Role.OWNER, kind, title, screenLock) { proof ->
            with(host) {
                background({ core.processor.checkOwner(proof) }, markBusy = true) { result ->
                    if (result == SecretCheck.Right) then() else message(refused(result))
                }
            }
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
            SecretChange.Invalid -> host.getString(R.string.secret_not_set)
            SecretChange.NeedsApproval -> host.getString(R.string.secret_needs_approval)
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

    companion object {
        /** What a button that asks the owner to prove they are here says beside it. */
        fun asks(screenLock: Boolean): Int = if (screenLock) R.string.review_asks_screen_lock else R.string.review_asks
    }
}
