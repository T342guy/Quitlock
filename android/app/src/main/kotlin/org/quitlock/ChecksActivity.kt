package org.quitlock

import android.os.Bundle
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import org.quitlock.core.AppChoices
import org.quitlock.core.AppRules
import org.quitlock.core.Browsers
import org.quitlock.core.Config
import org.quitlock.core.InstalledApp
import org.quitlock.core.Json
import org.quitlock.core.Lifecycle

/** What the self-check found, and the apps QuitLock has suspended, each with a way to allow it. */
class ChecksActivity : QuitLockActivity() {
    private lateinit var checks: LinearLayout
    private lateinit var apps: LinearLayout
    private val tiles by lazy { AppTiles(this, size = 40, corner = 11) }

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
            val config = enforcer.store.load().config
            val parsed = config?.let(Config::parse) ?: Config.DEFAULT
            val suspended = enforcer.apps.describe(enforcer.apps.suspendedApps().keys, parsed).sortedBy { it.name.lowercase() }
            Found(problems, suspended, config)
        }, markBusy = true, after = ::show)
    }

    private class Found(val problems: List<String>, val suspended: List<InstalledApp>, val config: Json.Obj?)

    private fun show(found: Found) {
        checks.removeAllViews()
        checks.addView(sectionTitle(R.string.checks_title))
        if (found.problems.isEmpty()) {
            checks.addView(iconLine(R.drawable.ic_check, getString(R.string.check_ok), R.color.held_text))
        } else {
            for (problem in found.problems) {
                checks.addView(iconLine(R.drawable.ic_alert, problem, R.color.loosening_text))
            }
        }
        // The one problem that can be fixed from here.
        if (core.enforcer.lifecycle == Lifecycle.ARMED && !Battery.exempt(this)) {
            button(checks, R.string.battery_allow, Style.RAISED) {
                startForResult(Battery.request(this)) { _, _ -> recreate() }
            }
        }

        apps.removeAllViews()
        apps.addView(sectionTitle(R.string.apps_suspended_title))
        if (found.suspended.isEmpty()) {
            apps.addView(text(getString(R.string.apps_none_suspended), 15f, R.color.ink_soft).apply { setPadding(0, dp(6), 0, 0) })
        }
        for (app in found.suspended) apps.addView(row(app, found.config))
        if (found.config == null) return
        if (found.suspended.isNotEmpty()) {
            apps.addView(text(getString(R.string.apps_suspended), 13f, R.color.ink_muted).apply { setPadding(0, dp(12), 0, 0) })
        }
        button(apps, R.string.apps_choose, Style.RAISED) { startActivity(AppsActivity.of(this, allowing = found.suspended.isNotEmpty())) }
    }

    /** A suspended app: what it is, why it does not run, and the way to allow it. */
    private fun row(app: InstalledApp, config: Json.Obj?) = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(0, dp(12), 0, 0)
        addView(tiles.tile().apply { show(app.packageName, app.name) }.view)
        // A well-known unsupported browser says why it cannot be configured.
        val known = Browsers.of(app.packageName)?.takeIf { app.why == AppRules.Reason.BROWSER && it.why != null }
        val why = if (known != null) getString(R.string.why_app_browser_known, known.name, known.why) else app.why?.let(::why).orEmpty()
        addView(LinearLayout(this@ChecksActivity).apply {
            orientation = LinearLayout.VERTICAL
            addView(text(app.name, 16f, R.color.ink).apply { typeface = Fonts.semibold(this@ChecksActivity) })
            addView(text(why, 13f, R.color.ink_muted))
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = dp(12); marginEnd = dp(12) })
        if (config == null) return@apply
        button(this, R.string.apps_allow, Style.RAISED) {
            startActivity(ReviewActivity.of(this@ChecksActivity, AppChoices.allow(config, app.packageName, app.needs)))
        }.apply {
            contentDescription = getString(R.string.allow_app, app.name)
            minHeight = dp(48)
            setPadding(dp(16), 0, dp(16), 0)
            layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT)
        }
    }
}
