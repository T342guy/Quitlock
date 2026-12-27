package org.quitlock

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import android.widget.Space
import org.quitlock.core.Approval
import org.quitlock.core.BundleResult
import org.quitlock.core.Config
import org.quitlock.core.ConfigChange
import org.quitlock.core.ConfigDiff
import org.quitlock.core.InstalledApp
import org.quitlock.core.Json
import org.quitlock.core.Lifecycle
import org.quitlock.core.ResultCode
import org.quitlock.core.Role
import org.quitlock.core.SecretKind
import org.quitlock.core.Setting

/**
 * The review of a change proposed on the phone (docs/src/guide/phone-app.md,
 * "Changing a setting on the phone"): each difference from the config in
 * force, whether it loosens or tightens, and when it takes effect. The owner
 * approves it here with their phone PIN or password, or the screen lock in
 * its place. From there it is
 * handled exactly like a change from the computer: tightening applies at
 * once; loosening waits out the delay, and in partner mode needs the partner
 * too.
 */
class ReviewActivity : QuitLockActivity() {
    private val words by lazy { ConfigWords(this) }
    private val approvals by lazy { Approvals(this) }
    private val tiles by lazy { AppTiles(this, size = 32, corner = 9) }
    private lateinit var column: LinearLayout

    private class Loaded(
        val draft: Json.Obj,
        val current: Config,
        val changes: List<ConfigChange>,
        /** The apps the changes name that are installed, by package. */
        val apps: Map<String, InstalledApp>,
        val enrolment: org.quitlock.core.Enrolment,
        val armed: Boolean,
        val counting: Boolean,
    ) {
        val tightening = changes.all { it.tightening }

        /** What the phone would refuse anyway: anything while a change waits, loosening while one counts down. */
        val refused = enrolment.waiting != null || (counting && armed && !tightening)
    }

