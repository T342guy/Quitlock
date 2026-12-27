package org.quitlock.circle.protocol

import org.bouncycastle.math.ec.rfc8032.Ed25519
import org.quitlock.core.Approval
import org.quitlock.core.BundleProcessor.Proof
import org.quitlock.core.BundleResult
import org.quitlock.core.Bytes
import org.quitlock.core.Envelope
import org.quitlock.core.ResultCode
import org.quitlock.core.SecretCheck
import org.quitlock.core.SignatureEntry
import org.quitlock.core.keyId
import org.quitlock.core.sha256

/** A key from a public label, for tests only. */
class TestKey(label: String) {
    private val seed = sha256("quitlock circle test key: $label".toByteArray()).toByteArray()
    val publicKey: Bytes = ByteArray(32).let {
        Ed25519.generatePublicKey(seed, 0, it, 0)
        Bytes(it)
    }

    fun bundle(payload: ByteArray): ByteArray {
        val message = "QuitLock bundle v1".toByteArray() + byteArrayOf(0) + payload
        val signature = ByteArray(64)
        Ed25519.sign(seed, 0, message, 0, message.size, signature, 0)
        return Envelope.encode(payload, listOf(SignatureEntry(keyId(publicKey), signature)))
    }
}

/**
 * QuitLock on a phone, as far as the link sees it: it records what it is
 * asked to do. What QuitLock itself would do with a bundle is tested with the
 * real one, by the device tests and by Circle's simulated phone.
 */
class FakePhone : PhoneSide {
    override var deviceId: Bytes? = Bytes(ByteArray(16) { 7 })
    override var partnerKeys = listOf<Bytes>()
    override var countingDown = false
    var lines = listOf<String>()
    var waitingChange: ByteArray? = null
    var answer = BundleResult(ResultCode.OK)

    /** The owner let the phone's screen lock approve. */
    var screenLock = false
    var onOverview: () -> Unit = {}
    val offered = mutableListOf<ByteArray>()
    val events = mutableListOf<LinkEvent>()

    override fun overview(): Overview {
        onOverview()
        return Overview("1.0.0", "dev", Device("Test", "Phone", "No Android", listOf("battery" to "80 %")), jsonOf("state" to json("unarmed")))
    }

    override fun history(from: Long): List<String> = lines.drop(from.toInt()).take(PAGE)
    override fun waiting(): ByteArray? = waitingChange
    override fun offer(bundle: ByteArray): BundleResult {
        offered += bundle
        return answer
    }

    override fun checkOwner(proof: Proof): SecretCheck = when (proof) {
        is Proof.Secret -> if (proof.secret == PIN) SecretCheck.Right else SecretCheck.Wrong(0)
        Proof.ScreenLock -> if (screenLock) SecretCheck.Right else SecretCheck.NotSet
        Proof.Tap -> SecretCheck.NotSet
    }
    override fun approveAsOwner(proof: Proof): Approval = Approval.NothingWaiting
    override fun appLog(): List<String> = listOf("a line")
    override fun happened(event: LinkEvent, item: Item.Kind?) {
        events += event
    }

    companion object {
        const val PIN = "123456"
        const val PAGE = 10
    }
}

class MemoryStore : LinkStore {
    @Volatile
    private var saved: ByteArray? = null

    /** Through its stored form, so every test also checks that. */
    override fun load(): LinkState? = saved?.let { checkNotNull(LinkState.decode(it)) }
    override fun save(state: LinkState?) {
        saved = state?.encode()
    }
}
