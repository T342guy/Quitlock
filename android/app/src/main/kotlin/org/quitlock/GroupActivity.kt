package org.quitlock

import android.os.Bundle
import android.os.SystemClock
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import dev.t342.tracemark.logger
import org.quitlock.circle.protocol.Accepted
import org.quitlock.circle.protocol.Item
import org.quitlock.circle.protocol.ServerAddress
import org.quitlock.circle.protocol.ServerReply
import org.quitlock.core.Role
import org.quitlock.core.SecretKind

/** The developer log (docs/src/dev/debugging.md): work on this screen that failed. */
private val trace = logger("Screens")

/**
 * The phone's group (docs/src/guide/group.md): joining one, what it sent, and
 * leaving. Nothing the group sent does anything until it is accepted here
 * with the owner's phone PIN or password, and leaving needs neither the PIN
 * nor the server.
 */
class GroupActivity : QuitLockActivity() {
    private val circle by lazy { Circle.get(this) }
    private val approvals by lazy { Approvals(this) }
    internal val words by lazy { GroupWords(this) }

    private lateinit var notReady: LinearLayout
    private lateinit var form: JoinForm

    /** Everything about a group the phone is in or asked to join: rebuilt when it changes. */
    private lateinit var body: LinearLayout
    private var now: GroupSnapshot? = null
    private var shownKey: Any? = null

    /**
     * Something started here waits for the server. Apart from [busy], so that
     * a server that hangs never keeps anyone from declining or leaving.
     */
    internal var talking = false
        private set(value) {
            field = value
            render()
        }

