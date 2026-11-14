package org.quitlock.app

import android.app.Activity
import android.os.Bundle
import android.widget.TextView

/** Status screen. Until milestone 1 it can only report that nothing is set up. */
class MainActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val status = TextView(this)
        status.setText(R.string.status_not_owner)
        val pad = (16 * resources.displayMetrics.density).toInt()
        status.setPadding(pad, pad, pad, pad)
        setContentView(status)
    }
}
