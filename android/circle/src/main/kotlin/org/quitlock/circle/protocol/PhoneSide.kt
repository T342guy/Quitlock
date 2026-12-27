/*
 * What [PhoneLink] needs from the phone it runs on, and what it says back.
 * The Android app and Circle's simulated phone each supply a [PhoneSide].
 */
package org.quitlock.circle.protocol

import org.quitlock.core.Approval
import org.quitlock.core.BundleProcessor.Proof
import org.quitlock.core.BundleResult
import org.quitlock.core.Bytes
import org.quitlock.core.SecretCheck
import java.io.IOException

/**
 * What the link needs from QuitLock on this phone. [PhoneLink] calls these
 * while it holds no lock that [PhoneLink.forget] needs, so they may take the
 * phone's own locks.
 */
interface PhoneSide {
    /** Null until the phone is set up, and then it cannot join. */
    val deviceId: Bytes?

    /** The keys of this phone's partners. Only their signatures are added to a waiting change. */
    val partnerKeys: List<Bytes>

    /** Whether a change is counting down. Another cannot complete until it ends. */
    val countingDown: Boolean

    fun overview(): Overview

    /** A page of history lines from entry [from], exactly as stored. */
    fun history(from: Long): List<String>

    /** The envelope of the change waiting on the phone, or null. */
    fun waiting(): ByteArray?

    /** Offer a bundle to the one acceptance path (`BundleProcessor.process`). */
    fun offer(bundle: ByteArray): BundleResult

    /** Check that [proof] is the owner's, counting wrong tries of their phone PIN or password. */
    fun checkOwner(proof: Proof): SecretCheck

    /** Approve the waiting change as the owner. */
    fun approveAsOwner(proof: Proof): Approval

    /** The app log, a line at a time. */
    fun appLog(): List<String>

    /** Something the phone's history should have. [item] is what kind of thing it was about, if one. */
    fun happened(event: LinkEvent, item: Item.Kind? = null)
}

/** Carries one message to the server and brings back the answer. */
fun interface Transport {
    @Throws(IOException::class)
    fun send(address: ServerAddress, message: ByteArray): ByteArray
}

/** What the history says about the group (docs/src/protocol/event-log.md). */
enum class LinkEvent(val wire: String) {
    /** The holder asked to join. */
    ASKED("asked"),

    /** A leader accepted the phone. */
    JOINED("joined"),

    /** The holder left. */
    LEFT("left"),

    /** The group declined or removed the phone. */
    ENDED("ended"),

    /** What the phone had stored about the group was damaged, so it is in none now. The app's storage says this. */
    LOST("lost"),

    /** The holder accepted something the group sent. */
    ACCEPTED("accepted"),
    DECLINED("declined"),
}

/** What accepting something from the group did. */
sealed interface Accepted {
    /** QuitLock took it: at once, after the delay, or once others approve ([BundleResult.effect]). */
    data class Done(val result: BundleResult) : Accepted

    /** The PIN or password was not right. Nothing changed. */
    data class NotApproved(val why: SecretCheck) : Accepted

    /** Another change is waiting on the phone. Finish or cancel that one first. */
    data object Busy : Accepted

    /** The app log it asked for could not be sent. It can be accepted again. */
    data object NotSent : Accepted

    /** It is no longer there, or not the same as it was. */
    data object Gone : Accepted
}
