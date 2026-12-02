package dev.t342.quitlock

import android.content.Context
import android.net.LocalServerSocket
import android.net.LocalSocket
import android.os.Process
import android.os.SystemClock
import dev.t342.quitlock.core.AccessoryLink
import dev.t342.quitlock.core.BundleProcessor
import dev.t342.quitlock.core.Json
import dev.t342.quitlock.core.Lifecycle
import dev.t342.quitlock.core.Role
import dev.t342.quitlock.core.SessionBackend
import dev.t342.quitlock.core.SessionEnd
import dev.t342.quitlock.core.SessionServer
import java.io.IOException
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit

/**
 * A session: a short USB link to the CLI that only the person holding the
 * phone can open (docs/src/design/sessions.md).
 *
 * Two transports can carry it. The USB accessory ([UsbAccessories]) needs no
 * adb and is always offered. adb is turned on, in an armed release build,
 * only when the user asks for it with "Connect with USB debugging"; unarmed
 * and in dev builds adb is on anyway, so its socket is offered too. Whichever
 * connects first serves the session; the other is refused.
 *
 * One instance per process; get it with [SessionManager.get].
 */
class SessionManager internal constructor(
    context: Context,
    private val core: Core,
    /** Overrides the time limit, for tests. */
    private val limitOverrideMs: Long? = null,
) {
    private val enforcer = core.enforcer
    private val appContext = context.applicationContext
    private val timer = Executors.newSingleThreadScheduledExecutor()
    private val lock = Any()

    private var server: LocalServerSocket? = null
    private var connection: LocalSocket? = null
    private var timeout: ScheduledFuture<*>? = null
    private var deadline = 0L
    private var watch: TamperWatch? = null

    /** Counts sessions, so a transport finishing late cannot touch a later session. */
    private var generation = 0L

    /** A connection is serving the current session; no other may. */
    private var served = false

    /** Whether adb was turned on (or already on) for the current session. */
    private var adbOn = false

    /** The current session's time limit. */
    private var limitMs = 0L

    // What the screen shows, readable without the lock, which open() and
    // close() hold through slow work. Written only under the lock.
    @Volatile
    private var shownDeadline: Long? = null

    /** Whether this session turned adb on, which only an armed release build does. */
    @Volatile
    private var shownAdb = false

    private var link: AccessoryLink? = null
    private val accessories by lazy { UsbAccessories(appContext, ::linked, ::linkEnded) }

    /** Milliseconds left before the time limit closes the session, or null if none is open. Takes no lock. */
    val remainingMs: Long?
        get() = shownDeadline?.let { (it - SystemClock.elapsedRealtime()).coerceAtLeast(0) }

    /**
     * Whether the open session turned adb on (Connect with USB debugging on
     * an armed release build), so the screen can say it goes off again at the
     * end. False when none is open, and where QuitLock leaves adb alone
     * (unarmed, dev builds), whatever adb's own setting is. Takes no lock.
     */
    val usesAdb: Boolean get() = shownDeadline != null && shownAdb

    val socketName: String get() = appContext.packageName + ".session"

    /**
     * Open a session. Called only from the Connect buttons. [adb]: also turn
     * adb on, for a computer that cannot use the USB accessory. Unarmed or in
     * a dev build adb is on regardless.
     */
    fun open(adb: Boolean) {
        val gen: Long
        var failure: Exception? = null
        synchronized(lock) {
            if (server != null) return
            // The short limit is for a session that turns adb on: that is a
            // shell on the phone. Over the USB accessory a session carries
            // only the session protocol, so it may last longer.
            limitMs = limitOverrideMs ?: if (adb && enforcer.keepsAdbOff) ADB_LIMIT_MS else LIMIT_MS
            adbOn = adb || !enforcer.keepsAdbOff
            // Before adb comes on: from here an install may come through adb.
            if (adbOn) enforcer.apps.sessionOpened(System.currentTimeMillis())
            if (adb) enforcer.openAdbForSession()
            val listening = try {
                LocalServerSocket(socketName)
            } catch (e: IOException) {
                enforcer.closeAdbAfterSession()
                enforcer.apps.sessionsClosed(System.currentTimeMillis())
                throw e
            }
            server = listening
            served = false
            gen = ++generation
            openFlag = true
            deadline = SystemClock.elapsedRealtime() + limitMs
            // From here the session counts as open, so anything that fails
            // must close it again: else adb could stay on until the time
            // limit, with the self-check leaving it alone meanwhile.
            try {
                timeout = timer.schedule({ close("time_limit") }, limitMs, TimeUnit.MILLISECONDS)
                enforcer.store.sessionOpenedAt = System.currentTimeMillis()
                Events.get(appContext).record(
                    "session_open",
                    mapOf("limit_ms" to Json.Num(limitMs), "adb" to Json.Bool(adbOn)),
                )
                shownAdb = adb && enforcer.keepsAdbOff
                shownDeadline = deadline
                keepAlive()
                if (enforcer.lifecycle == Lifecycle.ARMED) {
                    // Repair first, so the watch judges only what happens during this session.
                    enforcer.selfCheck()
                    watch = TamperWatch(appContext, enforcer) { what, pkg -> tampered(what, pkg) }
                }
                Thread({ acceptLoop(listening, gen) }, "quitlock-session").start()
            } catch (e: Exception) {
                failure = e
            }
        }
        // Outside the lock: closing runs upkeep, which takes other locks.
        failure?.let {
            close("error")
            throw it
        }
        // Outside the lock: opening the accessory may ask the user, and its callbacks take the lock.
        accessories.current(ask = true)?.let(::linked)
    }

    /**
     * The CLI's accessory was attached (MainActivity got the intent) or a
     * permission was granted. Used only if a session is open and still waiting.
     */
    fun accessoryAttached() {
        if (synchronized(lock) { server == null || served }) return
        accessories.current(ask = true)?.let(::linked)
    }

    /**
     * A link ended. If a session is still waiting, try again shortly: when
     * adb is switched, USB comes back in a moment with the accessory still
     * attached.
     */
    private fun linkEnded() {
        if (synchronized(lock) { server == null || served }) return
        timer.schedule({ accessoryAttached() }, RETRY_MS, TimeUnit.MILLISECONDS)
    }

    /** A link is open: if a session is waiting for a computer, listen on it. */
    private fun linked(opened: AccessoryLink) {
        val gen = synchronized(lock) {
            if (server == null || served) return
            link = opened
            generation
        }
        opened.listen(object : AccessoryLink.Listener {
            override fun claim() = claim(gen)

            override fun serve(channel: AccessoryLink.Channel) {
                val end = SessionServer(backend).serve(channel.input, channel.output)
                channel.end()
                when {
                    channel.linkEnded -> finished(gen, "connection_lost")
                    end == SessionEnd.BYE -> finished(gen, "computer_finished")
                    // USB has no end of stream: a CLI that was killed leaves its
                    // session served, and the next CLI's sync lands in it as a bad
                    // frame. Keep the session open and take that computer's sync.
                    else -> relisten(gen)
                }
            }

            override fun abandoned() = relisten(gen)
        })
    }

    /** Session [gen] lost its USB computer without ending: wait for the next sync on the same link. */
    private fun relisten(gen: Long) {
        val open = synchronized(lock) {
            if (generation != gen || server == null) return
            served = false
            link?.takeIf { it.isOpen }
        }
        if (open != null) linked(open)
    }

    /** The first connection to arrive serves the session. */
    private fun claim(gen: Long): Boolean = synchronized(lock) { server != null && claimLocked(gen) }

    /** A connection finished serving session [gen]: the session is over, unless it already was. */
    private fun finished(gen: Long, reason: String) {
        if (synchronized(lock) { generation != gen }) return
        close(reason)
    }

    /**
     * Guards for the length of the session, should the app's process be
     * killed during it (docs/src/dev/platform-facts.md, item 16): a foreground service so
     * the process is not killed lightly, and a one-off job after the time
     * limit, so a process that did die still has adb turned off.
     */
    private fun keepAlive() {
        try {
            SessionService.start(appContext, shownAdb)
        } catch (e: IllegalStateException) {
            // Refused when the app is not in the foreground. A session is
            // opened from the screen, so this is a test calling open() directly.
        }
        UpkeepJob.scheduleAfterSession(appContext, limitMs)
    }

    /** The tamper watch found a change against policy: log it and end the session at once. */
    private fun tampered(what: List<String>, pkg: String?) {
        synchronized(lock) { if (server == null) return }
        val data = linkedMapOf<String, Json>("what" to Json.Arr(what.map(Json::Str)))
        pkg?.let { data["package"] = Json.Str(it) }
        Events.get(appContext).record("tamper", data)
        close("tamper")
    }

    /**
     * End the session: stop listening, adb off, restriction back, full
     * self-check. Safe to call at any time and more than once. [reason] goes
     * to the event log.
     */
    fun close(reason: String = "disconnected") {
        val usbLink: AccessoryLink?
        synchronized(lock) {
            val listening = server ?: return
            // Nothing here may stop adb going off below.
            closeQuietly {
                Events.get(appContext).record(
                    "session_close",
                    mapOf("reason" to Json.Str(reason), "open_ms" to Json.Num(limitMs - (deadline - SystemClock.elapsedRealtime()).coerceAtLeast(0))),
                )
            }
            server = null
            shownDeadline = null
            generation++
            openFlag = false
            closeQuietly { enforcer.store.sessionOpenedAt = null }
            timeout?.cancel(false)
            timeout = null
            closeQuietly { watch?.stop() }
            watch = null
            closeQuietly { SessionService.stop(appContext) }
            try {
                connection?.shutdownInput()
            } catch (e: IOException) {
                // Already gone.
            }
            closeQuietly { connection?.close() }
            connection = null
            // Closing the server socket does not wake a thread blocked in
            // accept() on Android, so wake it with a throwaway connection
            // first. The accept loop sees the session is over and exits.
            closeQuietly { LocalSocket().use { it.connect(listening.localSocketAddress) } }
            closeQuietly { listening.close() }
            // If this throws, upkeep below (and every later one) tries again:
            // the self-check turns adb off whenever no session is open.
            closeQuietly { enforcer.closeAdbAfterSession() }
            closeQuietly { enforcer.apps.sessionsClosed(System.currentTimeMillis()) }
            usbLink = link
            link = null
        }
        // The link stays open for the next session; only this one's channel ends.
        usbLink?.stopListening()
        core.upkeep()
    }

    private fun acceptLoop(listening: LocalServerSocket, gen: Long) {
        try {
            while (true) {
                val socket = listening.accept()
                val serve = synchronized(lock) {
                    if (server !== listening) {
                        false
                    } else if (!peerAllowed(socket)) {
                        false
                    } else if (!claimLocked(gen)) {
                        // Already served over USB.
                        false
                    } else {
                        connection = socket
                        true
                    }
                }
                if (!serve) {
                    closeQuietly { socket.close() }
                    if (synchronized(lock) { server !== listening }) return
                    continue
                }
                SessionServer(backend).serve(socket.inputStream, socket.outputStream)
                closeQuietly { socket.close() }
                // The CLI has finished (or the cable went): the session is over.
                finished(gen, "computer_finished")
                return
            }
        } catch (e: IOException) {
            finished(gen, "connection_lost")
        }
    }

    private fun claimLocked(gen: Long): Boolean {
        if (generation != gen || served) return false
        served = true
        return true
    }

    /**
     * Only adb may connect: the peer must be the shell user. On an emulator
     * image adbd can run as root, which a dev build also accepts.
     */
    private fun peerAllowed(socket: LocalSocket): Boolean {
        val uid = try {
            socket.peerCredentials.uid
        } catch (e: IOException) {
            return false
        }
        return uid == Process.SHELL_UID || (BuildConfig.DEBUG && uid == Process.ROOT_UID)
    }

    private val processor get() = core.processor

    /** What a computer would be told on connecting. Read-only; for the developer tools. */
    internal fun helloForInspection(): Json.Obj = backend.hello()

    /** The session's inner state, read-only, for the developer tools. */
    internal fun inspect(): List<Pair<String, String>> = synchronized(lock) {
        listOf(
            "open" to (server != null).toString(),
            "generation" to generation.toString(),
            "served" to served.toString(),
            "adb on" to adbOn.toString(),
            "limit" to "${limitMs / 1000} s",
            "remaining" to (remainingMs?.let { "${it / 1000} s" } ?: "-"),
            "accessory link" to (link?.let { if (it.isOpen) "open" else "ended" } ?: "none"),
        )
    }

    private val backend = object : SessionBackend {
        override fun hello(): Json.Obj {
            val enrolment = enforcer.store.load()
            return Json.Obj(
                mapOf(
                    "protocol" to Json.Num(1),
                    "app_version" to Json.Str(BuildConfig.VERSION_NAME),
                    "build" to Json.Str(if (BuildConfig.DEBUG) "dev" else "release"),
                    "device_id" to Json.Str(enrolment.deviceId?.toHex().orEmpty()),
                    "state" to Json.Str(stateName()),
                    "mode" to Json.Str(enrolment.mode),
                    "last_seq" to Json.Num(enrolment.lastSeq),
                    "pairing" to Json.Bool(enrolment.awaitingReEnrolment),
                    "partner_ready" to Json.Bool(processor.people().partnerReadyMs != null),
                )
            )
        }

        override fun request(op: String, request: Json.Obj): Json.Obj? = when (op) {
            // Read-only: the last self-check's result, not a new one (which
            // repairs, and can take longer than the computer waits).
            "status" -> Json.Obj(
                mapOf(
                    "state" to Json.Str(stateName()),
                    "mode" to Json.Str(enforcer.store.load().mode),
                    // Public keys only: the CLI shows whose they are and needs them to remove one.
                    "owner_keys" to Json.Arr(enforcer.store.load().ownerKeys.map { Json.Str(it.toHex()) }),
                    "self_check" to Json.Arr(enforcer.lastProblems.map { Json.Str(it.filter { c -> c >= ' ' }) }),
                ) + configFields() + pendingFields() + partnerField() + peopleFields()
            )
            "config" -> Json.Obj(enforcer.store.load().config?.let { mapOf("config" to it) } ?: emptyMap())
            // The waiting change, so a partner in person can see and sign it (protocol 8.3.2).
            "waiting" -> processor.waitingInfo()?.let { info ->
                Json.Obj(
                    mapOf(
                        "bundle" to Json.Str(info.envelope.joinToString("") { "%02x".format(it) }),
                        "approved" to roles(info.approved),
                        "needs" to roles(info.needs),
                    )
                )
            } ?: Json.Obj(emptyMap())
            "log" -> {
                val from = (request["from"] as? Json.Num)?.value ?: 0
                val page = Events.get(appContext).page(from)
                val fields = linkedMapOf<String, Json>("entries" to Json.Arr(page.lines.map(Json::Str)))
                page.next?.let { fields["next"] = Json.Num(it) }
                Json.Obj(fields)
            }
            else -> null
        }

        override fun bundle(bytes: ByteArray, apk: ByteArray?) = processor.process(bytes, apk, BundleProcessor.Via.SESSION)
    }

    /** The enrolled config's headline settings; none before a config has arrived, never the defaults. */
    private fun configFields(): Map<String, Json> = enforcer.storedConfig?.let {
        mapOf("dns_host" to Json.Str(it.dnsHost), "delay_tier" to Json.Str(it.delayTier.wire))
    } ?: emptyMap()

    private fun roles(set: Set<Role>) = Json.Arr(set.sortedBy { it.wire }.map { Json.Str(it.wire) })

    /** Which phone secrets are set (never the secrets), and the waiting change. */
    private fun peopleFields(): Map<String, Json> {
        val people = processor.people()
        val secrets = linkedMapOf<String, Json>()
        people.ownerSecret?.let { secrets["owner"] = Json.Str(it.wire) }
        people.partnerSecret?.let { secrets["partner"] = Json.Str(it.wire) }
        val fields = linkedMapOf<String, Json>("phone_secrets" to Json.Obj(secrets))
        processor.waitingInfo()?.let { info ->
            fields["waiting"] = Json.Obj(
                mapOf(
                    "type" to Json.Str(info.typeName),
                    "approved" to roles(info.approved),
                    "needs" to roles(info.needs),
                    "expires" to Json.Num(info.payload.expires),
                )
            )
        }
        return fields
    }

    private fun partnerField(): Map<String, Json> =
        enforcer.store.load().partnerKey?.let { mapOf("partner_key" to Json.Str(it.toHex())) } ?: emptyMap()

    private fun pendingFields(): Map<String, Json> {
        val pending = core.engine.current() ?: return emptyMap()
        return mapOf(
            "pending" to Json.Obj(
                mapOf(
                    "kind" to Json.Str(pending.kind.wire),
                    "remaining_ms" to Json.Num(pending.countdown.remainingMs),
                    "deadline" to Json.Num(core.engine.deadlineMs(pending)),
                )
            )
        )
    }

    private fun stateName() = when (enforcer.lifecycle) {
        Lifecycle.ARMED -> "armed"
        Lifecycle.UNARMED -> "unarmed"
        Lifecycle.NOT_OWNER -> "not_owner"
    }

    /** For cleanup that must not stop the steps after it. */
    private inline fun closeQuietly(action: () -> Unit) {
        try {
            action()
        } catch (e: Exception) {
            // Nothing useful to do; the steps after this one matter more.
        }
    }

    companion object {
        /** Hard limit on how long a session stays open over the USB accessory. */
        const val LIMIT_MS = 15 * 60 * 1000L

        /** Hard limit for a session that turned adb on, which is a shell on the phone. */
        const val ADB_LIMIT_MS = 5 * 60 * 1000L

        private const val RETRY_MS = 1000L

        @Volatile
        private var openFlag = false

        /** Whether a session is open in this process. If the process died, none is. */
        val isOpen: Boolean get() = openFlag

        /**
         * At process start: a session the last process did not live to close
         * is logged as closed now. The self-check that follows turns adb off.
         */
        fun closeOrphan(context: Context, store: StateStore) {
            val since = store.sessionOpenedAt ?: return
            if (openFlag) return
            store.sessionOpenedAt = null
            Events.get(context).record(
                "session_close",
                mapOf("reason" to Json.Str("app_stopped"), "open_ms" to Json.Num((System.currentTimeMillis() - since).coerceAtLeast(0))),
            )
        }

        @Volatile
        private var instance: SessionManager? = null

        fun get(context: Context): SessionManager =
            instance ?: synchronized(this) {
                instance ?: SessionManager(context, Core.get(context)).also { instance = it }
            }
    }
}
