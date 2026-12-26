package org.quitlock

import android.content.Intent
import android.os.SystemClock
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import org.quitlock.circle.protocol.LinkState
import org.quitlock.core.Config
import org.quitlock.core.Enrolment
import org.quitlock.core.Lifecycle
import org.quitlock.core.Pending
import org.quitlock.core.SetupStage
import java.text.DateFormat
import java.util.Date

/*
 * The islands of the main screen (MainActivity): the state, the countdown,
 * the other screens, and the computer. Each shows a HomeSnapshot.
 */

/**
 * What the main screen shows about the phone, read on the worker: reading it
 * takes several calls into the system, too slow for the main thread.
 */
internal class HomeSnapshot(
    val lifecycle: Lifecycle,
    val stage: SetupStage,
    val enrolment: Enrolment,
    /** The enrolled config; null until one has arrived. Never the defaults. */
    val config: Config?,
    val canArm: Boolean,
    val keepsAdbOff: Boolean,
    val updateError: String?,
    /** A removal started and not yet finished. */
    val removing: Boolean,
    /** A removal gave up device owner; the app can be uninstalled. */
    val removed: Boolean,
    val removedDnsHost: String?,
    /** Private DNS is on the fallback filter, since the DNS filter did not answer. */
    val onDnsFallback: Boolean,
    /** What the last background upkeep could not do. */
    val upkeepError: String?,
    /** What the last self-check found. */
    val problems: List<String>,
    val suspended: Int,
    val pending: Pending?,
    /** The group the phone is in or asked to join, or null. */
    val group: LinkState?,
    /** A week has passed since the last update or answer ([UpdateNotice]). */
    val updateReminder: Boolean,
    /** When this version was installed, in wall-clock time. */
    val installedAtMs: Long,
    /** When [pending] was read (elapsedRealtime), so the timer can run between reads. */
    val readAt: Long,
) {
    val armed get() = lifecycle == Lifecycle.ARMED

    /** Set up far enough for partners, who may join from here on. */
    val takesPartners get() = stage == SetupStage.READY || armed
}

/**
 * The phone's state in large type at the top of the main screen: a lock on a
 * square, the state, what it means, what the self-check found, and what went
 * wrong if anything did. Never hidden.
 */
internal class StateIsland(private val host: QuitLockActivity, parent: LinearLayout, onArm: () -> Unit) {
    private val glyph = ImageView(host).apply { importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO }
    private val square = FrameLayout(host).apply { addView(glyph, FrameLayout.LayoutParams(host.dp(28), host.dp(28), Gravity.CENTER)) }
    private val name = host.display("", 40f).apply { isAccessibilityHeading = true }
    private val detail = host.text("", 16f, R.color.ink_soft).apply { setPadding(0, host.dp(12), 0, 0) }
    private val fallback = host.text("", 14f, R.color.waiting_text).apply { setPadding(0, host.dp(10), 0, 0) }
    private val checkIcon = host.icon(R.drawable.ic_check, R.color.held_text, 18).apply { (layoutParams as LinearLayout.LayoutParams).marginEnd = host.dp(8) }
    private val checkText = host.text("", 14f, R.color.held_text).apply { typeface = Fonts.semibold(host) }
    private val check: LinearLayout
    private val problems = host.text("", 14f, R.color.loosening_text).apply { setPadding(0, host.dp(12), 0, 0) }
    private val arm: Button
    private val uninstall: Button

    init {
        val island = host.card(parent).apply {
            setPadding(host.dp(20), host.dp(20), host.dp(20), host.dp(20))
            // The check line's touch area reaches into the padding.
            clipToPadding = false
        }
        island.addView(LinearLayout(host).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            addView(square, LinearLayout.LayoutParams(host.dp(52), host.dp(52)).apply { marginEnd = host.dp(14) })
            addView(name, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        })
        island.addView(detail)
        island.addView(fallback)
        check = LinearLayout(host).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = host.dp(48)
            setPadding(host.dp(8), 0, host.dp(8), 0)
            with(host) { tappable(14) { startActivity(Intent(host, ChecksActivity::class.java)) } }
            addView(checkIcon)
            addView(checkText, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        }
        // As tall as a finger needs, but no further from the words above than they are apart.
        island.addView(check, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { setMargins(-host.dp(8), 0, -host.dp(8), -host.dp(12)) })
        island.addView(problems)
        arm = host.button(island, R.string.button_arm, QuitLockActivity.Style.HELD, onArm)
        uninstall = host.button(island, R.string.button_uninstall, QuitLockActivity.Style.HELD, host::offerUninstall)
    }

