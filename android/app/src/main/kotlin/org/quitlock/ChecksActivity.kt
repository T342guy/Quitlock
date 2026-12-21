package org.quitlock

import android.os.Bundle
import android.widget.LinearLayout
import org.quitlock.core.AppRules
import org.quitlock.core.Browsers
import org.quitlock.core.Lifecycle

/** What the self-check found, and the apps QuitLock has suspended, each with a way to allow it. */
class ChecksActivity : QuitLockActivity() {
    private lateinit var checks: LinearLayout
    private lateinit var apps: LinearLayout

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val column = screen(getString(R.string.section_checks), back = true)
        checks = card(column)
        apps = card(column)
    }

    override fun onResume() {
        super.onResume()
        background({
            val enforcer = core.enforcer
            // Check and repair now, while someone is looking.
            val problems = if (enforcer.lifecycle == Lifecycle.ARMED) enforcer.selfCheck() else emptyList()
            problems to enforcer.apps.suspendedApps()
        }, markBusy = true) { (problems, suspended) -> show(problems, suspended) }
    }

    private fun show(problems: List<String>, suspended: Map<String, AppRules.Reason>) {
        checks.removeAllViews()
        checks.addView(sectionTitle(R.string.checks_title))
        if (problems.isEmpty()) {
            checks.addView(iconLine(R.drawable.ic_checks, getString(R.string.check_ok), R.color.armed))
        } else {
            for (problem in problems) {
                checks.addView(iconLine(R.drawable.ic_alert, problem, R.color.danger))
            }
        }
        // The one problem that can be fixed from here.
        if (core.enforcer.lifecycle == Lifecycle.ARMED && !Battery.exempt(this)) {
            button(checks, R.string.battery_allow, Style.SECONDARY) {
                startForResult(Battery.request(this)) { _, _ -> recreate() }
            }
        }

        apps.removeAllViews()
        apps.addView(sectionTitle(R.string.apps_suspended_title))
        if (suspended.isEmpty()) {
            apps.addView(text(getString(R.string.apps_none_suspended), 14f, R.color.text_muted).apply { setPadding(0, dp(6), 0, 0) })
            return
        }
        for ((name, why) in suspended.entries.sortedBy { it.key }) {
            apps.addView(text(name, 14f, R.color.text, bold = true).apply { setPadding(0, dp(10), 0, 0); setTextIsSelectable(true) })
            // A well-known unsupported browser says why it cannot be configured.
            val known = Browsers.of(name)?.takeIf { why == AppRules.Reason.BROWSER && it.why != null }
            apps.addView(
                text(
                    if (known != null) getString(R.string.why_app_browser_known, known.name, known.why) else getString(
                        when (why) {
                            AppRules.Reason.BLOCKLIST -> R.string.why_app_blocklist
                            AppRules.Reason.STANDARD_BLOCKLIST -> R.string.why_app_standard
                            AppRules.Reason.BROWSER -> R.string.why_app_browser
                            AppRules.Reason.UNTRUSTED_SOURCE -> R.string.why_app_source
                            AppRules.Reason.NEEDS_APPROVAL -> R.string.why_app_approval
                        }
                    ),
                    13f,
                    R.color.text_muted,
                )
            )
            // A blocked app is allowed by taking it off the blocklist, in the config editor.
            if (why != AppRules.Reason.BLOCKLIST) {
                button(apps, getString(R.string.allow_app, name), Style.SECONDARY) {
                    startActivity(ConfigActivity.allowApp(this, name, browser = why == AppRules.Reason.BROWSER))
                }
            }
        }
        apps.addView(text(getString(R.string.apps_suspended), 13f, R.color.text_muted).apply { setPadding(0, dp(10), 0, 0) })
    }
}
