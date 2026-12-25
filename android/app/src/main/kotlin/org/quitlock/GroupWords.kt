package org.quitlock

import org.quitlock.circle.protocol.Item
import org.quitlock.circle.protocol.KnownLeader
import org.quitlock.circle.protocol.LinkState
import org.quitlock.circle.protocol.Refusal
import org.quitlock.core.Body
import org.quitlock.core.Config
import org.quitlock.core.ConfigDiff
import org.quitlock.core.Enrolment
import org.quitlock.core.fingerprint

/**
 * People, messages and errors of the phone's group in plain words, for the
 * group screen and the People screen. Names come from the group's server and
 * are for reading only: the fingerprint beside one is what the phone checked.
 */
class GroupWords(private val host: QuitLockActivity) {
    private val config = ConfigWords(host)

    /** "Danielle · Youth pastor (Leader), formerly Dana", or null for someone the group does not know. */
    fun person(known: KnownLeader?): String? {
        val leader = known?.leader ?: return null
        val before = known.formerly ?: return leader.fullName
        return host.getString(R.string.group_formerly, leader.fullName, before)
    }

    /** A leader in the list, with their key and whether it is one of this phone's partners. */
    fun leader(known: KnownLeader, enrolment: Enrolment): String {
        val key = known.leader.publicKey ?: return host.getString(R.string.group_leader_no_key, person(known))
        val line = if (key in enrolment.partnerKeys) R.string.group_leader_partner else R.string.group_leader_key
        return host.getString(line, person(known), fingerprint(key))
    }

    fun title(kind: Item.Kind): String = host.getString(
        when (kind) {
            Item.Kind.ADD_LEADER -> R.string.group_item_leader
            Item.Kind.SUGGESTION -> R.string.group_item_suggestion
            Item.Kind.LOG_REQUEST -> R.string.group_item_log
        }
    )

    /** Who sent [item], with their key. A new partner's is in [detail], where it is to be checked. */
    fun from(item: Item, link: LinkState): String {
        if (item.from == null) return host.getString(R.string.group_item_from_you)
        val known = link.leader(item.from) ?: return host.getString(R.string.group_item_from_unknown)
        val key = known.leader.publicKey?.takeIf { item.kind != Item.Kind.ADD_LEADER }
            ?: return host.getString(R.string.group_item_from, person(known))
        return host.getString(R.string.group_item_from_key, person(known), fingerprint(key))
    }

    /** What accepting [item] would do, and when. */
    fun detail(item: Item, link: LinkState, enrolment: Enrolment, armed: Boolean): String = when (val body = item.body()) {
        is Body.KeyAdd -> listOf(
            host.getString(R.string.group_leader_detail, link.leader(item.from)?.leader?.nickname.orEmpty()),
            fingerprint(body.publicKey),
            host.getString(R.string.group_leader_check),
            when {
                !enrolment.hasPartner -> host.getString(R.string.group_leader_first)
                armed -> host.getString(R.string.group_leader_another_armed, host.duration(delayOf(enrolment)))
                else -> host.getString(R.string.group_leader_another)
            },
        ).joinToString("\n\n")
        is Body.Config -> suggestion(body, enrolment, armed)
        else -> host.getString(R.string.group_log_detail)
    }

    private fun delayOf(enrolment: Enrolment) = (enrolment.config?.let(Config::parse) ?: Config.DEFAULT).delayTier.millis

    private fun suggestion(body: Body.Config, enrolment: Enrolment, armed: Boolean): String {
        if (body.replaces != enrolment.config) return host.getString(R.string.group_suggestion_outdated)
        val current = enrolment.config?.let(Config::parse)
        val proposed = Config.parse(body.config)
        if (current == null || proposed == null) return host.getString(R.string.why_config)
        return config.review(ConfigDiff.of(current, proposed), current, armed)
    }

    /** [LinkState.lastError] in words, or null when the last sync worked. */
    fun problem(error: String?): String? = when (error) {
        null -> null
        LinkState.NOT_REACHED -> host.getString(R.string.group_error_not_reached)
        LinkState.NOT_READ -> host.getString(R.string.group_error_not_read)
        Refusal.STALE.wire -> host.getString(R.string.group_error_stale)
        Refusal.TOO_MANY.wire -> host.getString(R.string.group_error_too_many)
        Refusal.WRONG_SERVER.wire -> host.getString(R.string.group_error_wrong_server)
        else -> host.getString(R.string.group_error_other, error)
    }

    /** Why the group would not take the phone's request to join. */
    fun refused(why: Refusal): String = when (why) {
        Refusal.ALIAS_TAKEN -> host.getString(R.string.group_join_alias_taken)
        Refusal.ALIAS_INVALID -> host.getString(R.string.group_join_alias_invalid)
        Refusal.CLOSED -> host.getString(R.string.group_join_closed)
        else -> problem(why.wire).orEmpty()
    }
}