    /** Show [s]; [dueProblem] is why a change whose delay has passed could not be applied. */
    fun render(s: HomeSnapshot, busy: Boolean, dueProblem: String?) = with(host) {
        show(
            when (s.stage) {
                SetupStage.NOT_OWNER -> R.string.state_not_owner
                SetupStage.NO_KEYS -> R.string.state_no_keys
                SetupStage.READY -> R.string.state_unarmed
                SetupStage.ARMED -> R.string.state_armed
            },
            s.armed,
        )
        detail.text = meaning(s)
        // The one setting that is not what the user chose, and why.
        val config = s.config
        val instead = config?.dnsFallback?.takeIf { s.onDnsFallback && s.lifecycle != Lifecycle.NOT_OWNER }
        fallback.shown(instead != null)
        if (instead != null) fallback.text = getString(R.string.dns_on_fallback, instead, config.dnsHost)
        check.shown(s.armed)
        if (s.armed) {
            if (s.problems.isEmpty()) showCheck(getString(R.string.check_ok), R.drawable.ic_check, R.color.held_text, opens = true)
            else showCheck(resources.getQuantityString(R.plurals.check_problems, s.problems.size, s.problems.size), R.drawable.ic_alert, R.color.loosening_text, opens = true)
        }
        val wrong = listOfNotNull(
            s.updateError?.let { getString(R.string.update_failed, it) },
            dueProblem?.let { getString(R.string.due_failed, it) },
            s.upkeepError?.takeIf { dueProblem == null }?.let { getString(R.string.upkeep_failed, it) },
            getString(R.string.removal_unfinished).takeIf { s.removing && s.lifecycle == Lifecycle.UNARMED },
            getString(R.string.state_damaged).takeIf { s.enrolment.damaged && s.lifecycle != Lifecycle.NOT_OWNER },
        )
        problems.shown(wrong.isNotEmpty())
        problems.text = wrong.joinToString("\n\n")
        arm.shown(s.lifecycle == Lifecycle.UNARMED && s.canArm)
        arm.usable(!busy)
        uninstall.shown(s.lifecycle == Lifecycle.NOT_OWNER && s.removed)
        uninstall.usable(!busy)
    }

    private fun show(state: Int, armed: Boolean) {
        name.setText(state)
        square.background = host.rounded(if (armed) R.color.held else R.color.raised, 16)
        glyph.setImageDrawable(host.getDrawable(if (armed) R.drawable.ic_lock else R.drawable.ic_unlock)?.mutate()?.apply {
            setTint(host.getColor(if (armed) R.color.on_held else R.color.ink))
        })
    }

    private fun meaning(s: HomeSnapshot): String = when (s.stage) {
        SetupStage.NOT_OWNER -> when {
            !s.removed -> host.getString(R.string.detail_not_owner)
            s.removedDnsHost != null -> host.getString(R.string.detail_removed) + "\n\n" + host.getString(R.string.detail_removed_dns, s.removedDnsHost)
            else -> host.getString(R.string.detail_removed)
        }
        SetupStage.NO_KEYS -> host.getString(R.string.detail_no_keys)
        SetupStage.READY -> host.getString(R.string.detail_unarmed)
        // Only the delay the phone really has: never a default standing in for it.
        SetupStage.ARMED -> s.config?.delayTier?.let { tier ->
            host.getString(if (s.enrolment.hasPartner) R.string.detail_armed_partner else R.string.detail_armed, host.hours(tier))
        } ?: host.getString(R.string.detail_armed_no_config)
    }

    /** The self-check's result, which [opens] the Checks screen. */
    private fun showCheck(value: String, drawable: Int, color: Int, opens: Boolean) = with(host) {
        check.shown(true)
        checkText.text = value
        checkText.setTextColor(getColor(color))
        checkIcon.setImageDrawable(getDrawable(drawable)?.mutate()?.apply { setTint(getColor(color)) })
        check.isClickable = opens
        check.isFocusable = opens
    }
}

