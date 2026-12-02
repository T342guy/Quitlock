package dev.t342.quitlock

import android.os.Bundle

/** Who can approve changes, and their phone PINs or passwords (docs/src/guide/phone-app.md). */
class PeopleActivity : QuitLockActivity() {
    private lateinit var people: PeopleViews

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val column = screen(getString(R.string.section_people), back = true)
        people = PeopleViews(this, column, withWaiting = false, withPeople = true)
    }

    private val refresh = object : Runnable {
        override fun run() {
            load()
            main.postDelayed(this, REFRESH_MS)
        }
    }

    private fun load() {
        background({
            people.load()
            core.enforcer.lifecycle
        }) { lifecycle -> people.render(lifecycle, busy) }
    }

    override fun afterWork() {
        if (!busy) people.render(core.enforcer.lifecycle, busy)
    }

    override fun onResume() {
        super.onResume()
        refresh.run()
    }

    override fun onPause() {
        main.removeCallbacks(refresh)
        super.onPause()
    }

    private companion object {
        const val REFRESH_MS = 3000L
    }
}
