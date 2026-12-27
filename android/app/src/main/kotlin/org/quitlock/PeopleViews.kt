package org.quitlock

import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import org.quitlock.circle.protocol.LinkState
import org.quitlock.core.Rule
import org.quitlock.core.Approval
import org.quitlock.core.ApprovalTally
import org.quitlock.core.ApprovalWays
import org.quitlock.core.ApprovalWays.OwnerWay
import org.quitlock.core.Body
import org.quitlock.core.Bytes
import org.quitlock.core.BundleProcessor.Proof
import org.quitlock.core.Config
import org.quitlock.core.ConfigDiff
import org.quitlock.core.Lifecycle
import org.quitlock.core.People
import org.quitlock.core.ResultCode
import org.quitlock.core.Role
import org.quitlock.core.ScreenLockOff
import org.quitlock.core.SecretCheck
import org.quitlock.core.SecretKind
import org.quitlock.core.WaitingInfo
import org.quitlock.core.fingerprint

/**
 * The parts of the screen about people (docs/src/guide/phone-app.md): the change waiting
 * for approval ([withWaiting], on the main and People screens), and who can
 * approve and how ([withPeople], on the People screen). Phone secrets are
 * checked off the main thread, because the hash is slow on purpose.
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
    private val groupWords = GroupWords(host)

    private val waitingCard: LinearLayout
    private val waitingWhat: TextView
    private val approvalBar = ApprovalBar(host)
    private val waitingDetail: TextView
    private val waitingWho: TextView
    private val waitingBlocked: TextView
    private val waitingHow: TextView
    private val approveOwner: Button
    private val approvePartner: Button
    private val confirmPartner: Button
    private val cancelWaiting: Button

    private val peopleCard: LinearLayout
    private val ownerRow: TextView
    private val partnerRow: TextView
    private val readyText: TextView
    private val ownerSecretButton: Button
    private val screenLockButton: Button
    private val addPartnerButton: Button
    private var addPartnerStyle = QuitLockActivity.Style.HELD
    private val partnerSecretButton: Button
    private val stopReadyButton: Button
    /** Request exit lives on the Leave screen; that screen makes it and hands it over. */
    var requestExitButton: Button? = null

    /** What was last shown, read off the main thread. */
    private var people: People? = null
    private var waiting: WaitingInfo? = null

    /** The group the phone is in, which knows its leaders by name. */
    private var group: LinkState? = null

    init {
        val (card, waitingBody) = host.bandedCard(column, R.drawable.ic_approvals, host.getString(R.string.waiting_title))
        waitingCard = card
        waitingWhat = host.display("", 22f)
        waitingBody.addView(waitingWhat)
        waitingDetail = host.text("", 15f, R.color.ink).apply { setPadding(0, host.dp(4), 0, 0) }
        waitingBody.addView(waitingDetail)
        waitingBody.addView(approvalBar, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = host.dp(12) })
        waitingWho = host.text("", 15f, R.color.ink_soft).apply { setPadding(0, host.dp(10), 0, 0) }
        waitingBody.addView(waitingWho)
        waitingBlocked = host.text("", 15f, R.color.loosening_text).apply { setPadding(0, host.dp(6), 0, 0) }
        waitingBody.addView(waitingBlocked)
        waitingHow = host.text("", 15f, R.color.ink).apply { setPadding(0, host.dp(8), 0, 0) }
        waitingBody.addView(waitingHow)
        approveOwner = host.button(waitingBody, R.string.approve_as_owner, QuitLockActivity.Style.HELD) { approve(Role.OWNER) }
        approvePartner = host.button(waitingBody, R.string.approve_as_partner, QuitLockActivity.Style.HELD) { approve(Role.PARTNER) }
        confirmPartner = host.button(waitingBody, R.string.confirm_partner_key, QuitLockActivity.Style.HELD) { confirmPartnerKey() }
        cancelWaiting = host.button(waitingBody, R.string.cancel_waiting, QuitLockActivity.Style.CANCEL) { confirmCancelWaiting() }

        peopleCard = host.card(column)
        peopleCard.addView(host.sectionTitle(R.string.section_people))
        ownerRow = host.text("", 15f, R.color.ink).apply { setPadding(0, host.dp(6), 0, 0) }
        peopleCard.addView(ownerRow)
        partnerRow = host.text("", 15f, R.color.ink).apply { setPadding(0, host.dp(8), 0, 0) }
        peopleCard.addView(partnerRow)
        // First of the card's buttons, and filled while there is no partner yet.
        addPartnerButton = host.button(peopleCard, R.string.add_partner, QuitLockActivity.Style.HELD) { addPartner() }
        readyText = host.text("", 14f, R.color.held_text).apply { setPadding(0, host.dp(8), 0, 0) }
        peopleCard.addView(readyText)
        ownerSecretButton = host.button(peopleCard, R.string.owner_secret_how, QuitLockActivity.Style.RAISED) { ownerSecret() }
        screenLockButton = host.button(peopleCard, R.string.screen_lock_turn_on, QuitLockActivity.Style.RAISED) { screenLock() }
        partnerSecretButton = host.button(peopleCard, R.string.partner_secret_how, QuitLockActivity.Style.RAISED) { partnerSecret() }
        stopReadyButton = host.button(peopleCard, R.string.stop_partner_ready, QuitLockActivity.Style.RAISED) {
            work({ processor.stopPartnerReady() }) {}
        }
    }

    /**
     * Whether the phone could take its first partner now: it has an owner
     * and no partner, and is not already waiting for one. The main screen
     * offers Add a partner then. Read after [load].
     */
    val wantsFirstPartner: Boolean
        get() = people?.let { it.ownerKeys.isNotEmpty() && !it.hasPartner && it.partnerReadyMs == null } == true

    /** Read what to show; call off the main thread. */
    fun load() {
        // Where it is shown, never as on after the lock it was turned on with has gone.
        if (withPeople) ScreenLock.on(core)
        people = processor.people()
        waiting = processor.waitingInfo()
        group = Circle.get(host).state
    }

    /** A key's fingerprint, with the name the phone's group gives that person. The key is what counts. */
    private fun who(key: Bytes): String =
        groupWords.person(group?.leaderWith(key))?.let { host.getString(R.string.key_and_name, fingerprint(key), it) } ?: fingerprint(key)

    /** The name of the phone's group, if one of its leaders is a partner here and so can approve on its website. */
    private fun partnersGroup(): String? =
        group?.takeIf { it.joined && people?.partnerKeys.orEmpty().any { key -> it.leaderWith(key) != null } }?.group

    fun render(lifecycle: Lifecycle, busy: Boolean) {
        val p = people
        val w = waiting
        val enrolled = lifecycle != Lifecycle.NOT_OWNER && p != null && p.ownerKeys.isNotEmpty()

        waitingCard.shown(withWaiting && enrolled && w != null)
        if (withWaiting && enrolled && w != null) renderWaiting(w, busy, lifecycle == Lifecycle.ARMED)

        peopleCard.shown(withPeople && enrolled)
        if (!enrolled) {
            requestExitButton?.shown(false)
            return
        }
        val keys = p.ownerKeys.joinToString(", ") { fingerprint(it) }
        ownerRow.text = host.getString(R.string.people_owner, keys, secretName(p.ownerSecret)) +
            if (p.ownerScreenLock) "\n" + host.getString(R.string.people_screen_lock) else ""
        partnerRow.text = when {
            !p.hasPartner -> host.getString(R.string.people_no_partner)
            p.partnerKeys.size > 1 -> host.getString(
                R.string.people_partners,
                p.partnerKeys.size,
                p.partnerKeys.joinToString("\n") { who(it) },
            )
            else -> host.getString(
                R.string.people_partner,
                p.partnerKeys.firstOrNull()?.let { who(it) } ?: host.getString(R.string.people_no_key),
                secretName(p.partnerSecret),
            )
        } + (p.rule?.let { "\n\n" + ruleText(it, p.partnerKeys.size.coerceAtLeast(1)) } ?: "")
        val ready = p.partnerReadyMs
        readyText.shown(ready != null)
        if (ready != null) readyText.text = host.getString(R.string.partner_ready_text, host.duration(ready))
        stopReadyButton.shown(ready != null)

        ownerSecretButton.setText(if (p.ownerSecret == null) R.string.owner_secret_how else R.string.owner_secret_remove)
        // It stands in for the phone PIN or password, so there has to be one.
        screenLockButton.shown(p.ownerSecret != null)
        screenLockButton.setText(if (p.ownerScreenLock) R.string.screen_lock_turn_off else R.string.screen_lock_turn_on)
        // Another partner may join while there is room and no partner phone PIN.
        addPartnerButton.shown((!p.hasPartner || p.canAddPartnerKey) && ready == null)
        addPartnerButton.setText(if (p.hasPartner) R.string.add_another_partner else R.string.add_partner)
        val addStyle = if (p.hasPartner) QuitLockActivity.Style.RAISED else QuitLockActivity.Style.HELD
        if (addStyle != addPartnerStyle) with(host) { addPartnerButton.restyle(addStyle) }
        addPartnerStyle = addStyle
        // A partner phone PIN or password belongs to the one partner there is.
        partnerSecretButton.shown(p.partnerKeys.size == 1 || p.partnerSecret != null && p.partnerKeys.isNotEmpty())
        partnerSecretButton.setText(if (p.partnerSecret == null) R.string.partner_secret_how else R.string.partner_secret_remove)
        requestExitButton?.shown(p.ownerSecret != null && lifecycle == Lifecycle.ARMED)
        listOfNotNull(ownerSecretButton, screenLockButton, addPartnerButton, partnerSecretButton, stopReadyButton, requestExitButton).forEach { it.usable(!busy) }
    }

    private fun secretName(kind: SecretKind?) = host.getString(
        when (kind) {
            null -> R.string.secret_none
            SecretKind.PIN -> R.string.secret_kind_pin
            SecretKind.PASSWORD -> R.string.secret_kind_password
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
        // The bar shows who approved; TalkBack reads it as the same words as before.
        val tally = ApprovalTally.of(w.approved, w.needs, w.partnersSigned, w.partnersNeeded, people?.partnerKeys.orEmpty())
        val count = host.resources.getQuantityString(R.plurals.approvals_count, tally.required, tally.approved, tally.required)
        approvalBar.show(tally, count, host.getString(R.string.approvals_said, count, approved, needs))
        waitingWho.text = host.getString(R.string.waiting_expires, host.duration((w.payload.expires - System.currentTimeMillis()).coerceAtLeast(0)))
        waitingBlocked.shown(w.blockedBy != null)
        val blocked = w.blockedBy
        if (blocked == ResultCode.PENDING_ACTION_EXISTS) waitingBlocked.setText(R.string.waiting_blocked_pending)
        else if (blocked != null) waitingBlocked.text = host.getString(R.string.waiting_blocked, host.why(blocked))
        val p = people
        val ways = p?.let { ApprovalWays.of(w, it) }
        approveOwner.shown(ways?.owner == OwnerWay.SECRET)
        approvePartner.shown(ways?.partnerHere == true)
        confirmPartner.shown(ways?.owner == OwnerWay.CONFIRM_PARTNER)
        // Whoever cannot approve here: how they do it instead.
        val how = ways?.onComputer.orEmpty().sortedBy { it.wire }.map { role ->
            when {
                role == Role.OWNER -> host.getString(R.string.waiting_owner_how)
                (p?.partnerKeys?.size ?: 0) > 1 -> host.getString(R.string.waiting_partners_how)
                else -> host.getString(R.string.waiting_partner_how)
            }
        }
        // First, since it is the one way that needs nobody to come over.
        val fromAfar = if (Role.PARTNER in w.needs) partnersGroup()?.let { host.getString(R.string.waiting_group_how, it) } else null
        waitingHow.text = (listOfNotNull(fromAfar) + how).joinToString("\n\n")
        waitingHow.shown(waitingHow.text.isNotEmpty())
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
        is Body.PhoneSecret -> host.getString(R.string.waiting_phone_secret, roleName(body.role))
        Body.Exit -> host.getString(R.string.pending_exit)
        is Body.Enrol -> host.getString(R.string.ev_type_enrol)
    }

    /** For a key, its fingerprint; for a config, every change, marked as tightening or loosening. */
    private fun detail(w: WaitingInfo, armed: Boolean): String {
        when (val key = w.payload.body) {
            is Body.KeyAdd -> return host.getString(R.string.waiting_fingerprint, who(key.publicKey))
            is Body.KeyRemove -> return host.getString(R.string.waiting_fingerprint, fingerprint(key.publicKey))
            is Body.PartnerRemove -> return key.publicKey?.let { host.getString(R.string.waiting_fingerprint, who(it)) } ?: ""
            is Body.SetRule -> return ruleText(key.rule, (people?.partnerKeys?.size ?: 1).coerceAtLeast(1)) +
                "\n\n" + host.getString(R.string.waiting_rule_note)
            else -> {}
        }
        val body = w.payload.body as? Body.Config ?: return ""
        val current = w.currentConfig?.let(Config::parse)
        val proposed = Config.parse(body.config) ?: return host.getString(R.string.why_config)
        if (current == null) return ""
        return words.review(ConfigDiff.of(current, proposed), current, armed)
    }

    // --- Proving who is there ---

    /** Ask [role] to prove they are here, then run [use] off the main thread with the proof, and report. */
    private fun prove(role: Role, title: String, use: (Proof) -> Any?) {
        val kind = if (role == Role.OWNER) people?.ownerSecret else people?.partnerSecret
        approvals.prove(role, kind, title, people?.ownerScreenLock == true) { proof -> work({ use(proof) }, approvals::report) }
    }

    private fun approve(role: Role) {
        prove(role, host.getString(R.string.approve_title, roleName(role))) { proof -> processor.approveWaiting(role, proof) }
    }

    /**
     * A new partner key: the owner checks its fingerprint against the
     * partner's computer first, then approves with a tap while the phone is
     * still waiting for a partner key and has no owner phone PIN or
     * password, and with that PIN or password otherwise.
     */
    private fun confirmPartnerKey() {
        val w = waiting ?: return
        val key = (w.payload.body as? Body.KeyAdd)?.publicKey ?: return
        host.question(host.getString(R.string.confirm_partner_key), host.getString(R.string.confirm_partner_key_message, fingerprint(key)), R.string.confirm_partner_key) {
            if (w.tapAllowed) work({ processor.approveWaiting(Role.OWNER, Proof.Tap) }, approvals::report)
            else approve(Role.OWNER)
        }
    }

    private fun confirmCancelWaiting() {
        host.question(host.getString(R.string.cancel_pending_title), host.getString(R.string.cancel_waiting_message), R.string.cancel_waiting, QuitLockActivity.Style.CANCEL, R.string.keep) {
            work({ processor.cancelWaiting() }) {}
        }
    }

    fun requestExit() {
        val title = host.getString(R.string.request_exit)
        host.question(title, host.getString(R.string.request_exit_message, host.hours(core.tier)), R.string.request_exit, QuitLockActivity.Style.LOOSENING) {
            prove(Role.OWNER, title) { proof -> processor.requestExitOnPhone(proof) }
        }
    }

    // --- Phone secrets and adding a partner ---

    /**
     * A phone PIN or password is the one on that person's key, sent from
     * their computer (`phone_secret`): this phone never sets one, so a person
     * holding it cannot choose one for someone else. It can only remove one,
     * with that one.
     */
    private fun secretOf(role: Role) {
        val p = people ?: return
        val secret = if (role == Role.OWNER) p.ownerSecret else p.partnerSecret
        if (secret == null) {
            host.message(host.getString(if (role == Role.OWNER) R.string.owner_secret_how_message else R.string.partner_secret_how_message))
            return
        }
        val title = host.getString(if (role == Role.OWNER) R.string.owner_secret_remove else R.string.partner_secret_remove)
        host.question(title, host.getString(R.string.secret_remove_message), R.string.secret_remove) {
            prove(role, title) { proof -> processor.removeSecret(role, proof) }
        }
    }

    private fun ownerSecret() = secretOf(Role.OWNER)

    private fun partnerSecret() = secretOf(Role.PARTNER)

    /** Turning it on takes the owner's phone PIN or password; turning it off takes nothing. */
    private fun screenLock() {
        val p = people ?: return
        val kind = p.ownerSecret ?: return
        if (p.ownerScreenLock) return work({ processor.turnOffScreenLock(ScreenLockOff.TURNED_OFF) }) {}
        if (!ScreenLock.isSet(host)) return host.message(host.getString(R.string.screen_lock_none))
        val title = host.getString(R.string.screen_lock_turn_on)
        host.question(title, host.getString(R.string.screen_lock_message), R.string.screen_lock_action) {
            pad.ask(title, host.getString(R.string.secret_prompt, roleName(Role.OWNER)), kind) { secret ->
                work({ ScreenLock.turnOn(core, secret) }) { check ->
                    if (check is SecretCheck && check != SecretCheck.Right) host.message(approvals.refused(check))
                    else if (check == null) host.message(host.getString(R.string.screen_lock_failed))
                }
            }
        }
    }

    /** Offer the two ways to add a partner: in person, or far away. */
    fun addPartner() {
        val another = people?.hasPartner == true
        val sheet = Sheet(host, host.getString(if (another) R.string.add_another_partner else R.string.add_partner))
        if (another) sheet.words(host.getString(R.string.add_another_partner_message))
        sheet.button(R.string.add_partner_computer, QuitLockActivity.Style.HELD) {
            work({ processor.startPartnerReady() }) { ok ->
                if (ok == true) host.message(host.getString(R.string.add_partner_computer_message))
            }
        }
        sheet.button(R.string.add_partner_remote, QuitLockActivity.Style.RAISED) { host.message(host.getString(R.string.add_partner_remote_message)) }
        sheet.button(R.string.cancel, QuitLockActivity.Style.RAISED)
        sheet.show()
    }

    // --- Running and reporting ---

    /** Slow work (a phone secret is hashed slowly on purpose); the screen is busy meanwhile, so nothing is sent twice. */
    private fun work(action: () -> Any?, after: (Any?) -> Unit) {
        host.background(action, markBusy = true, after = after)
    }

    private fun android.view.View.shown(visible: Boolean) = with(host) { this@shown.shown(visible) }
    private fun Button.usable(enabled: Boolean) = with(host) { this@usable.usable(enabled) }
}
