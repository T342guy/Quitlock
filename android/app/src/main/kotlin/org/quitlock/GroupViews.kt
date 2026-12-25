package org.quitlock

import android.text.InputFilter
import android.text.InputType
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import org.quitlock.circle.protocol.Device
import org.quitlock.circle.protocol.Item
import org.quitlock.circle.protocol.LinkState
import org.quitlock.circle.protocol.Names
import org.quitlock.circle.protocol.ServerAddress
import org.quitlock.core.Enrolment
import org.quitlock.core.Lifecycle

/*
 * The parts of the group screen (GroupActivity): the form for joining, the
 * wait for a leader, what the group sent, and the group itself.
 */

/** What the group screen shows, read off the main thread. */
internal class GroupSnapshot(val lifecycle: Lifecycle, val enrolment: Enrolment, val link: LinkState?, val device: Device) {
    val armed get() = lifecycle == Lifecycle.ARMED

    /** Set up from a computer, so there is a phone for a group to see. */
    val ready get() = lifecycle != Lifecycle.NOT_OWNER && enrolment.deviceId != null && enrolment.complete
}

/**
 * Asking to join a group: its address, a name, and exactly what the group
 * will see, with this phone's own details filled in. Built once and kept, so
 * that nothing typed is lost when the screen reads the phone again.
 */
internal class JoinForm(private val host: GroupActivity, column: LinearLayout, private val ask: (ServerAddress, String) -> Unit) {
    private val card = host.card(column)
    private val beforeArming = host.text(host.getString(R.string.group_join_before_arming), 14f, R.color.waiting_text)
    private val address: EditText
    private val alias: EditText
    private val seen = host.card(column)
    private val button: Button

    init {
        card.addView(host.sectionTitle(R.string.group_join))
        card.addView(host.text(host.getString(R.string.group_join_intro), 15f, R.color.ink_soft).apply { setPadding(0, host.dp(6), 0, 0) })
        // Before anything is typed or sent.
        card.addView(host.text(host.getString(R.string.group_beta), 15f, R.color.ink).apply { setPadding(0, host.dp(8), 0, 0) })
        card.addView(beforeArming.apply { setPadding(0, host.dp(8), 0, 0) })
        address = field(R.string.group_address, R.string.group_address_hint, InputType.TYPE_TEXT_VARIATION_URI or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS, 200)
        alias = field(R.string.group_alias, R.string.group_alias_hint, InputType.TYPE_TEXT_FLAG_CAP_WORDS, Names.MAX_NICKNAME)
        card.addView(host.text(host.getString(R.string.group_alias_note), 13f, R.color.ink_muted).apply { setPadding(0, host.dp(4), 0, 0) })
        button = host.button(column, R.string.group_ask, QuitLockActivity.Style.HELD, ::submit)
        show(false)
    }

    private fun show(visible: Boolean) = with(host) { listOf(card, seen, button).forEach { it.shown(visible) } }

    private fun field(label: Int, hint: Int, type: Int, max: Int): EditText {
        val input = EditText(host).apply {
            id = android.view.View.generateViewId()
            inputType = InputType.TYPE_CLASS_TEXT or type
            isSingleLine = true
            setHint(hint)
            with(host) { asField() }
            filters = arrayOf(InputFilter.LengthFilter(max))
        }
        // The label names the field for TalkBack too.
        card.addView(host.text(host.getString(label), 15f, R.color.ink_soft).apply {
            setPadding(0, host.dp(14), 0, 0)
            labelFor = input.id
        })
        card.addView(input, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = host.dp(6) })
        return input
    }

    private fun submit() {
        val server = ServerAddress.parse(address.text.toString())
        val name = Names.nickname(alias.text.toString())
        when {
            server == null -> host.message(host.getString(R.string.group_bad_address))
            name == null -> host.message(host.getString(R.string.group_bad_alias))
            else -> ask(server, name)
        }
    }

    private var shown: Device? = null

    fun render(now: GroupSnapshot, visible: Boolean, asking: Boolean) = with(host) {
        show(visible)
        beforeArming.shown(!now.armed)
        button.setText(if (asking) R.string.group_asking else R.string.group_ask)
        button.usable(!asking && !busy)
        if (!visible || now.device == shown) return@with
        shown = now.device
        seen.removeAllViews()
        seen.addView(sectionTitle(R.string.group_sees_title))
        seen.addView(text(getString(R.string.group_sees_who), 15f, R.color.ink).apply { setPadding(0, dp(6), 0, 0) })
        sees(R.string.group_sees_protection, getString(R.string.group_sees_protection_detail))
        sees(R.string.group_sees_history, getString(R.string.group_sees_history_detail))
        val details = now.device.details.joinToString(", ") { (name, value) -> "$name $value" }
        sees(R.string.group_sees_phone, getString(R.string.group_sees_phone_detail, now.device.name + ", " + now.device.system, details))
        seen.addView(text(getString(R.string.group_sees_never), 15f, R.color.ink).apply { setPadding(0, dp(12), 0, 0) })
    }

    private fun sees(label: Int, what: String) = with(host) {
        seen.addView(text(getString(label), 14f, R.color.ink, bold = true).apply { setPadding(0, dp(12), 0, 0) })
        seen.addView(text(what, 15f, R.color.ink_soft).apply { setPadding(0, dp(2), 0, 0) })
    }
}

