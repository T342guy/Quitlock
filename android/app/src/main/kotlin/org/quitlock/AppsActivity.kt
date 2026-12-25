package org.quitlock

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.BaseAdapter
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ListView
import dev.t342.tracemark.logger
import org.quitlock.core.AppChoices
import org.quitlock.core.Config
import org.quitlock.core.ConfigDiff
import org.quitlock.core.InstalledApp
import org.quitlock.core.Json
import org.quitlock.core.Lifecycle

/** The developer log (docs/src/dev/debugging.md): the screens share one name. */
private val trace = logger("Screens")

/**
 * Choose apps (docs/src/guide/phone-app.md, "Choosing apps"): block or allow
 * the apps on this phone by name, instead of typing package IDs into the
 * lists. A tick only edits the draft ([ConfigDraft]); nothing changes until
 * it is reviewed and approved. Opened by the config editor, which gets the
 * draft back, or on its own from Checks and apps.
 */
class AppsActivity : QuitLockActivity() {
    /** The config in force, and the edited copy. */
    private lateinit var current: Json.Obj
    private lateinit var draft: Json.Obj
    private var armed = false
    private var hours = ""

    private var apps = emptyList<InstalledApp>()
    private var shownApps = emptyList<InstalledApp>()
    private var allowing = false

    private val segments by lazy {
        Segments(this, listOf(getString(R.string.apps_block), getString(R.string.apps_allow))) {
            allowing = it == 1
            show()
            list.setSelection(0)
        }
    }
    private val search by lazy { EditText(this) }
    private val list by lazy { ListView(this) }
    private val nothing by lazy { text("", 15f, R.color.ink_soft).apply { setPadding(dp(20), dp(18), dp(20), dp(18)) } }
    private lateinit var bar: ReviewBar

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val middle = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        fun gap() = LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(8) }
        middle.addView(segments.view, gap())
        search.apply {
            asField()
            setHint(R.string.apps_search)
            isSingleLine = true
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(text: CharSequence?, start: Int, count: Int, after: Int) = Unit
                override fun onTextChanged(text: CharSequence?, start: Int, before: Int, count: Int) = Unit
                override fun afterTextChanged(text: Editable?) = show()
            })
        }
        middle.addView(search, gap())
        list.apply {
            divider = null
            // The rows take the taps, so a keyboard moves from row to row.
            itemsCanFocus = true
            setSelector(android.R.color.transparent)
            // Rows scroll through the space at both ends, and the bar keeps clear of their boxes.
            setPadding(dp(8), dp(8), dp(8), dp(8))
            clipToPadding = false
            scrollBarStyle = View.SCROLLBARS_OUTSIDE_OVERLAY
            adapter = rows
        }
        middle.addView(
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                background = rounded(R.color.island, 24)
                clipToOutline = true
                addView(nothing)
                addView(list, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
            },
            LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f),
        )
        bar = ReviewBar(this, framed(getString(R.string.apps_choose_title), middle)) { startActivity(ReviewActivity.of(this, draft)) }
        nothing.text = getString(R.string.apps_looking)
        allowing = savedInstanceState?.getBoolean(STATE_ALLOWING) ?: intent.getBooleanExtra(EXTRA_ALLOWING, false)
        segments.choose(if (allowing) 1 else 0)
        load(ConfigDraft.saved(savedInstanceState) ?: ConfigDraft.of(intent))
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean(STATE_ALLOWING, allowing)
        if (::draft.isInitialized) ConfigDraft.save(outState, draft)
    }

    private class Loaded(val config: Json.Obj, val lifecycle: Lifecycle, val parsed: Config, val apps: List<InstalledApp>)

    private fun load(handed: Json.Obj?) = background({
        val enforcer = core.enforcer
        val json = enforcer.store.load().config
        val parsed = json?.let(Config::parse)
        if (json == null || parsed == null) null
        else Loaded(json, enforcer.lifecycle, parsed, enforcer.apps.choosable(parsed).sortedWith(byName))
    }) { loaded ->
        if (loaded == null) {
            nothing.text = getString(R.string.settings_protection_none)
            return@background
        }
        current = loaded.config
        draft = handed ?: loaded.config
        armed = loaded.lifecycle == Lifecycle.ARMED
        hours = hours(loaded.parsed.delayTier)
        apps = loaded.apps
        show()
    }

    /** By name, as a person reads them; two of the same name keep a fixed order. */
    private val byName = compareBy<InstalledApp, String>(java.text.Collator.getInstance()) { it.name }.thenBy { it.packageName }

    private fun chosen(app: InstalledApp) =
        if (allowing) AppChoices.allows(draft, current, app.packageName) else AppChoices.blocks(draft, current, app.packageName)

    /** What runs can be blocked, and what does not can be allowed. */
    private fun offered(app: InstalledApp, allow: Boolean) = if (allow) app.why != null else app.why == null && app.blockable

    private fun show() {
        if (!::draft.isInitialized) return
        val wanted = search.text.toString().trim()
        shownApps = apps.filter { offered(it, allowing) }
            .filter { it.name.contains(wanted, ignoreCase = true) || it.packageName.contains(wanted, ignoreCase = true) }
        rows.notifyDataSetChanged()
        nothing.shown(shownApps.isEmpty())
        nothing.text = getString(
            when {
                wanted.isNotEmpty() -> R.string.apps_none_found
                allowing -> R.string.apps_none_to_allow
                else -> R.string.apps_none_to_block
            }
        )
        val blocked = apps.count { AppChoices.blocks(draft, current, it.packageName) }
        val allowed = apps.count { AppChoices.allows(draft, current, it.packageName) }
        segments.label(0, counted(R.string.apps_block, blocked))
        segments.label(1, counted(R.string.apps_allow, allowed))
        segments.choose(if (allowing) 1 else 0)
        val changes = ConfigDiff.of(Config.parse(current)!!, Config.parse(draft)!!)
        bar.show(
            changes.size,
            when {
                !armed -> getString(R.string.review_unarmed)
                changes.all { it.tightening } -> getString(R.string.review_at_once)
                else -> getString(R.string.review_waits, hours)
            },
        )
        setResult(RESULT_OK, ConfigDraft.put(Intent(), draft))
    }

    private fun counted(label: Int, count: Int) = getString(label) + if (count > 0) "  $count" else ""

    private fun tapped(app: InstalledApp) {
        val next = when {
            chosen(app) -> AppChoices.undo(draft, current, app.packageName)
            allowing -> AppChoices.allow(draft, app.packageName, app.needs)
            else -> AppChoices.block(AppChoices.undo(draft, current, app.packageName), app.packageName)
        }
        // The same check the phone makes on any config: a full list takes no more.
        if (Config.parse(next) == null) {
            trace.warn("an app could not be chosen: the config would not be valid", "then" to "the draft stays as it was")
            message(getString(R.string.config_bad_entry))
            return
        }
        // Not which one: it is the user's own choice until the phone acts on it.
        trace.debug("app choice changed", "allowing" to allowing)
        draft = next
        show()
    }

    /**
     * The line under an app's name: where it came from, and why it does not
     * run. Two apps can have the same name, and one may only pretend to be
     * the other, so those also show the package that tells them apart.
     */
    private fun line(app: InstalledApp): String = listOfNotNull(
        app.source,
        app.why?.let(::why),
        app.packageName.takeIf { app.title != null && apps.count { other -> other.name == app.name } > 1 },
    ).joinToString(" · ")

    private val tiles by lazy { AppTiles(this, size = 40, corner = 11) }

    private val rows = object : BaseAdapter() {
        override fun getCount() = shownApps.size
        override fun getItem(position: Int) = shownApps[position]
        override fun getItemId(position: Int) = position.toLong()
        override fun getView(position: Int, old: View?, parent: ViewGroup): View {
            val row = old?.tag as? AppRow ?: AppRow(this@AppsActivity, tiles, ::tapped)
            val app = shownApps[position]
            row.show(app, line(app), chosen(app))
            return row.view
        }
    }

    companion object {
        private const val STATE_ALLOWING = "quitlock.allowing"
        private const val EXTRA_ALLOWING = "allowing"

        /** Choose apps with the changes in [draft] so far, or from the config in force; [allowing] opens it on Allow. */
        fun of(context: Context, draft: Json.Obj? = null, allowing: Boolean = false): Intent =
            Intent(context, AppsActivity::class.java).putExtra(EXTRA_ALLOWING, allowing).also { if (draft != null) ConfigDraft.put(it, draft) }
    }
}
