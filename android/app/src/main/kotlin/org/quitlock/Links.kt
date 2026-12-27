package org.quitlock

import android.app.KeyguardManager
import android.content.Context
import android.hardware.usb.UsbAccessory
import android.hardware.usb.UsbManager
import android.net.LocalServerSocket
import android.net.LocalSocket
import android.os.ParcelFileDescriptor
import android.os.Process
import android.os.SystemClock
import dev.t342.tracemark.logger
import org.quitlock.core.AccessoryLink
import org.quitlock.core.AppRules
import org.quitlock.core.AppsReply
import org.quitlock.core.BundleProcessor
import org.quitlock.core.Bytes
import org.quitlock.core.CanonicalJson
import org.quitlock.core.Frame
import org.quitlock.core.FrameType
import org.quitlock.core.Json
import org.quitlock.core.Lifecycle
import org.quitlock.core.LinkContext
import org.quitlock.core.Meters
import org.quitlock.core.Role
import org.quitlock.core.SessionBackend
import org.quitlock.core.SessionEnd
import org.quitlock.core.SessionServer
import org.quitlock.core.WifiIdentity
import java.io.FileInputStream
import java.io.FileOutputStream
import java.io.IOException
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

/** The developer log (docs/src/dev/debugging.md): listening, connections, refusals. */
private val trace = logger("Links")

/**
 * The phone's end of every connection with the CLI (docs/src/design/connecting.md).
 * There is nothing to open on the phone: a computer connects, the app
 * answers, and the connection ends when the CLI is done.
 *
 * - **adb**: the CLI wakes the app ([LinkReceiver]), which listens on an
 *   abstract socket for a short while. Only the adb shell user may connect.
 *   adb itself is on only where QuitLock leaves it alone (unarmed, dev
 *   builds) or during a [DebugWindow].
 * - **The USB accessory**: Android hands the app the CLI's accessory
 *   ([AccessoryActivity]); the link stays open until the cable goes and
 *   carries one connection after another.
 * - **Wi-Fi**, if the config turns it on: a computer that a person enrolled on
 *   the phone has set up for it connects over the local network while
 *   QuitLock is open ([WifiListener]).
 *
 * Every connection is refused while the phone is locked, and everything that
 * changes anything is a signed bundle, judged exactly as an imported file
 * (docs/src/design/invariants.md, "One way in"). One instance per process;
 * get it with [Links.get].
 */
class Links private constructor(context: Context, private val core: Core) {
    private val appContext = context.applicationContext
    private val enforcer = core.enforcer
    private val timer = Executors.newSingleThreadScheduledExecutor()
    private val lock = Any()

    private var server: LocalServerSocket? = null
    private var idleStop: ScheduledFuture<*>? = null
    private var link: AccessoryLink? = null

    /** Connections being served right now. */
    private val live = AtomicInteger(0)

    /** Connections served since the process started, to number them in the developer log. */
    private val connections = AtomicInteger(0)

    /** When a connection last ended (elapsedRealtime), for the screen. */
    @Volatile
    private var lastEnded = 0L

    /** Whether a computer is connected now, or was a moment ago. Takes no lock. */
    val connected: Boolean
        get() = live.get() > 0 || SystemClock.elapsedRealtime() - lastEnded < RECENT_MS

    /** Whether anything is open that needs the app kept running ([LinkService]). */
    val busy: Boolean
        get() = live.get() > 0 || wifi.lingering || synchronized(lock) { server != null || link?.isOpen == true }

    private val socketName: String get() = appContext.packageName + ".session"

    // --- adb ------------------------------------------------------------

    /**
     * The CLI is about to connect over adb: listen for it, and keep
     * listening until nothing has connected for [IDLE_MS].
     */
    fun wake() {
        synchronized(lock) {
            if (server == null) {
                val listening = try {
                    LocalServerSocket(socketName)
                } catch (e: IOException) {
                    trace.error("could not listen for adb", "socket" to socketName, cause = e)
                    return
                }
                trace.info("woken: listening for adb", "socket" to socketName, "idle_ms" to IDLE_MS)
                server = listening
                Crashes.thread("quitlock-link-adb") { acceptLoop(listening) }.start()
            }
            scheduleIdleLocked()
        }
        LinkService.update(appContext)
    }

