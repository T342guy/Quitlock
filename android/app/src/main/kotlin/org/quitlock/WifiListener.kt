package org.quitlock

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.SystemClock
import dev.t342.tracemark.atMostEvery
import dev.t342.tracemark.logger
import org.quitlock.core.Meters
import org.quitlock.core.ProbeGate
import org.quitlock.core.SessionBackend
import org.quitlock.core.SessionEnd
import org.quitlock.core.WIFI_PORT
import org.quitlock.core.WifiConnection
import org.quitlock.core.WifiEnd
import org.quitlock.core.WifiIdentity
import org.quitlock.core.WifiProbe
import java.io.BufferedInputStream
import java.io.IOException
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.Inet4Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.NetworkInterface
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit
import kotlin.time.Duration.Companion.minutes

/** The developer log (docs/src/dev/debugging.md): listening, connections, refusals. Never an address. */
private val trace = logger("WifiListener")

/**
 * The sockets of the Wi-Fi link
 * (docs/src/protocol/wifi.md, "When the phone listens"): a peer connection on
 * the local network, with nothing in between
 * (docs/src/design/invariants.md, "No third-party services"). The only file
 * that may use sockets, and scripts/check-invariants.sh holds it to that: it
 * accepts connections and answers probes, and never opens a connection.
 *
 * It listens only while [wanted] (the config turns Wi-Fi on), and only while
 * a QuitLock screen shows, for [LINGER_MS] after the last one closes, or
 * while a computer is connected. Every few seconds it looks at the phone's
 * addresses again, since a phone changes networks.
 *
 * [session] runs the session of a computer that was admitted; [changed] is
 * told when the app may need to be kept running ([LinkService]).
 */
