package org.quitlock

import android.os.Bundle
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import android.widget.ScrollView
import org.quitlock.circle.protocol.LinkState
import org.quitlock.core.Config
import org.quitlock.core.Enrolment
import org.quitlock.core.Lifecycle

/** What Settings shows about the phone, read on the worker. */
internal class SettingsSnapshot(
    val lifecycle: Lifecycle,
    val enrolment: Enrolment,
    /** A change is counting down. */
    val counting: Boolean,
    /** The names of the apps on the config's lists, by package. */
    val names: Map<String, String>,
    /** The group the phone is in or asked to join, or null. */
    val group: LinkState?,
    /** Computers set up for it may connect over Wi-Fi. */
    val wifi: Boolean,
) {
    /** The enrolled config; null until one has arrived. Never the defaults. */
    val config: Config? = enrolment.config?.let(Config::parse)

    /** Set up from a computer, so there are settings and an owner. */
    val ready = lifecycle != Lifecycle.NOT_OWNER && config != null && enrolment.deviceId != null
}

/**
 * Settings (docs/src/guide/phone-app.md, "Settings"), in three tabs: the app
 * itself ([AppSettings]), the protection in force and changing it
 * ([ProtectionSettings]), and what QuitLock can do besides
 * ([ExtrasSettings]). Nothing here weakens protection by itself: a change to
 * it goes through the same rules as one from the computer.
 */
class SettingsActivity : QuitLockActivity() {
    private enum class Tab(val title: Int) {
        APP(R.string.settings_tab_app),
        PROTECTION(R.string.settings_tab_protection),
        EXTRAS(R.string.settings_tab_extras),
    }

    private var tab = Tab.APP
    private lateinit var tabs: Segments
    private lateinit var scroll: ScrollView
    private lateinit var columns: List<LinearLayout>
    private lateinit var app: AppSettings
    private lateinit var protection: ProtectionSettings
    private lateinit var extras: ExtrasSettings

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        tabs = Segments(this, Tab.entries.map { getString(it.title) }) { open(Tab.entries[it]) }
        columns = Tab.entries.map { LinearLayout(this).apply { orientation = LinearLayout.VERTICAL } }
        scroll = ScrollView(this).apply {
            addView(LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                columns.forEach { addView(it, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)) }
            })
        }
        val middle = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            addView(tabs.view, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) })
            addView(scroll, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
        }
        val bar = framed(getString(R.string.settings_title), middle)
        app = AppSettings(this, columns[Tab.APP.ordinal], ::load)
        protection = ProtectionSettings(this, columns[Tab.PROTECTION.ordinal], bar, ConfigDraft.saved(savedInstanceState))
        extras = ExtrasSettings(this, columns[Tab.EXTRAS.ordinal], ::load)
        open(Tab.entries.getOrElse(savedInstanceState?.getInt(STATE_TAB) ?: 0) { Tab.APP })
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putInt(STATE_TAB, tab.ordinal)
        protection.draft?.let { ConfigDraft.save(outState, it) }
    }

    private fun open(chosen: Tab) {
        tab = chosen
        tabs.choose(chosen.ordinal)
        columns.forEachIndexed { place, column -> column.shown(place == chosen.ordinal) }
        scroll.scrollTo(0, 0)
        protection.showBar(chosen == Tab.PROTECTION)
    }

    override fun onResume() {
        super.onResume()
        // What it shows can change while this screen is closed.
        load()
    }

    /** Android's answer about the local network, which turning Wi-Fi on may have asked for. */
    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        Links.get(this).wifi.lookSoon()
    }

    private fun load() {
        val draft = protection.draft
        background({
            // Never shown as on after the lock it was turned on with has gone.
            ScreenLock.on(core)
            val enrolment = core.enforcer.store.load()
            SettingsSnapshot(
                core.enforcer.lifecycle, enrolment, core.engine.current() != null,
                ProtectionSettings.names(core, enrolment.config, draft), Circle.get(this).state, Links.get(this).wifiOn,
            )
        }) {
            app.show(it)
            protection.show(it)
            extras.show(it)
        }
    }

    private companion object {
        const val STATE_TAB = "quitlock.settings_tab"
    }
}
