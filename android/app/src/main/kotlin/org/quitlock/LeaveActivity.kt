package org.quitlock

import android.app.AlertDialog
import android.os.Bundle
import android.text.InputType
import android.widget.Button
import android.widget.EditText
import android.widget.TextView
import org.quitlock.core.Enrolment
import org.quitlock.core.Lifecycle
import org.quitlock.core.RePair

/**
 * Leaving QuitLock, and getting back in after losing a key
 * (docs/src/guide/leaving.md): request an exit, pair a new key, or, while
 * nothing is enforced, remove it at once. A tester build also offers its
 * override code here (TesterOverride).
 */
class LeaveActivity : QuitLockActivity() {
    private val enforcer get() = core.enforcer
    private lateinit var people: PeopleViews
    private lateinit var hint: TextView
    private lateinit var deviceIdText: TextView
    private lateinit var rePairButton: Button
    private lateinit var removeButton: Button
    private lateinit var testerButton: Button

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val column = screen(getString(R.string.section_leave), back = true)
        // For Request exit, which needs the phone secrets; its cards stay hidden.
        people = PeopleViews(this, column, withWaiting = false, withPeople = false)
        val card = card(column)
        hint = text("", 14f, R.color.text_muted)
        card.addView(hint)
        // For a file made without a connection: the computer needs this phone's ID.
        deviceIdText = text("", 14f, R.color.text_muted).apply { setTextIsSelectable(true) }
        card.addView(deviceIdText)
        people.requestExitButton = button(card, R.string.request_exit, Style.SECONDARY) { people.requestExit() }
        rePairButton = button(card, R.string.button_re_pair, Style.SECONDARY, ::confirmRePair)
        removeButton = button(card, R.string.button_remove, Style.DANGER, ::confirmRemove)
        testerButton = button(card, R.string.tester_override, Style.DANGER, ::askTesterCode)
    }

    override fun onResume() {
        super.onResume()
        load()
    }

    /**
     * Read again when work that may have changed something ends. Not from
     * [afterWork]: that runs after [load] itself, which would then read
     * again without end.
     */
    override fun busyChanged() {
        shown?.let { (lifecycle, enrolment) -> render(lifecycle, enrolment) }
        if (!busy) load()
    }

    private var shown: Pair<Lifecycle, Enrolment>? = null

    private fun load() {
        background({
            people.load()
            enforcer.lifecycle to enforcer.store.load()
        }) { state ->
            shown = state
            render(state.first, state.second)
        }
    }

    private fun render(lifecycle: Lifecycle, enrolment: Enrolment) {
        val armed = lifecycle == Lifecycle.ARMED
        hint.setText(
            when {
                !armed -> R.string.leave_unarmed
                enrolment.damaged -> R.string.state_damaged
                enrolment.hasPartner -> R.string.leaving_hint_partner
                else -> R.string.leaving_hint
            }
        )
        people.render(lifecycle, busy)
        // Damaged storage can lose every owner key; pairing a new one is then the way back.
        rePairButton.shown(
            lifecycle != Lifecycle.NOT_OWNER && !enrolment.awaitingReEnrolment &&
                (enrolment.ownerKeys.isNotEmpty() || enrolment.damaged)
        )
        val deviceId = enrolment.deviceId?.toHex()
        // For a bundle written without a connection (--to-file --device-id), or a re-pair from a file.
        deviceIdText.shown(deviceId != null && lifecycle != Lifecycle.NOT_OWNER)
        if (deviceId != null) deviceIdText.text = getString(R.string.rescue_device_id, deviceId)
        rePairButton.usable(!busy)
        // Remove now: when UNARMED in every build; when ARMED only if this
        // build has the dev hook, which a release build does not.
        removeButton.shown(lifecycle == Lifecycle.UNARMED || (armed && DevRemoval.hook != null))
        removeButton.usable(!busy)
        // Not armed, Remove now does the same without a code.
        testerButton.shown(armed && TesterOverride.hook != null)
        testerButton.usable(!busy)
    }

    /**
     * Pair a new key. In solo mode this is immediate; armed with a partner
     * (or damaged state) it waits, so a partner cannot be dropped at once.
     */
    private fun confirmRePair() {
        background({ core.processor.rePairWaitMs() }) { wait ->
            val message = if (wait != null) getString(R.string.re_pair_message_partner, duration(wait))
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
                remove {
                    val hook = DevRemoval.hook
                    if (enforcer.lifecycle == Lifecycle.ARMED && hook != null) hook.removeNow(this) else core.teardown()
                }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    /** Tester builds: remove at once with the code made when the APK was built. */
    private fun askTesterCode() {
        val hook = TesterOverride.hook ?: return
        val field = EditText(this).apply {
            hint = getString(R.string.tester_override_hint)
            // Visible-password input: no suggestions, and the keyboard learns nothing.
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
            isSingleLine = true
        }
        AlertDialog.Builder(this)
            .setTitle(R.string.tester_override)
            .setMessage(R.string.tester_override_message)
            .setView(field)
            .setPositiveButton(R.string.button_remove) { _, _ ->
                val typed = field.text.toString()
                remove { hook.removeNow(this, typed) }
            }
            .setNegativeButton(R.string.cancel, null)
            .show()
    }

    /** Run a removal on the worker; null from [work] means the tester code was wrong. */
    private fun remove(work: () -> Enforcer.Result?) {
        background({
            try {
                work()
            } catch (e: RuntimeException) {
                Enforcer.Result.Failed(Enforcer.Reason.UNEXPECTED, e.message ?: e.toString())
            }
        }, markBusy = true) { result ->
            when (result) {
                null -> message(getString(R.string.tester_override_wrong))
                Enforcer.Result.Ok -> {
                    offerUninstall()
                    finish()
                }
                is Enforcer.Result.Failed -> message(getString(R.string.remove_failed, describe(result)))
            }
        }
    }
}
