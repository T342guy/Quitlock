package org.quitlock

import android.widget.LinearLayout
import org.quitlock.core.Json
import org.quitlock.core.Lifecycle

/**
 * Dev builds: the developer section at the end of Settings' App tab
 * (docs/src/dev/building.md, "Tester mode"): the tools screen, tester mode,
 * and disarming or removing at once. These are here in either mode: in tester
 * mode the Leave screen works as in a release. Tester mode can be switched
 * while armed; adb follows at once. [reload] reads the phone again.
 */
internal class DevSettings(private val host: QuitLockActivity, column: LinearLayout, private val reload: () -> Unit) {
    private val card = host.card(column)
    private val core get() = host.core

    fun show(lifecycle: Lifecycle): Unit = with(host) {
        val tools = DevTools.hook ?: return
        val hook = DevRemoval.hook ?: return
        card.removeAllViews()
        card.addView(sectionTitle(R.string.dev_tools))
        card.addView(text(getString(R.string.dev_tools_detail), 13f, R.color.ink_muted).apply { setPadding(0, dp(6), 0, 0) })
        button(card, R.string.dev_tools_open, QuitLockActivity.Style.LOOSENING) { tools.open(host) }

        val tester = TesterMode.on(host)
        card.addView(factRow(getString(R.string.dev_tester_mode), getString(if (tester) R.string.on else R.string.off)).apply { setPadding(0, dp(14), 0, dp(4)) })
        card.addView(text(getString(if (tester) R.string.dev_tester_mode_on_detail else R.string.dev_tester_mode_off_detail), 13f, R.color.ink_muted))
        button(card, if (tester) R.string.dev_tester_mode_turn_off else R.string.dev_tester_mode_turn_on, QuitLockActivity.Style.RAISED) {
            switchTesterMode(!tester)
        }

        if (lifecycle == Lifecycle.ARMED) {
            button(card, R.string.dev_disarm_now, QuitLockActivity.Style.LOOSENING) {
                confirm(R.string.dev_disarm_title, R.string.dev_disarm_message, R.string.dev_disarm_now) {
                    work({ hook.disarmNow(host) }) { message(getString(R.string.dev_disarm_done)) }
                }
            }
        }
        if (lifecycle != Lifecycle.NOT_OWNER) {
            button(card, R.string.dev_remove_now, QuitLockActivity.Style.LOOSENING) {
                confirm(R.string.remove_title, R.string.dev_remove_message, R.string.button_remove) {
                    work({ if (core.enforcer.lifecycle == Lifecycle.ARMED) hook.removeNow(host) else core.teardown() }) {
                        offerUninstall()
                        finish()
                    }
                }
            }
        }
    }

    /**
     * Switch tester mode, and bring adb and browsers in line at once if armed.
     * Turning it off closes an open debugging window first, while adb is
     * still managed, so the window's own close does not lock adb again.
     */
    private fun switchTesterMode(on: Boolean) {
        host.background({
            if (!on) DebugWindow.peek()?.close()
            TesterMode.set(host, on)
            core.enforcer.testerModeChanged()
            Events.get(host).record("tester_mode", mapOf("step" to Json.Str(if (on) "on" else "off")))
        }, markBusy = true) { reload() }
    }

    private fun confirm(title: Int, message: Int, action: Int, then: () -> Unit) =
        host.question(host.getString(title), host.getString(message), action, QuitLockActivity.Style.LOOSENING, onAction = then)

    /** Run a disarm or removal on the worker, then [done] or say why it failed. */
    private fun work(action: () -> Enforcer.Result, done: () -> Unit) {
        host.background({
            try {
                action()
            } catch (e: RuntimeException) {
                Enforcer.Result.Failed(Enforcer.Reason.UNEXPECTED, e.message ?: e.toString())
            }
        }, markBusy = true) { result ->
            when (result) {
                Enforcer.Result.Ok -> done()
                is Enforcer.Result.Failed -> host.message(host.getString(R.string.remove_failed, host.describe(result)))
            }
            reload()
        }
    }
}
