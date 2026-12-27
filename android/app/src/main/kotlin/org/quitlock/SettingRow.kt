package org.quitlock

import android.os.Build
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import android.widget.Switch

/** An island of [SettingRow]s, which bring their own space around their words; [title] only where the rows need one. */
internal fun QuitLockActivity.settingsIsland(parent: LinearLayout, title: Int? = null): LinearLayout = navCard(parent).apply {
    if (title != null) addView(sectionTitle(title).apply { setPadding(dp(12), dp(12), dp(12), dp(2)) })
}

/**
 * One line of Settings (docs/src/guide/phone-app.md, "Settings"): what it is,
 * how it is set or a few words under that, and at the end a switch, or a
 * chevron where something opens. The whole row is what a finger and TalkBack
 * find. A switch shows [on] and never moves by itself: a tap may first have
 * to ask something.
 */
internal class SettingRow(
    private val host: QuitLockActivity,
    parent: LinearLayout,
    title: Int,
    end: End = End.CHEVRON,
    beta: Boolean = false,
    onTap: () -> Unit,
) {
    enum class End { CHEVRON, SWITCH, NOTHING }

    private val name = host.getString(title)
    private val under = host.text("", 14f, R.color.ink_muted)
    private val changedTag = host.pill(host.getString(R.string.setting_changed), Tone.WAITING)

    @Suppress("UseSwitchCompatOrMaterialCode") // The platform switch: the app uses no UI library.
    private val switch = if (end != End.SWITCH) null else Switch(host).apply {
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        isClickable = false
        isFocusable = false
    }

    val view = LinearLayout(host).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        minimumHeight = host.dp(56)
        setPadding(host.dp(12), host.dp(8), host.dp(8), host.dp(8))
        with(host) { tappable(14, onClick = onTap) }
        addView(LinearLayout(host).apply {
            orientation = LinearLayout.VERTICAL
            addView(host.text(name, 16f, R.color.ink).apply { typeface = Fonts.semibold(host) })
            addView(under)
        }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
        fun atTheEnd(view: View) = addView(view, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = host.dp(8) })
        atTheEnd(changedTag)
        if (beta) atTheEnd(host.betaTag())
        switch?.let(::atTheEnd)
        if (end == End.CHEVRON) addView(host.icon(R.drawable.ic_chevron, R.color.ink_muted, 20).apply {
            (layoutParams as LinearLayout.LayoutParams).marginStart = host.dp(8)
        })
        parent.addView(this, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    }

    /** How it is set, or a few words about it; empty for the title alone. */
    var detail: String = ""
        set(value) {
            field = value
            under.text = value
            with(host) { under.shown(value.isNotEmpty()) }
            describe()
        }

    var on: Boolean = false
        set(value) {
            field = value
            switch?.isChecked = value
            describe()
        }

    /** Edited, and not sent yet. */
    var changed: Boolean = false
        set(value) {
            field = value
            with(host) { changedTag.shown(value) }
        }

    var shown: Boolean = true
        set(value) {
            field = value
            with(host) { view.shown(value) }
        }

    init {
        detail = ""
        on = false
        changed = false
    }

    /** TalkBack says how a switch stands: as the row's state where there is one (API 30), or else after its words. */
    private fun describe() {
        if (switch == null) return
        val state = host.getString(if (on) R.string.on else R.string.off)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) view.stateDescription = state
        else view.contentDescription = listOf(name, state, detail).filter(String::isNotEmpty).joinToString(", ")
    }
}

/** A row that opens [options] to choose one from, and shows the one [chosen]. */
internal fun QuitLockActivity.choiceRow(parent: LinearLayout, title: Int, options: List<String>, chosen: Int, onChosen: (Int) -> Unit) {
    var current = chosen.coerceAtLeast(0)
    lateinit var row: SettingRow
    row = SettingRow(this, parent, title) {
        Sheet(this, getString(title)).choices(options, current) { which ->
            if (which == current) return@choices
            current = which
            row.detail = options[which]
            onChosen(which)
        }.show()
    }
    row.detail = options[current]
}

/** A switch that takes effect as it is tapped, for a setting that asks nothing. */
internal fun QuitLockActivity.switchRow(parent: LinearLayout, title: Int, detail: Int?, on: Boolean, onChange: (Boolean) -> Unit) {
    lateinit var row: SettingRow
    row = SettingRow(this, parent, title, SettingRow.End.SWITCH) {
        row.on = !row.on
        onChange(row.on)
    }
    row.detail = detail?.let(::getString).orEmpty()
    row.on = on
}