/** What counts down, as a ring, and the button that cancels it; for a moment afterwards, that it was cancelled. */
internal class CountdownIsland(private val host: QuitLockActivity, parent: LinearLayout, onCancel: () -> Unit) {
    private val words = EventWords(host)
    private val island = host.card(parent).apply { setPadding(host.dp(20), host.dp(24), host.dp(20), host.dp(20)) }
    private val ring = CountdownRing(host)
    private val cancel: Button
    private val cancelled = host.card(parent)

    /** Set when the user cancels the change here; forgotten when they leave the screen. */
    var wasCancelled = false

    init {
        island.addView(ring, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply {
            gravity = Gravity.CENTER_HORIZONTAL
            bottomMargin = host.dp(10)
        })
        cancel = host.button(island, R.string.button_cancel_pending, QuitLockActivity.Style.CANCEL, onCancel)
        cancelled.addView(host.sectionTitle(R.string.pending_cancelled))
        cancelled.addView(host.text(host.getString(R.string.pending_cancelled_detail), 16f, R.color.ink_soft))
        cancelled.accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
    }

    fun render(s: HomeSnapshot, busy: Boolean) = with(host) {
        val pending = s.pending
        island.shown(pending != null)
        cancelled.shown(pending == null && wasCancelled && s.armed)
        cancel.usable(!busy)
        if (pending != null) {
            val left = (pending.countdown.remainingMs - (SystemClock.elapsedRealtime() - s.readAt)).coerceAtLeast(0)
            ring.show(left, pending.totalMs, words.describe(pending.kind, pending.data))
        }
    }
}

/** The weekly reminder to look for an update: what is installed, where the newest version is, and how to install it. */
internal class UpdateIsland(private val host: QuitLockActivity, parent: LinearLayout) {
    private val island = host.card(parent)
    private val detail = host.text("", 14f, R.color.ink_soft)

    /** Answered just now, which the next read of the phone's state will say too. */
    private var answered = false

    init {
        island.addView(host.sectionTitle(R.string.update_reminder_title))
        island.addView(detail)
        host.button(island, R.string.update_reminder_see, QuitLockActivity.Style.RAISED) {
            if (!UpdateNotice.openReleases(host)) host.message(host.getString(R.string.update_reminder_no_browser))
        }
        host.button(island, R.string.update_reminder_done, QuitLockActivity.Style.RAISED) {
            UpdateNotice.answered(host)
            answered = true
            island.visibility = View.GONE
        }
    }

    fun render(s: HomeSnapshot) = with(host) {
        if (!s.updateReminder) answered = false
        // Not beside a countdown, which matters more.
        val show = s.updateReminder && !answered && s.pending == null
        if (show) {
            val installed = DateFormat.getDateInstance(DateFormat.LONG).format(Date(s.installedAtMs))
            detail.text = getString(R.string.update_reminder_detail, BuildConfig.VERSION_NAME, installed)
        }
        island.shown(show)
    }
}

/** The ways to the other screens. */
internal class MoreIsland(private val host: QuitLockActivity, parent: LinearLayout) {
    private val island = host.navCard(parent)
    private val checks = row(R.string.section_checks) { Intent(host, ChecksActivity::class.java) }
    private val people = row(R.string.section_people) { Intent(host, PeopleActivity::class.java) }
    private val addPartner = row(R.string.add_partner) { Intent(host, PeopleActivity::class.java).putExtra(PeopleActivity.EXTRA_ADD_PARTNER, true) }
    private val group = row(R.string.group_title, beta = true) { Intent(host, GroupActivity::class.java) }
    private val joinGroup = row(R.string.group_join, beta = true) { Intent(host, GroupActivity::class.java) }
    private val leave: Pair<LinearLayout, TextView>

    init {
        row(R.string.section_history) { Intent(host, HistoryActivity::class.java) }
        leave = row(R.string.section_leave) { Intent(host, LeaveActivity::class.java) }
    }

    private fun row(label: Int, beta: Boolean = false, to: () -> Intent) = host.navRow(island, label, beta) { host.startActivity(to()) }