/** The code to read to a leader, until one accepts the phone. */
internal fun GroupActivity.askedCard(parent: LinearLayout, link: LinkState) {
    val (_, body) = bandedCard(parent, R.drawable.ic_hourglass, getString(R.string.group_asked_band))
    body.addView(display(if (link.group.isEmpty()) getString(R.string.group_asked_title_unnamed) else getString(R.string.group_asked_title, link.group), 24f))
    body.addView(code(link.joinCode))
    body.addView(text(getString(R.string.group_asked_detail), 15f, R.color.ink_soft).apply { setPadding(0, dp(12), 0, 0) })
    problemLine(body, link)
    button(body, R.string.group_check_again, QuitLockActivity.Style.RAISED, ::syncNow).usable(!talking)
    button(parent, R.string.group_withdraw, QuitLockActivity.Style.PLAIN) { confirmLeave(R.string.group_withdraw_message, R.string.group_withdraw) }
}

/** A code to read out or type somewhere else: large, in a well; a long one with its groups two to a line. */
internal fun QuitLockActivity.code(value: String) = display(value.split(' ').chunked(2).joinToString("\n") { it.joinToString(" ") }, 34f).apply {
    // Spread out, for reading aloud.
    letterSpacing = 0.03f
    setLineSpacing(0f, 1.15f)
    gravity = Gravity.CENTER
    setTextIsSelectable(true)
    // TalkBack reads it as one code.
    contentDescription = value
    setPadding(dp(12), dp(18), dp(12), dp(18))
    background = rounded(R.color.well, 18)
    layoutParams = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(16) }
}

private fun GroupActivity.problemLine(parent: LinearLayout, link: LinkState) {
    val problem = words.problem(link.lastError) ?: return
    parent.addView(text(problem, 15f, R.color.loosening_text).apply { setPadding(0, dp(10), 0, 0) })
}

/**
 * One thing the group sent: who it is from, what it would do and when, and
 * their note. [first] has the screen's one filled button.
 */
internal fun GroupActivity.itemCard(parent: LinearLayout, item: Item, now: GroupSnapshot, link: LinkState, first: Boolean) {
    val icon = when (item.kind) {
        Item.Kind.ADD_LEADER -> R.drawable.ic_person_add
        Item.Kind.SUGGESTION -> R.drawable.ic_approvals
        Item.Kind.LOG_REQUEST -> R.drawable.ic_history
    }
    val (_, body) = bandedCard(parent, icon, words.title(item.kind))
    body.addView(text(words.from(item, link), 16f, R.color.ink, bold = true))
    if (item.note.isNotEmpty()) {
        body.addView(text(getString(R.string.group_item_note, item.note), 15f, R.color.ink).apply { setPadding(0, dp(8), 0, 0) })
    }
    body.addView(text(words.detail(item, link, now.enrolment, now.armed), 15f, R.color.ink_soft).apply {
        setPadding(0, dp(8), 0, 0)
        setTextIsSelectable(true)
    })
    val style = if (first) QuitLockActivity.Style.HELD else QuitLockActivity.Style.RAISED
    button(body, R.string.group_accept, style) { accept(item) }.usable(!busy && !talking)
    button(body, R.string.group_decline, QuitLockActivity.Style.RAISED) { decline(item) }.usable(!busy)
}

/** The group itself: when it last heard from the phone, its leaders, the website, and leaving. */
internal fun GroupActivity.groupCards(parent: LinearLayout, now: GroupSnapshot, link: LinkState) {
    val about = card(parent)
    about.addView(sectionTitle(link.group.ifEmpty { getString(R.string.group_title) }))
    about.addView(text(getString(R.string.group_named, link.alias), 15f, R.color.ink_soft).apply { setPadding(0, dp(4), 0, dp(6)) })
    about.addView(factRow(getString(R.string.group_server), link.server.name))
    about.addView(factRow(getString(R.string.group_synced), syncedText(link)))
    problemLine(about, link)
    button(about, if (talking) R.string.group_syncing else R.string.group_sync_now, QuitLockActivity.Style.RAISED, ::syncNow).usable(!talking)

    if (link.leaders.isNotEmpty()) {
        val leaders = card(parent)
        leaders.addView(sectionTitle(R.string.group_leaders))
        for (leader in link.leaders) {
            leaders.addView(text(words.leader(leader, now.enrolment), 15f, R.color.ink).apply { setPadding(0, dp(8), 0, 0) })
        }
    }

    val more = card(parent)
    more.addView(sectionTitle(R.string.group_more))
    more.addView(text(getString(R.string.group_more_detail), 15f, R.color.ink_soft).apply { setPadding(0, dp(6), 0, 0) })
    button(more, R.string.group_code, QuitLockActivity.Style.RAISED, ::signInCode).usable(!talking)
    button(more, R.string.group_send_log, QuitLockActivity.Style.RAISED, ::confirmSendLog).usable(!talking)

    // Always usable, whatever else is going on: there is always a way out.
    button(parent, R.string.group_leave, QuitLockActivity.Style.PLAIN) { confirmLeave(R.string.group_leave_message, R.string.group_leave) }
}

/** Whole minutes: the screen is not built again for less. */
private fun GroupActivity.syncedText(link: LinkState): String {
    val minutes = minutesSince(link.lastSync ?: return getString(R.string.group_synced_never))
    return if (minutes == 0L) getString(R.string.group_synced_now) else getString(R.string.group_synced_ago, duration(minutes * 60_000))
}

internal fun minutesSince(timeMs: Long) = (System.currentTimeMillis() - timeMs).coerceAtLeast(0) / 60_000
