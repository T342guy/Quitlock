package org.quitlock

import android.content.Intent
import android.os.Bundle
import org.quitlock.core.CanonicalJson
import org.quitlock.core.Json

/**
 * The edited copy of the config, handed from screen to screen: the editor,
 * Choose apps and the review. It is only ever a proposal. The phone checks
 * it like any other config when it is sent, so nothing rests on what a
 * screen was handed.
 */
internal object ConfigDraft {
    private const val KEY = "quitlock.config_draft"

    fun put(intent: Intent, draft: Json.Obj): Intent = intent.putExtra(KEY, encode(draft))

    fun of(intent: Intent?): Json.Obj? = decode(intent?.getStringExtra(KEY))

    /** So that edits survive Android rebuilding the screen. */
    fun save(state: Bundle, draft: Json.Obj) = state.putString(KEY, encode(draft))

    fun saved(state: Bundle?): Json.Obj? = decode(state?.getString(KEY))

    private fun encode(draft: Json.Obj) = String(CanonicalJson.encode(draft), Charsets.UTF_8)

    private fun decode(text: String?): Json.Obj? = text?.let { CanonicalJson.parse(it.toByteArray(Charsets.UTF_8)) as? Json.Obj }
}
