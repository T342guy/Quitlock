package org.quitlock

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import dev.t342.tracemark.logger
import org.quitlock.core.DnsFailover

/** The developer log (docs/src/dev/debugging.md). */
private val trace = logger("NetworkState")

/**
 * Whether the phone's network reaches the internet, as Android judges it,
 * so Private DNS can move to the fallback filter while the first does not
 * answer ([DnsFailover], docs/src/design/enforcement.md, "DNS").
 *
 * Read only. This is the one file allowed to use ConnectivityManager, and
 * it never opens a connection, looks a name up or asks Android to test the
 * network; scripts/check-invariants.sh holds it to that
 * (docs/src/design/invariants.md, "No third-party services"). No [Network]
 * object leaves this file: only [DnsFailover.Network] does.
 */
object NetworkState {

    /** The default network's state, and how long QuitLock has seen it not validated (null when it is not). */
    data class Reading(val state: DnsFailover.Network, val notValidatedForMs: Long?)

    /** The network last seen not validated, and since when (elapsedRealtime). Null while there is none. */
    private var notValidated: Pair<Network, Long>? = null

    /** The default network now. */
    fun read(context: Context): Reading {
        val cm = context.getSystemService(ConnectivityManager::class.java)
        val network = cm?.activeNetwork
        return note(network, judge(network?.let(cm::getNetworkCapabilities)))
    }

    /** Keep [notValidated] in step with what was just seen. Another network starts the time again. */
    @Synchronized
    private fun note(network: Network?, state: DnsFailover.Network): Reading {
        if (network == null || state != DnsFailover.Network.NOT_VALIDATED) {
            notValidated = null
            return Reading(state, null)
        }
        val now = SystemClock.elapsedRealtime()
        val since = notValidated?.takeIf { it.first == network } ?: (network to now).also { notValidated = it }
        return Reading(state, now - since.second)
    }

    /**
     * Call [onChange] on a background thread whenever the default network's
     * state changes, while the process lives. The upkeep job covers the
     * time it does not. Capabilities change often (signal strength among
     * them), so only a change of the judged state is passed on. A network
     * that is not validated is passed on only once it has stayed so for
     * [DnsFailover.GRACE_MS]: Android checks each network it joins, and
     * until it has, the network looks like one that does not work.
     */
    fun watch(context: Context, onChange: () -> Unit) {
        val cm = context.getSystemService(ConnectivityManager::class.java) ?: return
        val thread = HandlerThread("quitlock-network").apply { start() }
        val handler = Handler(thread.looper)
        val callback = object : ConnectivityManager.NetworkCallback() {
            private var last: Pair<Network?, DnsFailover.Network>? = null
            private val report = Runnable { onChange() }

            private fun seen(network: Network?, now: DnsFailover.Network) {
                note(network, now)
                val before = last
                last = network to now
                val waits = now == DnsFailover.Network.NOT_VALIDATED
                if (before?.second == now && (!waits || before.first == network)) return
                trace.debug("network state changed", "state" to now)
                handler.removeCallbacks(report)
                handler.postDelayed(report, if (waits) DnsFailover.GRACE_MS + MARGIN_MS else 0)
            }

            override fun onCapabilitiesChanged(network: Network, capabilities: NetworkCapabilities) = seen(network, judge(capabilities))

            override fun onLost(network: Network) = seen(null, DnsFailover.Network.NONE)
        }
        try {
            cm.registerDefaultNetworkCallback(callback, handler)
        } catch (e: RuntimeException) {
            // Too many callbacks, or the permission missing: upkeep still runs.
            trace.warn("could not watch the network; upkeep still checks it", cause = e)
            thread.quitSafely()
        }
    }

    /** So that the time has surely passed when the report comes. */
    private const val MARGIN_MS = 500L

    /**
     * In strict Private DNS mode, Android counts a network as validated only
     * when the Private DNS host answers too (docs/src/dev/platform-facts.md,
     * item 33), so "connected but not validated" is the sign that it may not.
     */
    private fun judge(capabilities: NetworkCapabilities?): DnsFailover.Network = when {
        capabilities == null || !capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) -> DnsFailover.Network.NONE
        capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_CAPTIVE_PORTAL) -> DnsFailover.Network.CAPTIVE
        capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED) -> DnsFailover.Network.VALIDATED
        else -> DnsFailover.Network.NOT_VALIDATED
    }
}
