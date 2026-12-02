package dev.t342.quitlock

import android.app.AlertDialog
import android.os.Bundle
import android.widget.Button
import android.widget.TextView
import dev.t342.quitlock.core.Lifecycle
import dev.t342.quitlock.core.RePair

/**
 * Leaving QuitLock, and getting back in after losing a key
 * (docs/src/guide/leaving.md): request an exit, pair a new key, or, while
 * nothing is enforced, remove it at once.
 */
class LeaveActivity : QuitLockActivity() {
    private val enforcer get() = core.enforcer
    private lateinit var people: PeopleViews
    private lateinit var hint: TextView
    private lateinit var rePairButton: Button
    private lateinit var removeButton: Button

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val column = screen(getString(R.string.section_leave), back = true)
        // For Request exit, which needs the phone secrets; its cards stay hidden.
        people = PeopleViews(this, column, withWaiting = false, withPeople = false)
        val card = card(column)
        hint = text("", 14f, R.color.text_muted)
        card.addView(hint)
        people.requestExitButton = button(card, R.string.request_exit, Style.SECONDARY) { people.requestExit() }
        rePairButton = button(card, R.string.button_re_pair, Style.SECONDARY, ::confirmRePair)
        removeButton = button(card, R.string.button_remove, Style.DANGER, ::confirmRemove)
    }

    override fun onResume() {
        super.onResume()
        load()
    }

    override fun afterWork() = load()

    private fun load() {
        background({
            people.load()
            enforcer.lifecycle to enforcer.store.load()
        }) { (lifecycle, enrolment) ->
            val armed = lifecycle == Lifecycle.ARMED
            hint.setText(
                when {
                    !armed -> R.string.leave_unarmed
                    enrolment.hasPartner -> R.string.leaving_hint_partner
                    else -> R.string.leaving_hint
                }
            )
            people.render(lifecycle, busy)
            rePairButton.shown(enrolment.ownerKeys.isNotEmpty() && !enrolment.awaitingReEnrolment)
            rePairButton.usable(!busy)
            // Remove now: when UNARMED in every build; when ARMED only if this
            // build has the dev hook, which a release build does not.
            removeButton.shown(lifecycle == Lifecycle.UNARMED || (armed && DevRemoval.hook != null))
            removeButton.usable(!busy)
        }
    }

    /**
     * Pair a new key. In solo mode this is immediate; in partner mode it
     * waits, so the partner cannot be dropped at once.
     */
    private fun confirmRePair() {
        background({ enforcer.store.load().hasPartner && enforcer.lifecycle == Lifecycle.ARMED }) { partner ->
            val message = if (partner) getString(R.string.re_pair_message_partner, duration(core.partnerRePairDelayMs))
            else getString(R.string.re_pair_message)
            AlertDialog.Builder(this)
                .setTitle(R.string.re_pair_title)
                .setMessage(message)
                .setPositiveButton(R.string.button_re_pair) { _, _ ->
                    background({ core.processor.requestRePair() }, markBusy = true) { result ->
                        if (result == RePair.Busy) message(getString(R.string.why_pending)) else finish()
                    }
                }
                .setNegativeButton(R.string.cancel, null)
                .show()
        }
    }

    private fun confirmRemove() {
        AlertDialog.Builder(this)
            .setTitle(R.string.remove_title)
            .setMessage(R.string.remove_message)
            .setPositiveButton(R.string.button_remove) { _, _ ->
                background({
                    try {
                        val hook = DevRemoval.hook
                        if (enforcer.lifecycle == Lifecycle.ARMED && hook != null) hook.removeNow(this) else core.teardown()
                    } catch (e: RuntimeException) {
                        Enforcer.Result.Failed(Enforcer.Reason.UNEXPECTED, e.message ?: e.toString())
                    }
                }, markBusy = true) { result ->
                    when (result) {
                        Enforcer.Result.Ok -> {
                            offerUninstall()
                            finish()
                        }
                        is Enforcer.Result.Failed -> message(getString(R.string.remove_failed, describe(result)))
                    }
                }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }
}
