package org.quitlock

import android.os.Bundle

/**
 * Who can approve changes, and their phone PINs or passwords (docs/src/guide/phone-app.md).
 * Opened with [EXTRA_ADD_PARTNER] from the main screen's Add a partner, it
 * offers the ways to add one as soon as it has read the phone. The change
 * waiting for approval shows here too, so a partner key that arrives while
 * the owner is here is confirmed without going back.
 */
class PeopleActivity : QuitLockActivity() {
    private lateinit var people: PeopleViews
    private var addPartnerFirst = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val column = screen(getString(R.string.section_people), back = true)
        people = PeopleViews(this, column, withWaiting = true, withPeople = true)
        addPartnerFirst = savedInstanceState == null && intent.getBooleanExtra(EXTRA_ADD_PARTNER, false)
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
        }) { lifecycle ->
            people.render(lifecycle, busy)
            if (addPartnerFirst) {
                addPartnerFirst = false
                if (people.wantsFirstPartner) people.addPartner()
            }
        }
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

    companion object {
        private const val REFRESH_MS = 3000L

        /** Offer the ways to add a partner on opening. */
        const val EXTRA_ADD_PARTNER = "org.quitlock.extra.ADD_PARTNER"
    }
}
