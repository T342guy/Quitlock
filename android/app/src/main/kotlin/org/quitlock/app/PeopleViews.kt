package org.quitlock.app

import android.app.AlertDialog
import android.app.KeyguardManager
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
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
 * The parts of the screen about people (spec section 10): the change waiting
 * for approval, and who can approve and how. Phone secrets are checked off
 * the main thread, because the hash is slow on purpose.
 */
class PeopleViews(private val host: MainActivity, column: LinearLayout) {
    private val core get() = host.core
    private val processor get() = core.processor
    private val pad = SecretPad(host)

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
    /** Request exit lives in the keys card; the host makes it and hands it over. */
    lateinit var requestExitButton: Button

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
        approveOwner = host.button(waitingCard, R.string.approve_as_owner, MainActivity.Style.PRIMARY) { approve(Role.OWNER) }
        approvePartner = host.button(waitingCard, R.string.approve_as_partner, MainActivity.Style.PRIMARY) { approve(Role.PARTNER) }
        confirmPartner = host.button(waitingCard, R.string.confirm_partner_key, MainActivity.Style.PRIMARY) { confirmPartnerKey() }
        cancelWaiting = host.button(waitingCard, R.string.cancel_waiting, MainActivity.Style.SECONDARY) { confirmCancelWaiting() }

        peopleCard = host.card(column)
        peopleCard.addView(host.sectionTitle(R.string.section_people))
        ownerRow = host.text("", 14f, R.color.text).apply { setPadding(0, host.dp(6), 0, 0) }
        peopleCard.addView(ownerRow)
        partnerRow = host.text("", 14f, R.color.text).apply { setPadding(0, host.dp(8), 0, 0) }
        peopleCard.addView(partnerRow)
        readyText = host.text("", 14f, R.color.accent).apply { setPadding(0, host.dp(8), 0, 0) }
        peopleCard.addView(readyText)
        ownerSecretButton = host.button(peopleCard, R.string.owner_secret_set, MainActivity.Style.SECONDARY) { ownerSecret() }
        addPartnerButton = host.button(peopleCard, R.string.add_partner, MainActivity.Style.SECONDARY) { addPartner() }
        partnerSecretButton = host.button(peopleCard, R.string.partner_secret_change, MainActivity.Style.SECONDARY) { partnerSecret() }
        stopReadyButton = host.button(peopleCard, R.string.stop_partner_ready, MainActivity.Style.SECONDARY) {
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

        waitingCard.shown(enrolled && w != null)
        if (enrolled && w != null) renderWaiting(w, busy, lifecycle == Lifecycle.ARMED)

        peopleCard.shown(enrolled)
        if (!enrolled || p == null) {
            requestExitButton.shown(false)
            return
        }
        val keys = p.ownerKeys.joinToString(", ") { fingerprint(it) }
        ownerRow.text = host.getString(R.string.people_owner, keys, secretName(p.ownerSecret))
        partnerRow.text = if (!p.hasPartner) host.getString(R.string.people_no_partner)
        else host.getString(
            R.string.people_partner,
            p.partnerKey?.let { fingerprint(it) } ?: host.getString(R.string.people_no_key),
            secretName(p.partnerSecret),
        )
        val ready = p.partnerReadyMs
        readyText.shown(ready != null)
        if (ready != null) readyText.text = host.getString(R.string.partner_ready_text, host.duration(ready))
        stopReadyButton.shown(ready != null)

        ownerSecretButton.setText(if (p.ownerSecret == null) R.string.owner_secret_set else R.string.owner_secret_change)
        addPartnerButton.shown(!p.hasPartner && ready == null)
        val partnerAllowed = Role.PARTNER in p.allowMs
        partnerSecretButton.shown(p.hasPartner && (p.partnerSecret != null || partnerAllowed))
        partnerSecretButton.setText(if (p.partnerSecret == null || partnerAllowed) R.string.partner_secret_set else R.string.partner_secret_change)
        requestExitButton.shown(p.ownerSecret != null && lifecycle == Lifecycle.ARMED)
        listOf(ownerSecretButton, addPartnerButton, partnerSecretButton, stopReadyButton, requestExitButton).forEach { it.usable(!busy) }
    }

    private fun secretName(kind: SecretKind?) = host.getString(
        when (kind) {
            null -> R.string.secret_none
            SecretKind.PIN -> R.string.secret_kind_pin
            SecretKind.PASSWORD -> R.string.secret_kind_password
            SecretKind.SCREEN_LOCK -> R.string.secret_kind_screen_lock
        }
    )

