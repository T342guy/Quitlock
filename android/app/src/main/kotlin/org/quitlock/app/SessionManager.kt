package org.quitlock.app

import android.content.Context
import android.net.LocalServerSocket
import android.net.LocalSocket
import android.os.Process
import android.os.SystemClock
import org.quitlock.core.BundleProcessor
import org.quitlock.core.Json
import org.quitlock.core.Lifecycle
import org.quitlock.core.Role
import org.quitlock.core.SessionBackend
import org.quitlock.core.SessionServer
import java.io.IOException
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit

/**
 * A session: a short USB link to the CLI that only the person holding the
 * phone can open (spec section 9). While one is open, and only then, adb is
 * on in an armed release build.
 *
 * One instance per process; get it with [SessionManager.get].
 */
class SessionManager internal constructor(
    context: Context,
    private val core: Core,
    private val limitMs: Long = LIMIT_MS,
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

    /** Milliseconds left before the time limit closes the session, or null if none is open. */
    val remainingMs: Long?
        get() = synchronized(lock) {
            if (server == null) null else (deadline - SystemClock.elapsedRealtime()).coerceAtLeast(0)
        }

    val socketName: String get() = appContext.packageName + ".session"

    /** Open a session. Called only from the Connect to PC button. */
    fun open() {
        synchronized(lock) {
            if (server != null) return
            // Before adb comes on: from here an install may come through adb.
            enforcer.apps.sessionOpened(System.currentTimeMillis())
            enforcer.openAdbForSession()
            val listening = try {
                LocalServerSocket(socketName)
            } catch (e: IOException) {
                enforcer.closeAdbAfterSession()
                enforcer.apps.sessionsClosed(System.currentTimeMillis())
                throw e
            }
            server = listening
            openFlag = true
            enforcer.store.sessionOpenedAt = System.currentTimeMillis()
            Events.get(appContext).record("session_open", mapOf("limit_ms" to Json.Num(limitMs)))
            deadline = SystemClock.elapsedRealtime() + limitMs
            timeout = timer.schedule({ close("time_limit") }, limitMs, TimeUnit.MILLISECONDS)
            keepAlive()
            if (enforcer.lifecycle == Lifecycle.ARMED) {
                // Repair first, so the watch judges only what happens during this session.
                enforcer.selfCheck()
                watch = TamperWatch(appContext, enforcer) { what, pkg -> tampered(what, pkg) }
            }
            Thread({ acceptLoop(listening) }, "quitlock-session").start()
        }
    }

    /**
     * Guards for the length of the session, should the app's process be
     * killed during it (docs/VERIFIED.md, item 16): a foreground service so
     * the process is not killed lightly, and a one-off job after the time
     * limit, so a process that did die still has adb turned off.
     */
    private fun keepAlive() {
        try {
            SessionService.start(appContext)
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
        synchronized(lock) {
            val listening = server ?: return
            Events.get(appContext).record(
                "session_close",
                mapOf("reason" to Json.Str(reason), "open_ms" to Json.Num(limitMs - (deadline - SystemClock.elapsedRealtime()).coerceAtLeast(0))),
            )
            server = null
            openFlag = false
            enforcer.store.sessionOpenedAt = null
            timeout?.cancel(false)
            timeout = null
            watch?.stop()
            watch = null
            SessionService.stop(appContext)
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
            enforcer.closeAdbAfterSession()
            enforcer.apps.sessionsClosed(System.currentTimeMillis())
        }
        core.upkeep()
    }

    private fun acceptLoop(listening: LocalServerSocket) {
        try {
            while (true) {
                val socket = listening.accept()
                val serve = synchronized(lock) {
                    if (server !== listening) {
                        false
                    } else if (!peerAllowed(socket)) {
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
                close("computer_finished")
                return
            }
        } catch (e: IOException) {
            close("connection_lost")
        }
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
            "status" -> Json.Obj(
                mapOf(
                    "state" to Json.Str(stateName()),
                    "mode" to Json.Str(enforcer.store.load().mode),
                    // Public keys only: the CLI shows whose they are and needs them to remove one.
                    "owner_keys" to Json.Arr(enforcer.store.load().ownerKeys.map { Json.Str(it.toHex()) }),
                    "dns_host" to Json.Str(enforcer.config.dnsHost),
                    "delay_tier" to Json.Str(enforcer.config.delayTier.wire),
                    "self_check" to Json.Arr(enforcer.selfCheck().map { Json.Str(it.filter { c -> c >= ' ' }) }),
                ) + pendingFields() + partnerField() + peopleFields()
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

    private inline fun closeQuietly(action: () -> Unit) {
        try {
            action()
        } catch (e: IOException) {
            // Nothing useful to do.
        }
    }

    companion object {
        /** Hard limit on how long a session stays open (spec section 18 default). */
        const val LIMIT_MS = 5 * 60 * 1000L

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