    private var loaded: Loaded? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        column = screen(getString(R.string.config_review), back = true)
    }

    override fun onResume() {
        super.onResume()
        // Each time it is shown: what is in force may have changed meanwhile.
        load()
    }

    private fun load() {
        val draft = ConfigDraft.of(intent) ?: return finish()
        background({
            val enrolment = core.enforcer.store.load()
            val current = enrolment.config?.let(Config::parse)
            val proposed = Config.parse(draft)
            if (current == null || proposed == null) return@background null
            val changes = ConfigDiff.of(current, proposed)
            val named = changes.filter { it.setting in APP_LISTS }.map { it.value }.toSet()
            Loaded(
                draft, current, changes,
                core.enforcer.apps.describe(named, current).associateBy { it.packageName },
                enrolment, core.enforcer.lifecycle == Lifecycle.ARMED, core.engine.current() != null,
            )
        }) {
            // Sent, taken back or already in force: nothing is left to review.
            if (it == null || it.changes.isEmpty()) finish() else { loaded = it; build(it) }
        }
    }

    override fun busyChanged() {
        loaded?.let(::build)
    }

    private fun build(shown: Loaded) {
        // All but the title.
        column.removeViews(1, column.childCount - 1)
        val list = card(column)
        list.addView(sectionTitle(R.string.review_changes_title))
        for (change in shown.changes) list.addView(line(shown, change), LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(6) })

        outcome(shown)
        // The stricter part need not wait for the rest.
        if (shown.armed && !shown.refused && !shown.tightening && shown.changes.any { it.tightening }) {
            val hint = card(column)
            val only = shown.changes.filter { it.tightening }.singleOrNull()?.takeIf { it.setting == Setting.APP_BLOCKLIST && it.op == ConfigChange.Op.ADDED }
            hint.addView(sectionTitle(if (only == null) getString(R.string.review_part_now) else getString(R.string.review_block_now, name(shown, only.value))))
            hint.addView(text(getString(R.string.review_part_now_detail), 15f, R.color.ink_soft))
        }
        val kind = shown.enrolment.ownerSecret?.kind
        if (kind == null) notice(column, Tone.WAITING, R.drawable.ic_alert, getString(R.string.propose_needs_secret))

        // At the bottom of the screen, or of a longer list.
        column.addView(Space(this), LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
        button(column, R.string.propose_send, Style.HELD) { propose(shown) }.usable(!busy && kind != null && !shown.refused)
        if (kind != null) {
            column.addView(text(getString(Approvals.asks(shown.enrolment.ownerScreenLock)), 13f, R.color.ink_muted).apply {
                gravity = Gravity.CENTER
                setPadding(0, dp(10), 0, dp(4))
            })
        }
    }

    private fun name(shown: Loaded, packageName: String) = shown.apps[packageName]?.name ?: packageName

    /** One change: what it does, the exact entry under it, and whether it loosens or tightens. */
    private fun line(shown: Loaded, change: ConfigChange) = LinearLayout(this).apply {
        val tone = if (change.tightening) Tone.HELD else Tone.LOOSENING
        val app = change.setting in APP_LISTS
        val (title, detail) = words.line(change) { name(shown, it) }
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = dp(52)
        setPadding(dp(10), dp(10), dp(12), dp(10))
        background = rounded(tone.soft, 12)
        if (app) addView(tiles.tile().apply { show(change.value, name(shown, change.value)) }.view)
        else addView(icon(if (change.tightening) R.drawable.ic_lock else R.drawable.ic_unlock, tone.onSoft, 20).apply {
            (layoutParams as LinearLayout.LayoutParams).marginStart = dp(6)
        })
        addView(LinearLayout(this@ReviewActivity).apply {
            orientation = LinearLayout.VERTICAL
            addView(text(title, 15f, tone.onSoft).apply { typeface = Fonts.semibold(this@ReviewActivity) })
            if (detail.isNotEmpty()) addView(text(detail, 13f, tone.onSoft))
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = dp(10); marginEnd = dp(10) })
        addView(text(getString(if (change.tightening) R.string.review_tightens else R.string.review_loosens), 13f, tone.text).apply {
            typeface = Fonts.mono(this@ReviewActivity)
        })
    }

    /** When it takes effect, in large type, and what comes before that. */
    private fun outcome(shown: Loaded) {
        if (shown.enrolment.waiting != null) {
            notice(column, Tone.WAITING, R.drawable.ic_hourglass, getString(R.string.propose_blocked_waiting))
            return
        }
        if (shown.refused) {
            notice(column, Tone.WAITING, R.drawable.ic_hourglass, getString(R.string.propose_refused_counting))
            return
        }
        val hours = hours(shown.current.delayTier)
        val waits = shown.armed && !shown.tightening
        val island = card(column)
        island.addView(LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            addView(LinearLayout(this@ReviewActivity).apply {
                gravity = Gravity.CENTER
                background = rounded(if (waits) R.color.waiting else R.color.held, 14)
                addView(icon(if (waits) R.drawable.ic_hourglass else R.drawable.ic_check, if (waits) R.color.on_waiting else R.color.on_held))
            }, LinearLayout.LayoutParams(dp(48), dp(48)).apply { marginEnd = dp(14) })
            addView(display(if (waits) hours else getString(R.string.review_now), 28f), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        })
        val sentence = when {
            !shown.armed -> getString(R.string.waiting_unarmed)
            shown.tightening -> getString(R.string.propose_applies_now)
            shown.enrolment.hasPartner -> getString(R.string.propose_waits_partner, hours)
            else -> getString(R.string.propose_waits, hours)
        }
        island.addView(text(sentence, 16f, R.color.ink_soft).apply { setPadding(0, dp(12), 0, 0) })
    }

    // --- Sending ------------------------------------------------------------

    private fun propose(shown: Loaded) {
        val kind: SecretKind = shown.enrolment.ownerSecret?.kind ?: return
        approvals.prove(Role.OWNER, kind, getString(R.string.propose_change), shown.enrolment.ownerScreenLock) { proof ->
            background({ core.processor.proposeConfigOnPhone(shown.draft, proof) }, markBusy = true) { result ->
                when {
                    result is Approval.Done && result.result.code == ResultCode.OK -> {
                        core.upkeepSoon()
                        // Done: what is in force, waiting or counting down shows on the main screen.
                        Sheet(this).words(done(shown.enrolment, result.result)).closed {
                            startActivity(Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP))
                            finish()
                        }.run {
                            button(android.R.string.ok, Style.HELD)
                            show()
                        }
                    }
                    result == Approval.NotNeeded -> message(getString(R.string.waiting_no_changes))
                    else -> approvals.report(result)
                }
            }
        }
    }

    /** What became of a proposal; for one waiting for the partners, how they approve it. */
    private fun done(enrolment: org.quitlock.core.Enrolment, result: BundleResult): String = when {
        !result.waiting || Role.PARTNER !in result.needs -> describe(result)
        enrolment.partnerSecret != null -> getString(R.string.propose_done_partner_here)
        enrolment.partnerKeys.size > 1 -> getString(R.string.propose_done_partners_computer)
        else -> getString(R.string.propose_done_partner_computer)
    }

    companion object {
        /** The settings whose entries are apps' packages. */
        private val APP_LISTS = setOf(Setting.APP_BLOCKLIST, Setting.APP_ALLOWLIST, Setting.BROWSER_ALLOWLIST)

        fun of(context: Context, draft: Json.Obj): Intent = ConfigDraft.put(Intent(context, ReviewActivity::class.java), draft)
    }
}