    private fun roleName(role: Role) = host.getString(if (role == Role.OWNER) R.string.role_owner else R.string.role_partner)

    private fun renderWaiting(w: WaitingInfo, busy: Boolean, armed: Boolean) {
        waitingWhat.text = headline(w)
        waitingDetail.text = detail(w, armed)
        waitingDetail.shown(waitingDetail.text.isNotEmpty())
        val approved = w.approved.sortedBy { it.wire }.joinToString(", ") { roleName(it) }.ifEmpty { host.getString(R.string.nobody) }
        val needs = w.needs.sortedBy { it.wire }.joinToString(", ") { roleName(it) }.ifEmpty { host.getString(R.string.nobody) }
        waitingWho.text = host.getString(R.string.waiting_who, approved, needs, host.duration((w.payload.expires - System.currentTimeMillis()).coerceAtLeast(0)))
        waitingBlocked.shown(w.blockedBy != null)
        if (w.blockedBy == ResultCode.PENDING_ACTION_EXISTS) waitingBlocked.setText(R.string.waiting_blocked_pending)
        else if (w.blockedBy != null) waitingBlocked.text = w.blockedBy!!.wire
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
        Body.PartnerRemove -> host.getString(R.string.pending_partner_remove)
        is Body.PhoneSecretAllow -> host.getString(R.string.waiting_secret_allow, roleName(body.role))
        Body.Exit -> host.getString(R.string.pending_exit)
        is Body.Enrol -> host.getString(R.string.ev_type_enrol)
    }

    /** For a key, its fingerprint; for a config, every change, marked as tightening or loosening. */
    private fun detail(w: WaitingInfo, armed: Boolean): String {
        when (val key = w.payload.body) {
            is Body.KeyAdd -> return host.getString(R.string.waiting_fingerprint, fingerprint(key.publicKey))
            is Body.KeyRemove -> return host.getString(R.string.waiting_fingerprint, fingerprint(key.publicKey))
            else -> {}
        }
        val body = w.payload.body as? Body.Config ?: return ""
        val current = w.currentConfig?.let(Config::parse)
        val proposed = Config.parse(body.config) ?: return host.getString(R.string.why_config)
        if (current == null) return ""
        val changes = ConfigDiff.of(current, proposed)
        if (changes.isEmpty()) return host.getString(R.string.waiting_no_changes)
        val lines = changes.joinToString("\n") { "•  " + describe(it) }
        val loosening = changes.any { !it.tightening }
        return lines + "\n\n" + when {
            !armed -> host.getString(R.string.waiting_unarmed)
            loosening -> host.getString(R.string.waiting_loosening, host.duration(current.delayTier.millis))
            else -> host.getString(R.string.waiting_tightening)
        }
    }

    private fun describe(change: ConfigChange): String {
        val tag = host.getString(if (change.tightening) R.string.change_tightens else R.string.change_loosens)
        val setting = host.getString(
            when (change.setting) {
                Setting.DNS_HOST -> R.string.setting_dns
                Setting.DELAY_TIER -> R.string.setting_delay
                Setting.INSTALL_POLICY -> R.string.setting_installs
                Setting.TRUSTED_INSTALLERS -> R.string.setting_trusted
                Setting.APP_BLOCKLIST -> R.string.setting_app_blocklist
                Setting.APP_ALLOWLIST -> R.string.setting_app_allowlist
                Setting.BROWSER_ALLOWLIST -> R.string.setting_browsers
                Setting.SAFESEARCH -> R.string.setting_safesearch
                Setting.NO_INCOGNITO -> R.string.setting_incognito
                Setting.URL_BLOCKLIST -> R.string.setting_url_blocklist
                Setting.URL_ALLOWLIST -> R.string.setting_url_allowlist
                Setting.UNKNOWN -> R.string.setting_unknown
            }
        )
        // Tier names are written with underscores in the config: "very_long".
        val value = if (change.setting == Setting.DELAY_TIER) change.value.replace('_', ' ') else change.value
        val what = when (change.op) {
            ConfigChange.Op.ADDED -> host.getString(R.string.change_added, value)
            ConfigChange.Op.REMOVED -> host.getString(R.string.change_removed, value)
            ConfigChange.Op.SET -> if (change.setting == Setting.UNKNOWN) "" else host.getString(R.string.change_set, value)
        }
        return if (what.isEmpty()) "$tag · $setting" else "$tag · $setting: $what"
    }

