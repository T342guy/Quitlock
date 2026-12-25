package org.quitlock

import android.content.Context
import android.os.SystemClock
import dev.t342.tracemark.Tracemark
import dev.t342.tracemark.deviceInfo
import dev.t342.tracemark.logger
import org.quitlock.circle.protocol.Accepted
import org.quitlock.circle.protocol.Device
import org.quitlock.circle.protocol.Item
import org.quitlock.circle.protocol.LinkEvent
import org.quitlock.circle.protocol.LinkState
import org.quitlock.circle.protocol.Names
import org.quitlock.circle.protocol.Overview
import org.quitlock.circle.protocol.PhoneLink
import org.quitlock.circle.protocol.PhoneSide
import org.quitlock.circle.protocol.ServerAddress
import org.quitlock.circle.protocol.ServerReply
import org.quitlock.circle.protocol.Transport
import org.quitlock.core.Approval
import org.quitlock.core.BundleProcessor
import org.quitlock.core.BundleProcessor.Proof
import org.quitlock.core.BundleResult
import org.quitlock.core.Bytes
import org.quitlock.core.Json
import org.quitlock.core.Lifecycle
import org.quitlock.core.Meters
import org.quitlock.core.Role
import org.quitlock.core.SecretCheck
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/**
 * The developer log (docs/src/dev/debugging.md): syncs and how they ended.
 * Never a name, an address, a join code, a key or what was reported.
 */
private val trace = logger("Circle")

/**
 * This phone and the server of a group its holder joined
 * (docs/src/design/connecting.md, "A group's own server"). The rules it keeps
 * are in [PhoneLink], shared with QuitLock Circle, the server's project; this
 * gives them the phone: its state, its history and its one acceptance path.
 *
 * Nothing here runs in the way of protection. The network is used only while
 * the phone is in a group, never while holding a lock of QuitLock's, and a
 * server that fails or hangs changes nothing on the phone.
 *
 * One instance per process; get it with [Circle.get].
 */
class Circle internal constructor(context: Context, transport: Transport) {
    private val appContext = context.applicationContext

    // Not asked for while this is made: QuitLock's removal comes here too, and
    // needs only what is stored.
    private val core: Core get() = Core.get(appContext)
    private val enrolment = StateStore(appContext)

    private val phone = object : PhoneSide {
        override val deviceId: Bytes? get() = enrolment.load().deviceId
        override val partnerKeys: List<Bytes> get() = enrolment.load().partnerKeys
        override val countingDown: Boolean get() = core.engine.current() != null
        override fun overview() = Overview(
            appVersion = BuildConfig.VERSION_NAME,
            build = BuildKind.current.wire,
            device = device(),
            status = Links.get(appContext).status(),
            config = enrolment.load().config,
        )
        override fun history(from: Long) = Events.get(appContext).page(from).lines
        override fun waiting() = enrolment.load().waiting?.envelope?.toByteArray()
        override fun offer(bundle: ByteArray): BundleResult = core.processor.process(bundle, via = BundleProcessor.Via.GROUP)
        override fun checkOwner(secret: String): SecretCheck = core.processor.checkSecret(Role.OWNER, secret)
        override fun approveAsOwner(secret: String): Approval = core.processor.approveWaiting(Role.OWNER, Proof.Secret(secret))
        override fun appLog() = Logs.report().lines()
        override fun happened(event: LinkEvent, item: Item.Kind?) = record(event, item)
    }

    private val link = PhoneLink(
        phone, transport, CircleStore(appContext) { record(LinkEvent.LOST) },
        nowMs = System::currentTimeMillis, elapsedMs = SystemClock::elapsedRealtime,
    )

    private fun record(event: LinkEvent, item: Item.Kind? = null) {
        val fields = mutableMapOf<String, Json>("step" to Json.Str(event.wire))
        item?.let { fields["item"] = Json.Str(it.wire) }
        Events.get(appContext).record("group", fields)
    }

    /** The group the phone is in or has asked to join, or null. Reads storage only. */
    val state: LinkState? get() = link.state

    /** What a group is told of this phone as a device: its model, Android version and condition. */
    fun device(): Device {
        val info = Tracemark.deviceInfo()
        return Device(
            maker = shown(info.manufacturer),
            model = shown(info.model),
            system = shown(listOfNotNull(info.osName, info.osVersion).joinToString(" ") + (info.apiLevel?.let { " (API $it)" } ?: "")),
            // By name, so that nothing new goes to a group because a library began to report it.
            details = info.details.filter { (name, _) -> name in DETAILS }.map { (name, value) -> name to shown(value?.toString()) },
        )
    }

