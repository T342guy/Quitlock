package dev.t342.quitlock

import android.graphics.Typeface
import android.os.Bundle
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import dev.t342.quitlock.core.Json
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** The phone's history of changes, newest first. */
class HistoryActivity : QuitLockActivity() {
    private val words by lazy { EventWords(this) }
    private lateinit var list: LinearLayout

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val column = screen(getString(R.string.section_history), back = true)
        val card = card(column)
        list = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        card.addView(list)
        column.addView(text(getString(R.string.history_more), 12f, R.color.text_muted).apply { setPadding(dp(4), dp(4), dp(4), 0) })
    }

    override fun onResume() {
        super.onResume()
        val rows = prefs.historyRows
        background({ Events.get(this).latest(rows) }, after = ::show)
    }

    private fun show(entries: List<Json.Obj>) {
        list.removeAllViews()
        if (entries.isEmpty()) {
            list.addView(text(getString(R.string.history_empty), 14f, R.color.text_muted))
            return
        }
        val dayFormat = java.text.DateFormat.getDateInstance(java.text.DateFormat.SHORT)
        val clockFormat = if (prefs.clock24) SimpleDateFormat("HH:mm", Locale.getDefault()) else android.text.format.DateFormat.getTimeFormat(this)
        val today = dayFormat.format(Date())
        for (entry in entries.asReversed()) {
            val time = Date((entry["t"] as? Json.Num)?.value ?: 0)
            val day = dayFormat.format(time)
            val clock = clockFormat.format(time)
            val row = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                setPadding(0, dp(5), 0, dp(5))
            }
            row.addView(
                text(if (day == today) clock else "$day\n$clock", 12f, R.color.text_muted).apply { typeface = Typeface.MONOSPACE },
                LinearLayout.LayoutParams(dp(78), WRAP_CONTENT),
            )
            row.addView(text(words.describe(entry), 14f, R.color.text), LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            list.addView(row)
        }
    }
}