    // --- Proving who is there ---

    /**
     * Ask [role] to prove they are here, then run [use] off the main thread
     * with the proof. For a PIN or password the check happens inside [use]
     * (the processor counts wrong tries); a screen lock is confirmed by Android first.
     */
    private fun prove(role: Role, title: String, use: (Proof) -> Any?) {
        val kind = (if (role == Role.OWNER) people?.ownerSecret else people?.partnerSecret) ?: return
        if (kind == SecretKind.SCREEN_LOCK) {
            host.confirmScreenLock(title) { work({ use(Proof.ScreenLock) }, ::report) }
            return
        }
        pad.ask(title, host.getString(R.string.secret_prompt, roleName(role)), kind) { secret ->
            work({ use(Proof.Secret(secret)) }, ::report)
        }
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
                work({ processor.approveWaiting(Role.OWNER, Proof.Tap) }, ::report)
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
                if (result == SecretCheck.Right) then() else report(Approval.Refused(result as SecretCheck))
            }
        }
    }

    // --- Changing phone secrets and adding a partner ---

    private fun hasScreenLock(): Boolean = host.getSystemService(KeyguardManager::class.java)?.isDeviceSecure == true

    private fun ownerSecret() {
        val p = people ?: return
        if (p.ownerSecret == null) {
            pad.choose(host.getString(R.string.owner_secret_set), hasScreenLock()) { kind, secret ->
                work({ processor.setSecret(Role.OWNER, kind, secret, null) }, ::report)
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
                work({ processor.setSecret(Role.PARTNER, kind, secret, null) }, ::report)
            }
            return
        }
        val options = buildList {
            add(host.getString(R.string.secret_change))
            if (p.partnerKey != null) add(host.getString(R.string.secret_remove))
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
        val options = arrayOf(
            host.getString(R.string.add_partner_pin),
            host.getString(R.string.add_partner_computer),
            host.getString(R.string.add_partner_remote),
        )
        AlertDialog.Builder(host)
            .setTitle(R.string.add_partner)
            .setItems(options) { _, which ->
                when (which) {
                    0 -> AlertDialog.Builder(host)
                        .setTitle(R.string.add_partner)
                        .setMessage(R.string.add_partner_pin_message)
                        .setPositiveButton(R.string.secret_next) { _, _ ->
                            pad.choose(host.getString(R.string.partner_secret_set), false) { kind, secret ->
                                work({ processor.setSecret(Role.PARTNER, kind, secret, null) }, ::report)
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

    private fun work(action: () -> Any?, after: (Any?) -> Unit) {
        host.background(action) { result ->
            if (result is ChangeAfter) {
                // Ask for the new secret now; the old one was right, and is proved again on save.
                val title = host.getString(if (result.role == Role.OWNER) R.string.owner_secret_change else R.string.partner_secret_change)
                pad.choose(title, result.role == Role.OWNER && hasScreenLock()) { kind, secret ->
                    work({ processor.setSecret(result.role, kind, secret, result.proof) }, ::report)
                }
                return@background
            }
            after(result)
        }
    }

    private fun report(result: Any?) {
        val text = when (result) {
            is Approval.Done -> if (result.result.code == ResultCode.OK) null else host.describe(result.result)
            Approval.NothingWaiting, Approval.NotNeeded -> null
            is Approval.Refused -> refused(result.why)
            is SecretChange.Refused -> refused(result.why)
            SecretChange.Invalid -> host.getString(R.string.secret_invalid)
            SecretChange.NeedsApproval -> host.getString(R.string.secret_needs_approval)
            SecretChange.NotNow -> host.getString(R.string.arm_needs_enrolment)
            SecretChange.Done -> null
            else -> null
        }
        if (text != null) host.message(text)
    }

    private fun refused(why: SecretCheck): String = when (why) {
        is SecretCheck.Wrong -> host.getString(R.string.secret_wrong) +
            if (why.waitMs > 0) " " + host.getString(R.string.secret_wait, host.duration(why.waitMs)) else ""
        is SecretCheck.Locked -> host.getString(R.string.secret_locked, host.duration(why.waitMs))
        SecretCheck.NotSet -> host.getString(R.string.secret_not_set)
        SecretCheck.Right -> ""
    }

    private fun android.view.View.shown(visible: Boolean) = with(host) { this@shown.shown(visible) }
    private fun Button.usable(enabled: Boolean) = with(host) { this@usable.usable(enabled) }
}