    /** Show [s]; [wantsFirstPartner] offers Add a partner in a row of its own. */
    fun render(s: HomeSnapshot, wantsFirstPartner: Boolean) = with(host) {
        checks.first.shown(s.armed)
        checks.second.text = if (s.suspended > 0) resources.getQuantityString(R.plurals.apps_suspended_count, s.suspended, s.suspended) else ""
        people.first.shown(s.takesPartners)
        val partners = s.enrolment.partnerKeys.size
        people.second.text = if (partners > 0) resources.getQuantityString(R.plurals.people_row_partners, partners, partners) else ""
        // Easy to find until there is one; then People has Add another partner.
        addPartner.first.shown(s.takesPartners && wantsFirstPartner)
        val link = s.group
        group.first.shown(link != null && s.lifecycle != Lifecycle.NOT_OWNER)
        group.second.text = when {
            link == null -> ""
            !link.joined -> getString(R.string.group_row_asked)
            link.inbox.isEmpty() -> ""
            else -> resources.getQuantityString(R.plurals.group_row_inbox, link.inbox.size, link.inbox.size)
        }
        // Before arming, when partners join without a delay; later it is in Settings.
        joinGroup.first.shown(link == null && s.stage == SetupStage.READY && s.enrolment.complete)
        leave.first.shown(s.lifecycle != Lifecycle.NOT_OWNER)
    }
}

/** Whether a computer is connected, the one tap an armed phone may need for it, and files instead of a cable. */
internal class ComputerIsland(
    private val host: QuitLockActivity,
    parent: LinearLayout,
    onDebugging: () -> Unit,
    onImport: () -> Unit,
    onAllowWifi: () -> Unit,
) {
    private val island = host.card(parent)
    private val words = host.text("", 14f, R.color.ink_muted).apply { setPadding(0, host.dp(4), 0, host.dp(4)) }
    private val wifiWords = host.text("", 14f, R.color.ink_muted).apply { setPadding(0, 0, 0, host.dp(4)) }
    private val allowWifi: Button
    private val debugging: Button
    private val importFile: Button

    init {
        island.addView(host.sectionTitle(R.string.section_computer))
        island.addView(words)
        island.addView(wifiWords)
        allowWifi = host.button(island, R.string.button_allow_wifi, QuitLockActivity.Style.RAISED, onAllowWifi)
        debugging = host.button(island, host.getString(R.string.button_debugging_on, host.duration(DebugWindow.LIMIT_MS)), QuitLockActivity.Style.RAISED, onDebugging)
        importFile = host.button(island, R.string.button_import, QuitLockActivity.Style.RAISED, onImport)
    }

    /** Show [s], with [windowMs] left of USB debugging, or null when it is off, and whether [wifi] can be used. */
    fun render(s: HomeSnapshot, busy: Boolean, windowMs: Long?, connected: Boolean, wifi: WifiListener.State) = with(host) {
        island.shown(s.lifecycle != Lifecycle.NOT_OWNER)
        words.text = when {
            windowMs != null -> getString(R.string.debugging_open, minutes(windowMs))
            connected -> getString(R.string.computer_connected)
            s.keepsAdbOff -> getString(R.string.computer_idle_armed)
            else -> getString(R.string.computer_idle)
        }
        words.setTextColor(getColor(if (windowMs != null || connected) R.color.ink else R.color.ink_muted))
        wifiWords.text = when (wifi) {
            WifiListener.State.Off -> ""
            WifiListener.State.NotAllowed -> getString(R.string.wifi_not_allowed)
            WifiListener.State.NoNetwork -> getString(R.string.wifi_no_network)
            is WifiListener.State.Listening -> getString(R.string.wifi_listening, wifi.addresses.joinToString(getString(R.string.wifi_or)))
        }
        wifiWords.shown(wifi != WifiListener.State.Off)
        allowWifi.shown(wifi == WifiListener.State.NotAllowed)
        debugging.text = if (windowMs != null) getString(R.string.button_debugging_off) else getString(R.string.button_debugging_on, duration(DebugWindow.LIMIT_MS))
        debugging.shown(windowMs != null || s.keepsAdbOff)
        debugging.usable(!busy)
        importFile.usable(!busy)
    }

    private fun minutes(ms: Long): String {
        val seconds = (ms + 999) / 1000
        return "%d:%02d".format(seconds / 60, seconds % 60)
    }
}
