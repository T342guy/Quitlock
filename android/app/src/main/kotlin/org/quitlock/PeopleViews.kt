package org.quitlock

import android.app.AlertDialog
import android.app.KeyguardManager
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import org.quitlock.core.Rule
import org.quitlock.core.Approval
import org.quitlock.core.Body
import org.quitlock.core.BundleProcessor.Proof
import org.quitlock.core.Config
import org.quitlock.core.ConfigChange
import org.quitlock.core.ConfigDiff
import org.quitlock.core.Lifecycle
import org.quitlock.core.People
import org.quitlock.core.ResultCode
import org.quitlock.core.Role
import org.quitlock.core.SecretChange
import org.quitlock.core.SecretCheck
import org.quitlock.core.SecretKind
import org.quitlock.core.Setting
import org.quitlock.core.WaitingInfo
import org.quitlock.core.fingerprint

/**
 * The parts of the screen about people (docs/src/guide/phone-app.md): the change waiting
 * for approval ([withWaiting], on the main screen), and who can approve and
 * how ([withPeople], on the People screen). Phone secrets are checked off
 * the main thread, because the hash is slow on purpose.
 */
class PeopleViews(
    private val host: QuitLockActivity,
    column: LinearLayout,
    private val withWaiting: Boolean,
    private val withPeople: Boolean,
) {
    private val core get() = host.core
    private val processor get() = core.processor
    private val approvals = Approvals(host)
    private val pad get() = approvals.pad
    private val words = ConfigWords(host)

    private val waitingCard: LinearLayout = host.card(column, accent = R.color.pending)
    private val waitingWhat: TextView
    private val waitingDetail: TextView
    private val waitingWho: TextView
    private val waitingBlocked: TextView
    private val approveOwner: Button
    private val approvePartner: Button
    private val confirmPartner: Button
    private val cancelWaiting: Button

    private val peopleCard: LinearLayout
    private val ownerRow: TextView
    private val partnerRow: TextView
    private val readyText: TextView
    private val ownerSecretButton: Button
    private val addPartnerButton: Button
    private val partnerSecretButton: Button
    private val stopReadyButton: Button
    /** Request exit lives on the Leave screen; that screen makes it and hands it over. */
    var requestExitButton: Button? = null

    /** What was last shown, read off the main thread. */
    private var people: People? = null
    private var waiting: WaitingInfo? = null

    init {
        waitingCard.addView(host.text(host.getString(R.string.waiting_title).uppercase(), 12f, R.color.pending, bold = true).apply { letterSpacing = 0.08f })
        waitingWhat = host.text("", 16f, R.color.text, bold = true).apply { setPadding(0, host.dp(6), 0, 0) }
        waitingCard.addView(waitingWhat)
        waitingDetail = host.text("", 14f, R.color.text).apply { setPadding(0, host.dp(6), 0, 0) }
        waitingCard.addView(waitingDetail)
        waitingWho = host.text("", 14f, R.color.text_muted).apply { setPadding(0, host.dp(8), 0, 0) }
        waitingCard.addView(waitingWho)
        waitingBlocked = host.text("", 13f, R.color.danger).apply { setPadding(0, host.dp(6), 0, 0) }
        waitingCard.addView(waitingBlocked)
        approveOwner = host.button(waitingCard, R.string.approve_as_owner, QuitLockActivity.Style.PRIMARY) { approve(Role.OWNER) }
        approvePartner = host.button(waitingCard, R.string.approve_as_partner, QuitLockActivity.Style.PRIMARY) { approve(Role.PARTNER) }
        confirmPartner = host.button(waitingCard, R.string.confirm_partner_key, QuitLockActivity.Style.PRIMARY) { confirmPartnerKey() }
        cancelWaiting = host.button(waitingCard, R.string.cancel_waiting, QuitLockActivity.Style.SECONDARY) { confirmCancelWaiting() }

        peopleCard = host.card(column)
        peopleCard.addView(host.sectionTitle(R.string.section_people))
        ownerRow = host.text("", 14f, R.color.text).apply { setPadding(0, host.dp(6), 0, 0) }
        peopleCard.addView(ownerRow)
        partnerRow = host.text("", 14f, R.color.text).apply { setPadding(0, host.dp(8), 0, 0) }
        peopleCard.addView(partnerRow)
        readyText = host.text("", 14f, R.color.accent).apply { setPadding(0, host.dp(8), 0, 0) }
        peopleCard.addView(readyText)
        ownerSecretButton = host.button(peopleCard, R.string.owner_secret_set, QuitLockActivity.Style.SECONDARY) { ownerSecret() }
        addPartnerButton = host.button(peopleCard, R.string.add_partner, QuitLockActivity.Style.SECONDARY) { addPartner() }
        partnerSecretButton = host.button(peopleCard, R.string.partner_secret_change, QuitLockActivity.Style.SECONDARY) { partnerSecret() }
        stopReadyButton = host.button(peopleCard, R.string.stop_partner_ready, QuitLockActivity.Style.SECONDARY) {
            work({ processor.stopPartnerReady() }) {}
        }
    }

    /** Read what to show; call off the main thread. */
    fun load() {
        people = processor.people()
        waiting = processor.waitingInfo()
    }

    fun render(lifecycle: Lifecycle, busy: Boolean) {
        val p = people
        val w = waiting
        val enrolled = lifecycle != Lifecycle.NOT_OWNER && p != null && p.ownerKeys.isNotEmpty()

        waitingCard.shown(withWaiting && enrolled && w != null)
        if (withWaiting && enrolled && w != null) renderWaiting(w, busy, lifecycle == Lifecycle.ARMED)

        peopleCard.shown(withPeople && enrolled)
        if (!enrolled || p == null) {
            requestExitButton?.shown(false)
            return
        }
        val keys = p.ownerKeys.joinToString(", ") { fingerprint(it) }
        ownerRow.text = host.getString(R.string.people_owner, keys, secretName(p.ownerSecret))
        partnerRow.text = when {
            !p.hasPartner -> host.getString(R.string.people_no_partner)
            p.partnerKeys.size > 1 -> host.getString(
                R.string.people_partners,
                p.partnerKeys.size,
                p.partnerKeys.joinToString("\n") { fingerprint(it) },
            )
            else -> host.getString(
                R.string.people_partner,
                p.partnerKeys.firstOrNull()?.let { fingerprint(it) } ?: host.getString(R.string.people_no_key),
                secretName(p.partnerSecret),
            )
        } + (p.rule?.let { "\n\n" + ruleText(it, p.partnerKeys.size.coerceAtLeast(1)) } ?: "")
        val ready = p.partnerReadyMs
        readyText.shown(ready != null)
        if (ready != null) readyText.text = host.getString(R.string.partner_ready_text, host.duration(ready))
        stopReadyButton.shown(ready != null)

        ownerSecretButton.setText(if (p.ownerSecret == null) R.string.owner_secret_set else R.string.owner_secret_change)
        // Another partner may join while there is room and no partner phone PIN.
        addPartnerButton.shown((!p.hasPartner || p.canAddPartnerKey) && ready == null)
        addPartnerButton.setText(if (p.hasPartner) R.string.add_another_partner else R.string.add_partner)
        val partnerAllowed = Role.PARTNER in p.allowMs
        partnerSecretButton.shown(p.hasPartner && p.partnerKeys.size <= 1 && (p.partnerSecret != null || partnerAllowed))
        partnerSecretButton.setText(if (p.partnerSecret == null || partnerAllowed) R.string.partner_secret_set else R.string.partner_secret_change)
        requestExitButton?.shown(p.ownerSecret != null && lifecycle == Lifecycle.ARMED)
        listOfNotNull(ownerSecretButton, addPartnerButton, partnerSecretButton, stopReadyButton, requestExitButton).forEach { it.usable(!busy) }
    }

    private fun secretName(kind: SecretKind?) = host.getString(
        when (kind) {
            null -> R.string.secret_none
            SecretKind.PIN -> R.string.secret_kind_pin
            SecretKind.PASSWORD -> R.string.secret_kind_password
            SecretKind.SCREEN_LOCK -> R.string.secret_kind_screen_lock
        }
    )

    private fun roleName(role: Role) = approvals.roleName(role)

    /** The partners' rule in words, for [partners] partners. */
    private fun ruleText(rule: Rule, partners: Int): String {
        fun some(n: Int): String = when {
            n == 1 && partners == 1 -> host.getString(R.string.rule_your_partner)
            n == partners && partners == 2 -> host.getString(R.string.rule_both_partners)
            n == partners -> host.getString(R.string.rule_all_partners, partners)
            else -> host.getString(R.string.rule_some_partners, n, partners)
        }
        return buildList {
            add(host.getString(R.string.rule_loosen, some(rule.delayed)))
            if (rule.atOnce > 0) add(host.getString(R.string.rule_at_once, some(rule.atOnce)))
            if (rule.tighten > 0) add(host.getString(R.string.rule_tighten, some(rule.tighten)))
        }.joinToString("\n")
    }

    /** A role, or for partners still to approve, how many. */
    private fun whoNeeds(role: Role, w: WaitingInfo): String =
        if (role == Role.PARTNER && w.partnersNeeded > 1) host.getString(R.string.partners_count, w.partnersNeeded)
        else roleName(role)

    /** A role that approved; for partners, how many did when there are several. */
    private fun whoApproved(role: Role, w: WaitingInfo): String =
        if (role == Role.PARTNER && w.partnersSigned.size > 1) host.getString(R.string.partners_count, w.partnersSigned.size)
        else roleName(role)

    private fun renderWaiting(w: WaitingInfo, busy: Boolean, armed: Boolean) {
        waitingWhat.text = headline(w)
        waitingDetail.text = detail(w, armed)
        waitingDetail.shown(waitingDetail.text.isNotEmpty())
        val approved = w.approved.sortedBy { it.wire }.joinToString(", ") { whoApproved(it, w) }.ifEmpty { host.getString(R.string.nobody) }
        val needs = w.needs.sortedBy { it.wire }.joinToString(", ") { whoNeeds(it, w) }.ifEmpty { host.getString(R.string.nobody) }
        waitingWho.text = host.getString(R.string.waiting_who, approved, needs, host.duration((w.payload.expires - System.currentTimeMillis()).coerceAtLeast(0)))
        waitingBlocked.shown(w.blockedBy != null)
        val blocked = w.blockedBy
        if (blocked == ResultCode.PENDING_ACTION_EXISTS) waitingBlocked.setText(R.string.waiting_blocked_pending)
        else if (blocked != null) waitingBlocked.text = host.getString(R.string.waiting_blocked, host.why(blocked))
        val p = people
        approveOwner.shown(Role.OWNER in w.needs && !w.tapAllowed && p?.ownerSecret != null)
        approvePartner.shown(Role.PARTNER in w.needs && p?.partnerSecret != null)
        confirmPartner.shown(Role.OWNER in w.needs && w.tapAllowed)
        listOf(approveOwner, approvePartner, confirmPartner, cancelWaiting).forEach { it.usable(!busy) }
    }

    private fun headline(w: WaitingInfo): String = when (val body = w.payload.body) {
        is Body.Config -> host.getString(R.string.waiting_config)
        is Body.Update -> host.getString(R.string.waiting_update)
        is Body.KeyAdd -> host.getString(if (body.role == Role.PARTNER) R.string.waiting_partner_key else R.string.waiting_owner_key)
        is Body.KeyRemove -> host.getString(R.string.waiting_key_remove)
        is Body.PartnerRemove -> host.getString(
            if (body.publicKey != null && (people?.partnerKeys?.size ?: 0) > 1) R.string.pending_partner_remove_one
            else R.string.pending_partner_remove
        )
        is Body.SetRule -> host.getString(R.string.waiting_rule)
        is Body.PhoneSecretAllow -> host.getString(R.string.waiting_secret_allow, roleName(body.role))
        Body.Exit -> host.getString(R.string.pending_exit)
        is Body.Enrol -> host.getString(R.string.ev_type_enrol)
    }

    /** For a key, its fingerprint; for a config, every change, marked as tightening or loosening. */
    private fun detail(w: WaitingInfo, armed: Boolean): String {
        when (val key = w.payload.body) {
            is Body.KeyAdd -> return host.getString(R.string.waiting_fingerprint, fingerprint(key.publicKey))
            is Body.KeyRemove -> return host.getString(R.string.waiting_fingerprint, fingerprint(key.publicKey))
            is Body.PartnerRemove -> return key.publicKey?.let { host.getString(R.string.waiting_fingerprint, fingerprint(it)) } ?: ""
            is Body.SetRule -> return ruleText(key.rule, (people?.partnerKeys?.size ?: 1).coerceAtLeast(1)) +
                "\n\n" + host.getString(R.string.waiting_rule_note)
            else -> {}
        }
        val body = w.payload.body as? Body.Config ?: return ""
        val current = w.currentConfig?.let(Config::parse)
        val proposed = Config.parse(body.config) ?: return host.getString(R.string.why_config)
        if (current == null) return ""
        val changes = ConfigDiff.of(current, proposed)
        if (changes.isEmpty()) return host.getString(R.string.waiting_no_changes)
        return words.lines(changes) + "\n\n" + when {
            !armed -> host.getString(R.string.waiting_unarmed)
            changes.any { !it.tightening } -> host.getString(R.string.waiting_loosening, host.duration(current.delayTier.millis))
            else -> host.getString(R.string.waiting_tightening)
        }
    }

    // --- Proving who is there ---

    /** Ask [role] to prove they are here, then run [use] off the main thread with the proof, and report. */
    private fun prove(role: Role, title: String, use: (Proof) -> Any?) {
        val kind = if (role == Role.OWNER) people?.ownerSecret else people?.partnerSecret
        approvals.prove(role, kind, title) { proof -> work({ use(proof) }, approvals::report) }
    }

    private fun approve(role: Role) {
        prove(role, host.getString(R.string.approve_title, roleName(role))) { proof -> processor.approveWaiting(role, proof) }
    }

    private fun confirmPartnerKey() {
        val w = waiting ?: return
        val key = (w.payload.body as? Body.KeyAdd)?.publicKey ?: return
        AlertDialog.Builder(host)
            .setTitle(R.string.confirm_partner_key)
            .setMessage(host.getString(R.string.confirm_partner_key_message, fingerprint(key)))
            .setPositiveButton(R.string.confirm_partner_key) { _, _ ->
                work({ processor.approveWaiting(Role.OWNER, Proof.Tap) }, approvals::report)
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    private fun confirmCancelWaiting() {
        AlertDialog.Builder(host)
            .setMessage(R.string.cancel_waiting_message)
            .setPositiveButton(R.string.cancel_waiting) { _, _ -> work({ processor.cancelWaiting() }) {} }
            .setNegativeButton(R.string.keep, null)
            .show()
    }

    fun requestExit() {
        AlertDialog.Builder(host)
            .setTitle(R.string.request_exit)
            .setMessage(host.getString(R.string.request_exit_message, host.duration(core.tier.millis)))
            .setPositiveButton(R.string.request_exit) { _, _ ->
                prove(Role.OWNER, host.getString(R.string.request_exit)) { proof -> processor.requestExitOnPhone(proof) }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    /** Arm, behind the owner phone secret when there is one. */
    fun proveOwnerThen(title: String, then: () -> Unit) {
        val kind = people?.ownerSecret
        if (kind == null) {
            then()
            return
        }
        if (kind == SecretKind.SCREEN_LOCK) {
            host.confirmScreenLock(title, then)
            return
        }
        pad.ask(title, host.getString(R.string.secret_prompt, roleName(Role.OWNER)), kind) { secret ->
            work({ processor.checkSecret(Role.OWNER, secret) }) { result ->
                if (result == SecretCheck.Right) then() else approvals.report(Approval.Refused(result as SecretCheck))
            }
        }
    }

    // --- Changing phone secrets and adding a partner ---

    private fun hasScreenLock(): Boolean = host.getSystemService(KeyguardManager::class.java)?.isDeviceSecure == true

    private fun ownerSecret() {
        val p = people ?: return
        if (p.ownerSecret == null) {
            pad.choose(host.getString(R.string.owner_secret_set), hasScreenLock()) { kind, secret ->
                work({ processor.setSecret(Role.OWNER, kind, secret, null) }, approvals::report)
            }
            return
        }
        val options = arrayOf(host.getString(R.string.secret_change), host.getString(R.string.secret_remove))
        AlertDialog.Builder(host)
            .setTitle(R.string.owner_secret_change)
            .setItems(options) { _, which ->
                prove(Role.OWNER, host.getString(R.string.owner_secret_change)) { proof ->
                    if (which == 1) processor.removeSecret(Role.OWNER, proof) else checkFirst(Role.OWNER, proof)
                }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    /** The old secret was right; ask for the new one, on the main thread. */
    private class ChangeAfter(val role: Role, val proof: Proof)

    /** Check the old secret before asking for a new one, so a wrong one is said at once. */
    private fun checkFirst(role: Role, proof: Proof): Any {
        val secret = (proof as? Proof.Secret)?.secret ?: return ChangeAfter(role, proof)
        val check = processor.checkSecret(role, secret)
        return if (check == SecretCheck.Right) ChangeAfter(role, proof) else Approval.Refused(check)
    }

    private fun partnerSecret() {
        val p = people ?: return
        val allowed = Role.PARTNER in p.allowMs
        if (p.partnerSecret == null || allowed) {
            pad.choose(host.getString(R.string.partner_secret_set), false) { kind, secret ->
                work({ processor.setSecret(Role.PARTNER, kind, secret, null) }, approvals::report)
            }
            return
        }
        val options = buildList {
            add(host.getString(R.string.secret_change))
            if (p.partnerKeys.isNotEmpty()) add(host.getString(R.string.secret_remove))
        }.toTypedArray()
        AlertDialog.Builder(host)
            .setTitle(R.string.partner_secret_change)
            .setItems(options) { _, which ->
                prove(Role.PARTNER, host.getString(R.string.partner_secret_change)) { proof ->
                    if (which == 1) processor.removeSecret(Role.PARTNER, proof) else checkFirst(Role.PARTNER, proof)
                }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    private fun addPartner() {
        // A phone PIN or password belongs to one partner: only for the first.
        val another = people?.hasPartner == true
        val options = listOfNotNull(
            host.getString(R.string.add_partner_pin).takeUnless { another },
            host.getString(R.string.add_partner_computer),
            host.getString(R.string.add_partner_remote),
        ).toTypedArray()
        AlertDialog.Builder(host)
            .setTitle(if (another) R.string.add_another_partner else R.string.add_partner)
            .apply { if (another) setMessage(R.string.add_another_partner_message) }
            .setItems(options) { _, picked ->
                val which = if (another) picked + 1 else picked
                when (which) {
                    0 -> AlertDialog.Builder(host)
                        .setTitle(R.string.add_partner)
                        .setMessage(R.string.add_partner_pin_message)
                        .setPositiveButton(R.string.secret_next) { _, _ ->
                            pad.choose(host.getString(R.string.partner_secret_set), false) { kind, secret ->
                                work({ processor.setSecret(Role.PARTNER, kind, secret, null) }, approvals::report)
                            }
                        }
                        .setNegativeButton(R.string.cancel, null)
                        .show()
                    1 -> work({ processor.startPartnerReady() }) { ok ->
                        if (ok == true) host.message(host.getString(R.string.add_partner_computer_message))
                    }
                    else -> host.message(host.getString(R.string.add_partner_remote_message))
                }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    // --- Running and reporting ---

    /** Slow work (a phone secret is hashed slowly on purpose); the screen is busy meanwhile, so nothing is sent twice. */
    private fun work(action: () -> Any?, after: (Any?) -> Unit) {
        host.background(action, markBusy = true) { result ->
            if (result is ChangeAfter) {
                // Ask for the new secret now; the old one was right, and is proved again on save.
                val title = host.getString(if (result.role == Role.OWNER) R.string.owner_secret_change else R.string.partner_secret_change)
                pad.choose(title, result.role == Role.OWNER && hasScreenLock()) { kind, secret ->
                    work({ processor.setSecret(result.role, kind, secret, result.proof) }, approvals::report)
                }
                return@background
            }
            after(result)
        }
    }

    private fun android.view.View.shown(visible: Boolean) = with(host) { this@shown.shown(visible) }
    private fun Button.usable(enabled: Boolean) = with(host) { this@usable.usable(enabled) }
}