    private fun acceptLoop(listening: LocalServerSocket) {
        while (true) {
            val socket = try {
                listening.accept()
            } catch (e: IOException) {
                trace.info("adb listener ended", "error" to e.javaClass.simpleName)
                return
            }
            if (synchronized(lock) { server !== listening }) {
                quietly { socket.close() }
                return
            }
            if (!peerAllowed(socket)) {
                Meters.connectionsRefused.inc()
                trace.warn("adb connection refused: peer is not the shell user", "uid" to runCatching { socket.peerCredentials.uid }.getOrNull())
                quietly { socket.close() }
                continue
            }
            trace.info("adb connection accepted", "live" to live.get())
            Crashes.thread("quitlock-link-adb-serve") {
                try {
                    if (live.get() >= MAX_LIVE) {
                        Meters.connectionsRefused.inc()
                        trace.warn("adb connection turned away: too many at once", "live" to live.get(), "max" to MAX_LIVE)
                        bye(socket, "busy")
                    } else {
                        serve { SessionServer(backend).serve(socket.inputStream, socket.outputStream) }
                    }
                } finally {
                    quietly { socket.close() }
                }
            }.start()
        }
    }

    private fun bye(socket: LocalSocket, reason: String) = quietly {
        Frame.write(socket.outputStream, FrameType.BYE, CanonicalJson.encode(Json.Obj(mapOf("reason" to Json.Str(reason)))))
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

    private fun scheduleIdleLocked() {
        idleStop?.cancel(false)
        idleStop = timer.schedule(::stopIfIdle, IDLE_MS, TimeUnit.MILLISECONDS)
    }

    /** Stop listening for adb once nothing has used it for a while. */
    private fun stopIfIdle() {
        synchronized(lock) {
            val listening = server ?: return
            if (live.get() > 0) {
                scheduleIdleLocked()
                return
            }
            server = null
            idleStop = null
            trace.info("adb listener idle: stopped", "idle_ms" to IDLE_MS)
            // Closing the server socket does not wake a thread blocked in
            // accept() on Android: wake it with a throwaway connection, which
            // it closes on seeing the server is no longer current.
            quietly { LocalSocket().use { it.connect(listening.localSocketAddress) } }
            quietly { listening.close() }
        }
        LinkService.update(appContext)
    }

    // --- USB accessory ---------------------------------------------------

    /**
     * Use the CLI's accessory: [accessory] from Android's attach intent, or,
     * when null, one already attached that the app may open (the app was
     * started again with the cable in). Does nothing if a link is open.
     */
    fun accessory(accessory: UsbAccessory?) {
        val manager = appContext.getSystemService(UsbManager::class.java) ?: return
        val target = accessory?.takeIf(::isCli) ?: manager.accessoryList?.firstOrNull(::isCli)
        if (target == null) {
            trace.debug(
                "no QuitLock CLI accessory to open", "given" to accessory?.let { "${it.manufacturer}/${it.model}" },
                "attached" to manager.accessoryList?.size,
            )
            return
        }
        if (!manager.hasPermission(target)) {
            trace.warn("accessory attached but QuitLock has no permission to open it", "version" to target.version)
            return
        }
        synchronized(lock) {
            if (link?.isOpen == true) {
                trace.debug("accessory link already open: ignoring")
                return
            }
            val fd: ParcelFileDescriptor = try {
                manager.openAccessory(target)
            } catch (e: RuntimeException) {
                // Refused, or detached between the list and here.
                trace.warn("opening the accessory threw", cause = e)
                null
            } ?: run {
                trace.warn("could not open the accessory (refused, or detached)")
                return
            }
            trace.info("accessory link opened", "version" to target.version)
            lateinit var opened: AccessoryLink
            opened = AccessoryLink(
                FileInputStream(fd.fileDescriptor),
                FileOutputStream(fd.fileDescriptor),
                onEnd = {
                    trace.info("accessory link ended (cable out or the computer closed it)")
                    quietly { fd.close() }
                    synchronized(lock) { if (link === opened) link = null }
                    LinkService.update(appContext)
                },
                onFault = Crashes::contained,
            )
            link = opened
            // Listening before reading starts, so the CLI's first sync is not missed.
            listenOn(opened)
            opened.start()
        }
        LinkService.update(appContext)
    }

    /** Take the computer's next sync on [opened], and again after each connection, until the cable goes. */
    private fun listenOn(opened: AccessoryLink) {
        opened.listen(object : AccessoryLink.Listener {
            override fun claim() = synchronized(lock) { link === opened }

            override fun serve(channel: AccessoryLink.Channel) {
                try {
                    serve { SessionServer(backend).serve(channel.input, channel.output) }
                } finally {
                    channel.end()
                }
                if (opened.isOpen) listenOn(opened)
            }

            override fun abandoned() {
                if (opened.isOpen) listenOn(opened)
            }
        })
    }

    private fun isCli(accessory: UsbAccessory) =
        accessory.manufacturer == ACCESSORY_MANUFACTURER && accessory.model == ACCESSORY_MODEL

    // --- Wi-Fi --------------------------------------------------------------

    private val wifiStore = WifiStore(appContext)

    /** The phone as a computer on Wi-Fi meets it, read again each time it is asked. */
    internal val wifiIdentity = object : WifiIdentity {
        override fun deviceId(): Bytes? = enforcer.store.load().deviceId
        override fun staticPrivate() = wifiStore.privateKey()
        override fun linkContext(deviceId: Bytes): LinkContext {
            val enrolment = enforcer.store.load()
            return LinkContext(deviceId, enrolment.ownerKeys + enrolment.partnerKeys, System.currentTimeMillis(), wifiStore.forgetMs)
        }

        override fun admitted(issuedMs: Long) = wifiStore.admitted(issuedMs)
    }

    /** The Wi-Fi link's sockets. The screens tell it when they show ([QuitLockActivity]). */
    val wifi: WifiListener by lazy {
        WifiListener(appContext, { wifiOn }, wifiIdentity, backend, ::serve) { LinkService.update(appContext) }
    }

    /** The Wi-Fi link is turned on ([WifiStore.on]). Never before the phone has a config, nor after a removal. */
    val wifiOn: Boolean
        get() = enforcer.storedConfig?.let { wifiStore.on(it.wifi) } == true && enforcer.isDeviceOwner

    /**
     * The switch in Settings. It lowers no protection, so it needs no
     * approval either way: only a computer one of the phone's keys vouched
     * for is answered, and each change still needs its own signature
     * (docs/src/design/connecting.md, "Wi-Fi").
     */
    fun turnWifi(on: Boolean) {
        wifiStore.turn(on)
        Events.get(appContext).record("wifi", mapOf("step" to Json.Str(if (on) "on" else "off")))
        wifi.lookSoon()
    }

    /** **Forget computers on Wi-Fi** in Settings: it only takes access away, so it needs no approval. */
    fun forgetWifiComputers() {
        wifiStore.forgetComputers(System.currentTimeMillis())
        wifi.dropConnections()
    }

    // --- Serving ---------------------------------------------------------

    private fun serve(block: () -> SessionEnd): SessionEnd {
        lateinit var how: SessionEnd
        Meters.connectionTime.time {
            // Numbered, and a span, so the lines of two connections at once can be
            // told apart. Its close line says how long it took.
            trace.span("connection", "n" to connections.incrementAndGet()) {
                trace.info("started", "live" to live.incrementAndGet(), "lifecycle" to enforcer.lifecycle)
                LinkService.update(appContext)
                try {
                    how = block()
                    trace.info("ended", "how" to how)
                } finally {
                    live.decrementAndGet()
                    lastEnded = SystemClock.elapsedRealtime()
                    synchronized(lock) { if (server != null) scheduleIdleLocked() }
                    LinkService.update(appContext)
                }
            }
        }
        return how
    }

    private val keyguard by lazy { appContext.getSystemService(KeyguardManager::class.java) }

    private val processor: BundleProcessor get() = core.processor

    /** What a computer would be told on connecting. Read-only; for the developer tools. */
    internal fun helloForInspection(): Json.Obj = backend.hello()

    /** The inner state, read-only, for the developer tools. */
    internal fun inspect(): List<Pair<String, String>> = synchronized(lock) {
        listOf(
            "listening (adb)" to (server != null).toString(),
            "accessory link" to (link?.let { if (it.isOpen) "open" else "ended" } ?: "none"),
            "Wi-Fi" to wifi.state.toString(),
            "connections" to live.get().toString(),
        )
    }

    /** Answers a computer. Seen by the device tests, which are one. */
    internal val backend = object : SessionBackend {
        override fun refusal(): String? = if (keyguard?.isDeviceLocked == true) "locked" else null
        // SessionServer logs the refusal and every request; the bundle processor logs each bundle.

        override fun hello(): Json.Obj {
            val enrolment = enforcer.store.load()
            // The computer remembers it, to know this phone again on Wi-Fi.
            val wifiKey = wifiStore.publicKey()?.let { mapOf("wifi_key" to Json.Str(it.toHex())) } ?: emptyMap()
            return Json.Obj(
                mapOf(
                    "protocol" to Json.Num(PROTOCOL),
                    "app_version" to Json.Str(BuildConfig.VERSION_NAME),
                    "build" to Json.Str(BuildKind.current.wire),
                    "device_id" to Json.Str(enrolment.deviceId?.toHex().orEmpty()),
                    "state" to Json.Str(stateName()),
                    "mode" to Json.Str(enrolment.mode),
                    "last_seq" to Json.Num(enrolment.lastSeq),
                    "pairing" to Json.Bool(enrolment.awaitingReEnrolment),
                    "partner_ready" to Json.Bool(processor.people().partnerReadyMs != null),
                    // It may ask for the apps: a phone that does not say so would end the connection.
                    "apps" to Json.Bool(true),
                ) + wifiKey
            )
        }

        override fun request(op: String, request: Json.Obj): Json.Obj? = when (op) {
            "status" -> status()
            "config" -> Json.Obj(enforcer.store.load().config?.let { mapOf("config" to it) } ?: emptyMap())
            // The waiting change, so a partner in person can see and sign it
            // (docs/src/protocol/sessions.md, "Waiting change").
            "waiting" -> processor.waitingInfo()?.let { info ->
                Json.Obj(
                    mapOf(
                        "bundle" to Json.Str(info.envelope.joinToString("") { "%02x".format(it) }),
                        "approved" to roles(info.approved),
                        "needs" to roles(info.needs),
                    ) + partnerCounts(info)
                )
            } ?: Json.Obj(emptyMap())
            "log" -> {
                val from = (request["from"] as? Json.Num)?.value ?: 0
                val page = Events.get(appContext).page(from)
                val fields = linkedMapOf<String, Json>("entries" to Json.Arr(page.lines.map(Json::Str)))
                page.next?.let { fields["next"] = Json.Num(it) }
                Json.Obj(fields)
            }
            // What the computer's Choose apps window lists. How many is logged, never which.
            "apps" -> AppsReply.apps(enforcer.apps.choosable(enforcer.config))
            "app_icons" -> AppsReply.iconsAsked(request)?.let { AppsReply.icons(AppIcons.pngs(appContext, it)) }
            else -> null
        }

        override fun bundle(bytes: ByteArray, apk: ByteArray?) = processor.process(bytes, apk, BundleProcessor.Via.SESSION)
    }

    /**
     * The status response (docs/src/protocol/sessions.md, "Status response"),
     * which a group's server gets as well ([Circle]). Read-only: it has the
     * last self-check's result, not a new one (which repairs, and can take
     * longer than the computer waits).
     */
    internal fun status(): Json.Obj = Json.Obj(
        mapOf(
            "state" to Json.Str(stateName()),
            "mode" to Json.Str(enforcer.store.load().mode),
            // Public keys only: the CLI shows whose they are and needs them to remove one.
            "owner_keys" to Json.Arr(enforcer.store.load().ownerKeys.map { Json.Str(it.toHex()) }),
            "self_check" to Json.Arr(enforcer.lastProblems.map { Json.Str(it.filter { c -> c >= ' ' }) }),
        ) + configFields() + pendingFields() + partnerField() + peopleFields() + suspendedField()
    )

    /**
     * The enrolled config's headline settings; none before a config has
     * arrived, never the defaults. The fallback filter, and whether it is in
     * use, only when the config has one. `wifi` is the phone's own switch,
     * which the config does not tell.
     */
    private fun configFields(): Map<String, Json> = enforcer.storedConfig?.let {
        val fields = mapOf("dns_host" to Json.Str(it.dnsHost), "delay_tier" to Json.Str(it.delayTier.wire), "wifi" to Json.Bool(wifiOn))
        val fallback = it.dnsFallback ?: return@let fields
        fields + mapOf("dns_fallback" to Json.Str(fallback), "dns_fallback_in_use" to Json.Bool(enforcer.onDnsFallback))
    } ?: emptyMap()

    private fun roles(set: Set<Role>) = Json.Arr(set.sortedBy { it.wire }.map { Json.Str(it.wire) })

    /** Which phone secrets are set (never the secrets), and the waiting change. */
    private fun peopleFields(): Map<String, Json> {
        val people = processor.people()
        val secrets = linkedMapOf<String, Json>()
        people.ownerSecret?.let { secrets["owner"] = Json.Str(it.wire) }
        people.partnerSecret?.let { secrets["partner"] = Json.Str(it.wire) }
        val fields = linkedMapOf<String, Json>("phone_secrets" to Json.Obj(secrets))
        // Also in the hello, but a computer reads that once per connection:
        // here it stays current when Add a partner is tapped while connected.
        fields["partner_ready"] = Json.Bool(people.partnerReadyMs != null)
        processor.waitingInfo()?.let { info ->
            fields["waiting"] = Json.Obj(
                mapOf(
                    "type" to Json.Str(info.typeName),
                    "approved" to roles(info.approved),
                    "needs" to roles(info.needs),
                    "expires" to Json.Num(info.payload.expires),
                ) + partnerCounts(info)
            )
        }
        return fields
    }

    /**
     * The apps QuitLock keeps suspended, and why, while armed, so the
     * computer can list them and offer to allow one
     * (docs/src/protocol/sessions.md). The history already names them
     * (`app` events).
     */
    private fun suspendedField(): Map<String, Json> {
        if (enforcer.lifecycle != Lifecycle.ARMED) return emptyMap()
        val suspended = enforcer.apps.suspendedApps()
        return mapOf("suspended" to AppRules.suspendedJson(suspended, enforcer.apps.titles(suspended.keys)))
    }

    /** The partner keys, and the rule in force. Both absent in solo mode. */
    private fun partnerField(): Map<String, Json> {
        val enrolment = enforcer.store.load()
        val fields = linkedMapOf<String, Json>()
        if (enrolment.partnerKeys.isNotEmpty()) {
            fields["partner_keys"] = Json.Arr(enrolment.partnerKeys.map { Json.Str(it.toHex()) })
        }
        enrolment.ruleInForce?.let { fields["rule"] = it.toJson() }
        return fields
    }

    /** Which partner keys have signed a waiting change, and how many more must. */
    private fun partnerCounts(info: org.quitlock.core.WaitingInfo): Map<String, Json> = mapOf(
        "approved_partners" to Json.Arr(info.partnersSigned.map { Json.Str(it.toHex()) }),
        "partners_needed" to Json.Num(info.partnersNeeded.toLong()),
    )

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

    private inline fun quietly(action: () -> Unit) {
        try {
            action()
        } catch (e: Exception) {
            // Nothing useful to do.
        }
    }

    companion object {
        /** Session protocol version (docs/src/protocol/sessions.md). */
        const val PROTOCOL = 2L

        /** What the CLI calls itself as an accessory (desktop/core/src/aoa.rs, res/xml/accessory_filter.xml). */
        const val ACCESSORY_MANUFACTURER = "QuitLock"
        const val ACCESSORY_MODEL = "QuitLock CLI"

        /** How long the adb listener stays up with nothing connecting. The CLI wakes it before every command. */
        const val IDLE_MS = 30_000L

        /** How long after a connection the screen still says a computer is connected. */
        private const val RECENT_MS = 5_000L

        /** Connections served at once over adb (a dashboard plus a command or two). */
        private const val MAX_LIVE = 3

        @Volatile
        private var instance: Links? = null

        fun get(context: Context): Links =
            instance ?: synchronized(this) {
                instance ?: Links(context, Core.get(context)).also { instance = it }
            }

        /** The instance if one exists, without creating it. */
        fun peek(): Links? = instance
    }
}