    /** Asking to join: the form stays up, although the request is already stored. */
    private var asking = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val column = screen(getString(R.string.group_title), back = true)
        header.addView(betaTag(), LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginEnd = dp(8) })
        notReady = card(column).apply {
            addView(text(getString(R.string.group_needs_setup), 15f, R.color.ink))
            shown(false)
        }
        form = JoinForm(this, column, ::join)
        body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        column.addView(body)
    }

    // --- Refresh ----------------------------------------------------------

    private val refresh = object : Runnable {
        override fun run() {
            load()
            main.postDelayed(this, REFRESH_MS)
        }
    }

    override fun onResume() {
        super.onResume()
        // Always, unlike the main screen's opened(): whoever comes here was often just told to look.
        circle.syncSoon("the group screen was opened")
        refresh.run()
    }

    override fun onPause() {
        main.removeCallbacks(refresh)
        super.onPause()
    }

    private fun load() {
        background({
            GroupSnapshot(core.enforcer.lifecycle, core.enforcer.store.load(), circle.state, circle.device())
        }) {
            now = it
            // A leader usually accepts while the code is being read out.
            if (it.link?.joined == false && !talking && SystemClock.elapsedRealtime() - lastAskedMs > ASK_AGAIN_MS) {
                lastAskedMs = SystemClock.elapsedRealtime()
                circle.syncSoon("waiting for a leader")
            }
            render()
        }
    }

    private var lastAskedMs = 0L

    override fun busyChanged() = render()

    private fun render() {
        val now = now ?: return
        val link = now.link.takeUnless { asking }
        notReady.shown(!now.ready && link == null)
        form.render(now, visible = now.ready && link == null, asking)
        // Rebuilt only when something shown changed, so scrolling and TalkBack stay where they are.
        val key = link?.let {
            val steady = it.copy(seq = 0, answers = emptyList(), historyFrom = 0, lastSync = it.lastSync.takeIf { _ -> it.joined })
            listOf(steady, now.enrolment, now.lifecycle, busy, talking, it.lastSync?.let(::minutesSince).takeIf { _ -> it.joined })
        }
        if (key == shownKey) return
        shownKey = key
        body.removeAllViews()
        when {
            link == null -> {}
            !link.joined -> askedCard(body, link)
            else -> {
                link.inbox.forEachIndexed { place, item -> itemCard(body, item, now, link, first = place == 0) }
                groupCards(body, now, link)
            }
        }
    }

    // --- Talking to the server ----------------------------------------------

    /** Run [action], which waits for the server, on a thread of its own; then [after], unless the screen has gone. */
    private fun <T> online(action: () -> T, after: (T) -> Unit) {
        if (talking) return
        talking = true
        Crashes.thread("quitlock-group-screen") {
            val result = try {
                Result.success(action())
            } catch (e: Exception) {
                trace.error("talking to the group's server failed", cause = e)
                Result.failure(e)
            }
            main.post {
                talking = false
                if (isDestroyed) return@post
                result.fold(after, ::failed)
                load()
            }
        }.start()
    }

    private fun join(server: ServerAddress, alias: String) {
        if (talking) return
        asking = true
        online({
            try {
                circle.join(server, alias)
            } finally {
                main.post { asking = false }
            }
        }) { reply ->
            when (reply) {
                is ServerReply.Asked -> {}
                is ServerReply.Refused -> message(words.refused(reply.why))
                else -> message(getString(R.string.group_join_no_answer))
            }
        }
    }

    internal fun syncNow() = online({ circle.sync("asked for on the screen") }) {}

    internal fun signInCode() = online({ circle.signInCode() }) { code ->
        if (code == null) {
            message(getString(R.string.group_code_failed))
            return@online
        }
        val server = now?.link?.server?.url ?: return@online
        val left = (code.expires - System.currentTimeMillis()).coerceAtLeast(0)
        // Not message(), which logs what it shows.
        Sheet(this, getString(R.string.group_code_title)).run {
            add(code(code.code))
            words(getString(R.string.group_code_detail, "$server/code", code.alias, duration(left)))
            button(android.R.string.ok, Style.RAISED)
            show()
        }
    }

    internal fun confirmSendLog() {
        question(getString(R.string.group_send_log), getString(R.string.group_log_detail), R.string.group_send) {
            online({ circle.sendLog() }) { sent -> message(getString(if (sent) R.string.group_log_sent else R.string.group_log_not_sent)) }
        }
    }

    // --- What the group sent ------------------------------------------------

    internal fun accept(item: Item) {
        val owner = now?.enrolment
        val kind: SecretKind = owner?.ownerSecret?.kind ?: run {
            message(getString(R.string.propose_needs_secret))
            return
        }
        approvals.prove(Role.OWNER, kind, words.title(item.kind), owner.ownerScreenLock) { proof ->
            // Only the log waits for the server.
            if (item.kind == Item.Kind.LOG_REQUEST) {
                online({ circle.accept(item, proof) }) { report(it, sentLog = true) }
            } else {
                background({ circle.accept(item, proof) }, markBusy = true) {
                    report(it, sentLog = false)
                    load()
                }
            }
        }
    }

    private fun report(result: Accepted, sentLog: Boolean) = message(
        when (result) {
            is Accepted.Done -> if (sentLog) getString(R.string.group_log_sent) else describe(result.result)
            is Accepted.NotApproved -> approvals.refused(result.why).ifEmpty { getString(R.string.secret_not_set) }
            Accepted.Busy -> getString(R.string.group_busy)
            Accepted.NotSent -> getString(R.string.group_log_not_sent)
            Accepted.Gone -> getString(R.string.group_gone)
        }
    )

    internal fun decline(item: Item) = background({ circle.decline(item.id) }, markBusy = true) { load() }

    // --- Leaving --------------------------------------------------------------

    internal fun confirmLeave(message: Int, action: Int) =
        question(getString(action), getString(message), action, Style.LOOSENING, onAction = ::leave)

    /**
     * Left at once, on this thread's worker; only then is the server told,
     * from a thread that nothing waits for. Not [online]: a sync that hangs
     * must not get in the way.
     */
    private fun leave() {
        val joined = now?.link?.joined == true
        background({ circle.startLeaving() }, markBusy = true) { goodbye ->
            load()
            if (goodbye == null) return@background
            Crashes.thread("quitlock-goodbye") {
                val told = goodbye.send()
                main.post {
                    if (joined) message(getString(if (told) R.string.group_left_told else R.string.group_left_untold))
                }
            }.start()
        }
    }

    private companion object {
        const val REFRESH_MS = 3000L
        const val ASK_AGAIN_MS = 15_000L
    }
}