    private fun shown(text: String?) = Names.shown(text.orEmpty(), MAX_DETAIL)

    // --- What the holder does. Off the main thread: these wait for the network or hash a PIN. ---

    /** Ask to join. Null if the server could not be reached, or did not answer as one of these. */
    fun join(server: ServerAddress, alias: String): ServerReply? = link.join(server, alias)

    /** Accept what the holder was shown, with the owner's phone PIN or password. */
    fun accept(item: Item, secret: String): Accepted = link.accept(item, secret).also { syncSoon("an answer") }

    /** Needs no PIN: it changes nothing on the phone. */
    fun decline(item: String) {
        link.decline(item)
        syncSoon("an answer")
    }

    fun signInCode(): ServerReply.SignInCode? = link.signInCode()

    fun sendLog(): Boolean = link.sendLog()

    /** Leave at once, whatever the server does. What is returned tells the server. */
    fun startLeaving(): PhoneLink.Goodbye? = link.startLeaving()

    // --- Syncing ---

    private val background = Executors.newSingleThreadScheduledExecutor { Thread(it, "quitlock-group") }
    private val queued = AtomicBoolean(false)

    /** Set on a thread while it syncs, so that what a sync itself changes does not ask for another. */
    private val syncing = ThreadLocal<Boolean>()

    @Volatile
    private var lastTryMs = Long.MIN_VALUE

    /**
     * Sync in a moment, off the caller's thread; a burst of changes costs one
     * sync. Does nothing but queue, so it may be called holding any lock.
     */
    fun syncSoon(reason: String) {
        if (syncing.get() == true || !queued.compareAndSet(false, true)) return
        background.schedule({
            queued.set(false)
            try {
                sync(reason)
            } catch (t: Throwable) {
                Crashes.contained("quitlock-group", t)
            }
        }, SOON_MS, TimeUnit.MILLISECONDS)
    }

    /** The app was opened: sync, unless that was tried a moment ago. */
    fun opened() {
        if (lastTryMs != Long.MIN_VALUE && SystemClock.elapsedRealtime() - lastTryMs < OPENED_GAP_MS) return
        syncSoon("the app was opened")
    }

    /**
     * Report to the group and collect what is new, on this thread, which waits
     * for the network. Null if that failed ([LinkState.lastError] says why) or
     * the phone is in no group.
     */
    fun sync(reason: String): ServerReply? {
        if (state == null) return null
        if (core.enforcer.lifecycle == Lifecycle.NOT_OWNER) {
            // Left by a removal that could not clear it.
            trace.warn("in a group, but QuitLock is not set up", "then" to "the group is forgotten")
            forgetForRemoval()
            return null
        }
        lastTryMs = SystemClock.elapsedRealtime()
        syncing.set(true)
        try {
            val reply = Meters.groupSyncTime.time { trace.span("sync", "reason" to reason) { link.sync() } }
            if (reply == null) Meters.groupSyncsFailed.inc()
            trace.info("sync done", "reason" to reason, "reply" to (reply?.wire ?: "none"))
            return reply
        } finally {
            syncing.remove()
        }
    }

    /**
     * For QuitLock's own removal, which holds QuitLock's locks: forget the
     * group now, and tell the server from another thread if it can be reached.
     * Waits for nothing and throws nothing: a group must never stand between
     * anyone and the way out. Call it while the phone still has its device ID.
     */
    fun forgetForRemoval() {
        try {
            val goodbye = link.forget() ?: return
            Crashes.thread("quitlock-goodbye") { goodbye.send() }.start()
        } catch (e: Exception) {
            trace.error("could not forget the group", "then" to "the removal goes on without it", cause = e)
        }
    }

    companion object {
        private const val SOON_MS = 2_000L
        private const val OPENED_GAP_MS = 10_000L
        private const val MAX_DETAIL = 100

        /** The details of [Device] a group is told: the phone's condition, and no more. */
        private val DETAILS = setOf("security patch", "build", "free storage", "free memory", "battery", "power saver")

        @Volatile
        private var instance: Circle? = null

        fun get(context: Context): Circle =
            instance ?: synchronized(this) { instance ?: Circle(context, CircleTransport()).also { instance = it } }
    }
}
