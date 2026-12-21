package org.quitlock

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Handler
import android.os.HandlerThread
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

    /** The default network now. */
    fun read(context: Context): DnsFailover.Network {
        val cm = context.getSystemService(ConnectivityManager::class.java) ?: return DnsFailover.Network.NONE
        val network = cm.activeNetwork ?: return DnsFailover.Network.NONE
        return judge(cm.getNetworkCapabilities(network))
    }

    /**
     * Call [onChange] on a background thread whenever the default network's
     * state changes, while the process lives. The upkeep job covers the
     * time it does not. Capabilities change often (signal strength among
     * them), so only a change of the judged state is passed on.
     */
    fun watch(context: Context, onChange: (DnsFailover.Network) -> Unit) {
        val cm = context.getSystemService(ConnectivityManager::class.java) ?: return
        val thread = HandlerThread("quitlock-network").apply { start() }
        val callback = object : ConnectivityManager.NetworkCallback() {
            private var last: DnsFailover.Network? = null

            private fun note(now: DnsFailover.Network) {
                if (now == last) return
                last = now
                trace.debug("network state changed", "state" to now)
                onChange(now)
            }

            override fun onCapabilitiesChanged(network: Network, capabilities: NetworkCapabilities) = note(judge(capabilities))

            override fun onLost(network: Network) = note(DnsFailover.Network.NONE)
        }
        try {
            cm.registerDefaultNetworkCallback(callback, Handler(thread.looper))
        } catch (e: RuntimeException) {
            // Too many callbacks, or the permission missing: upkeep still runs.
            trace.warn("could not watch the network; upkeep still checks it", cause = e)
            thread.quitSafely()
        }
    }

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