class WifiListener(
    context: Context,
    private val wanted: () -> Boolean,
    private val identity: WifiIdentity,
    private val backend: SessionBackend,
    private val session: (() -> SessionEnd) -> SessionEnd,
    private val lingerMs: Long = LINGER_MS,
    private val changed: () -> Unit,
) {
    /** What the phone's screens say about it. */
    sealed interface State {
        /** Off in the config, or no QuitLock screen has shown for a while. */
        data object Off : State

        /** Android 17 and later: the user has not allowed QuitLock to use the local network. */
        data object NotAllowed : State

        /** On, but the phone is on no local network. */
        data object NoNetwork : State

        /** Reachable at these addresses, as the user would type one: with the port only when it is not the usual one. */
        data class Listening(val addresses: List<String>) : State
    }

    private class Server(val socket: ServerSocket, val on: Lan)

    /** One of the phone's addresses on a local network. */
    private data class Lan(val address: Inet4Address, val prefix: Int) {
        fun reaches(other: InetAddress): Boolean {
            val mask = if (prefix <= 0) 0 else -1 shl (32 - prefix)
            return (bits(address) and mask) == (bits(other) and mask)
        }

        private fun bits(of: InetAddress) = of.address.fold(0) { all, byte -> (all shl 8) or (byte.toInt() and 0xff) }
    }

    private val appContext = context.applicationContext
    private val timer = Executors.newSingleThreadScheduledExecutor()
    private val gate = ProbeGate(SystemClock::elapsedRealtime)

    // Guarded by this object's lock, as everything below is.
    private var screens = 0
    private var leftAt = 0L
    private var ticking: ScheduledFuture<*>? = null
    private var servers = emptyList<Server>()
    private var probes: DatagramSocket? = null
    private val open = mutableSetOf<Socket>()

    /** Those of [open] whose computer was admitted: only they keep the phone listening. */
    private val admitted = mutableSetOf<Socket>()

    @Volatile
    var state: State = State.Off
        private set

    /** Listening with no QuitLock screen showing: the app must be kept running for it. */
    val lingering: Boolean
        @Synchronized get() = servers.isNotEmpty() && screens == 0

    // --- When ---------------------------------------------------------------

    /** A QuitLock screen shows. */
    @Synchronized
    fun screenShown() {
        screens++
        if (ticking == null) ticking = timer.scheduleWithFixedDelay(::look, 0, LOOK_MS, TimeUnit.MILLISECONDS)
        // Its notification was only for the time without a screen.
        if (screens == 1) changed()
    }

    /** A QuitLock screen is gone, or behind another app's. */
    @Synchronized
    fun screenHidden() {
        screens = (screens - 1).coerceAtLeast(0)
        if (screens > 0) return
        leftAt = SystemClock.elapsedRealtime()
        changed()
    }

    /** Look now, rather than in a few seconds: the permission was answered, or computers were forgotten. */
    fun lookSoon() {
        timer.execute(::look)
    }

    /** End every connection. A computer that is still admitted can connect again. */
    @Synchronized
    fun dropConnections() {
        open.toList().forEach(::close)
    }

    /** Bring the sockets in line with the config, the screens and the phone's addresses. Never throws. */
    private fun look() {
        try {
            val on = wanted()
            val lans = if (on) lans() else emptyList()
            synchronized(this) { update(on, lans) }
        } catch (e: Exception) {
            // A timer stops for good at the first exception, which would leave a listener open.
            trace.atMostEvery(1.minutes, "look")?.error("could not look at the Wi-Fi link", "then" to "tried again in a few seconds", cause = e)
        }
    }

    private fun update(on: Boolean, lans: List<Lan>) {
        val recent = screens > 0 || admitted.isNotEmpty() || SystemClock.elapsedRealtime() - leftAt < lingerMs
        val before = servers.isNotEmpty()
        if (!on) dropConnections()
        if (!on || !recent || !allowed(appContext)) {
            stopListening()
            state = if (on && recent) State.NotAllowed else State.Off
            if (screens == 0) {
                ticking?.cancel(false)
                ticking = null
            }
        } else {
            val (keep, gone) = servers.partition { it.on in lans && !it.socket.isClosed }
            gone.forEach { quietly { it.socket.close() } }
            servers = keep + lans.filter { lan -> keep.none { it.on == lan } }.mapNotNull(::listen)
            if (servers.isEmpty()) stopListening() else if (probes?.isClosed != false) probes = listenForProbes()
            state = if (servers.isEmpty()) State.NoNetwork else State.Listening(servers.map { shown(it) })
            if (gone.isNotEmpty() || keep.size != servers.size) trace.info("listening on Wi-Fi", "addresses" to servers.size, "probes" to (probes != null))
        }
        if (before != servers.isNotEmpty()) {
            if (before) trace.info("stopped listening on Wi-Fi", "on" to on, "screens" to screens)
            changed()
        }
    }

    private fun stopListening() {
        servers.forEach { quietly { it.socket.close() } }
        servers = emptyList()
        quietly { probes?.close() }
        probes = null
    }

    private fun shown(server: Server): String {
        val port = server.socket.localPort
        return server.on.address.hostAddress.orEmpty() + if (port == WIFI_PORT) "" else ":$port"
    }

    // --- Where --------------------------------------------------------------

    /**
     * The phone's private IPv4 addresses on networks that carry broadcasts:
     * Wi-Fi, a hotspot, a cable adapter. Mobile data and VPNs do not, and
     * often have a private address too, where the carrier's other customers
     * or the far end of the VPN could reach the phone
     * (docs/src/dev/platform-facts.md, item 43).
     */
    private fun lans(): List<Lan> = NetworkInterface.getNetworkInterfaces()?.toList().orEmpty()
        .filter { it.isUp && !it.isLoopback && !it.isPointToPoint }
        .flatMap { it.interfaceAddresses }
        .mapNotNull { at -> (at.address as? Inet4Address)?.takeIf { at.broadcast != null && private(it) }?.let { Lan(it, at.networkPrefixLength.toInt()) } }

    /** 10.0.0.0/8, 172.16.0.0/12 or 192.168.0.0/16: what Java calls site-local for IPv4. */
    private fun private(address: InetAddress?) = address is Inet4Address && address.isSiteLocalAddress

    /** Listen on one address: the usual port, or one the system picks when another app has it. */
    private fun listen(lan: Lan): Server? {
        for (port in listOf(WIFI_PORT, 0)) {
            val socket = ServerSocket()
            try {
                socket.reuseAddress = true
                socket.bind(InetSocketAddress(lan.address, port), BACKLOG)
                Crashes.thread("quitlock-wifi") { acceptFrom(socket) }.start()
                return Server(socket, lan)
            } catch (e: IOException) {
                quietly { socket.close() }
                trace.atMostEvery(1.minutes, "bind $port")?.warn("could not listen on Wi-Fi", "port" to port, "then" to if (port == 0) "tried again in a few seconds" else "another port", cause = e)
            }
        }
        return null
    }

    // --- Connections ----------------------------------------------------------

    private fun acceptFrom(server: ServerSocket) {
        while (true) {
            val socket = try {
                server.accept()
            } catch (e: IOException) {
                trace.debug("no longer accepting", "error" to e.javaClass.simpleName)
                return
            }
            val refused = when {
                !private(socket.inetAddress) -> "not from a local network"
                !hasRoomFor(socket) -> "too many connections"
                else -> null
            }
            if (refused != null) {
                Meters.connectionsRefused.inc()
                trace.atMostEvery(1.minutes, refused)?.warn("Wi-Fi connection closed at once", "why" to refused)
                quietly { socket.close() }
                continue
            }
            Crashes.thread("quitlock-wifi-serve") { serve(socket) }.start()
        }
    }

    @Synchronized
    private fun hasRoomFor(socket: Socket) = open.size < MAX_OPEN && open.add(socket)

    private fun serve(socket: Socket) {
        // The whole handshake has this long, however slowly its bytes come.
        val tooSlow = timer.schedule({ close(socket) }, HANDSHAKE_MS, TimeUnit.MILLISECONDS)
        try {
            socket.soTimeout = HANDSHAKE_MS.toInt()
            socket.tcpNoDelay = true
            val end = WifiConnection(identity, backend) { run ->
                tooSlow.cancel(false)
                socket.soTimeout = IDLE_MS
                synchronized(this) { admitted += socket }
                session(run)
            }.serve(BufferedInputStream(socket.inputStream), socket.outputStream)
            if (end !is WifiEnd.Served) Meters.connectionsRefused.inc()
            trace.debug("Wi-Fi connection over", "how" to end.toString())
        } catch (e: Exception) {
            trace.warn("Wi-Fi connection failed", "error" to e.javaClass.simpleName)
        } finally {
            tooSlow.cancel(false)
            close(socket)
            synchronized(this) {
                open -= socket
                admitted -= socket
            }
        }
    }

    private fun close(socket: Socket) = quietly { socket.close() }

    // --- Probes ---------------------------------------------------------------

    /** Probes come by broadcast, which Linux gives only to a socket bound to every address. */
    private fun listenForProbes(): DatagramSocket? = try {
        DatagramSocket(InetSocketAddress(WIFI_PORT)).also { Crashes.thread("quitlock-wifi-probes") { answerProbes(it) }.start() }
    } catch (e: IOException) {
        trace.atMostEvery(1.minutes, "probe bind")?.warn("could not listen for probes", "then" to "a computer needs the address shown on the main screen", cause = e)
        null
    }

    private fun answerProbes(socket: DatagramSocket) {
        // One byte more than a probe, so a longer packet is seen to be longer.
        val packet = DatagramPacket(ByteArray(WifiProbe.PROBE_SIZE + 1), WifiProbe.PROBE_SIZE + 1)
        while (!socket.isClosed) {
            try {
                packet.length = packet.data.size
                socket.receive(packet)
                val reply = replyTo(packet) ?: continue
                socket.send(DatagramPacket(reply, reply.size, packet.address, packet.port))
                trace.debug("answered a probe")
            } catch (e: IOException) {
                if (socket.isClosed) return
                trace.atMostEvery(1.minutes, "probe")?.warn("a probe was not answered", "error" to e.javaClass.simpleName)
                // Whatever is wrong, do not spin on it.
                SystemClock.sleep(200)
            }
        }
    }

    private fun replyTo(packet: DatagramPacket): ByteArray? {
        val from = packet.address
        if (!private(from)) return null
        val deviceId = identity.deviceId() ?: return null
        val nonce = WifiProbe.nonceFor(deviceId, packet.data.copyOf(packet.length)) ?: return null
        if (!gate.allow(nonce)) return null
        val port = synchronized(this) { servers.firstOrNull { it.on.reaches(from) } ?: servers.firstOrNull() }?.socket?.localPort ?: return null
        return WifiProbe.reply(deviceId, nonce, port)
    }

    private inline fun quietly(action: () -> Unit) {
        try {
            action()
        } catch (e: Exception) {
            // Closing: nothing useful to do.
        }
    }

    companion object {
        /** How long it goes on listening after the last QuitLock screen, with no computer connected. */
        const val LINGER_MS = 3 * 60_000L

        private const val LOOK_MS = 5_000L
        private const val HANDSHAKE_MS = 10_000L

        /** A connection that carries nothing for this long is closed. */
        private const val IDLE_MS = 5 * 60_000
        private const val MAX_OPEN = 3
        private const val BACKLOG = 4

        /** Android 17's permission to use the local network, which it asks the user for. */
        const val PERMISSION = Manifest.permission.ACCESS_LOCAL_NETWORK

        /** Whether Android lets QuitLock use the local network: a permission from Android 17, nothing before. */
        fun allowed(context: Context): Boolean =
            Build.VERSION.SDK_INT < Build.VERSION_CODES.CINNAMON_BUN ||
                context.checkSelfPermission(PERMISSION) == PackageManager.PERMISSION_GRANTED
    }
}
