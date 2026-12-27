package org.quitlock

import android.content.Intent
import android.os.Build
import android.os.SystemClock
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.quitlock.core.Bytes
import org.quitlock.core.Config
import org.quitlock.core.Enrolment
import org.quitlock.core.FrameType
import org.quitlock.core.Json
import org.quitlock.core.WIFI_PORT
import org.quitlock.core.WifiProbe
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.NetworkInterface
import java.net.Socket
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec

/** The Wi-Fi link (docs/src/protocol/wifi.md) over real sockets: who is served, and when the phone listens at all. */
@RunWith(AndroidJUnit4::class)
class WifiTest {
    private val deviceId = Bytes(ByteArray(16) { 7 })
    private val owner = TestSigner("wifi test owner")
    private val links get() = Links.get(Device.context)

    @Before
    fun setUp() {
        Device.resetToUnarmed()
        WifiStore(Device.context).clear()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.CINNAMON_BUN) {
            // What the user agrees to in Android's dialog.
            InstrumentationRegistry.getInstrumentation().uiAutomation.grantRuntimePermission(Device.context.packageName, WifiListener.PERMISSION)
        }
        enrol(wifi = true)
    }

    @After
    fun tearDown() {
        if (Device.isOwner) Device.resetToUnarmed()
        WifiStore(Device.context).clear()
    }

    private fun enrol(wifi: Boolean) = StateStore(Device.context).save(
        Enrolment(deviceId = deviceId, ownerKeys = listOf(owner.publicKey), config = Config.DEFAULT.copy(wifi = wifi).toJson())
    )

    private fun withQuitLockOpen(block: () -> Unit) =
        ActivityScenario.launch<MainActivity>(Intent(Device.context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)).use { block() }

    /** Waits until the phone listens, and returns where. */
    private fun address(of: WifiListener = links.wifi): InetAddress {
        OnScreen.until("listening on Wi-Fi") { of.state is WifiListener.State.Listening }
        // With a port behind it when another listener has the usual one.
        return InetAddress.getByName((of.state as WifiListener.State.Listening).addresses.first().substringBefore(':'))
    }

    private fun computer(signer: TestSigner = owner) = WifiComputer(address(), WIFI_PORT, signer, deviceId)

    private fun reason(frame: Pair<FrameType, Json.Obj>?): String {
        assertEquals(FrameType.BYE, frame?.first)
        return (frame!!.second["reason"] as Json.Str).value
    }

    @Test
    fun aComputerWithACertificateIsServedUntilItIsForgotten() = withQuitLockOpen {
        val at = address().hostAddress!!
        OnScreen.until("the address on the main screen") { OnScreen.hasStart(OnScreen.string(R.string.wifi_listening).substringBefore("%")) }
        computer().use {
            val phoneKey = it.link()
            val (type, hello) = it.next()!!
            assertEquals(FrameType.HELLO, type)
            assertEquals("the key a computer learns over USB is the one it meets here ($at)", Json.Str(phoneKey.toHex()), hello["wifi_key"])
            assertEquals(FrameType.RESPONSE, it.ask("status")?.first)
            OnScreen.waitFor(OnScreen.string(R.string.computer_connected))

            links.forgetWifiComputers()
            // Closed at once; a phone that answered would say not_linked.
            assertNull(runCatching { it.ask("status") }.getOrNull())
        }
        // A certificate made after that is welcome again.
        SystemClock.sleep(5)
        computer().use {
            it.link()
            assertEquals(FrameType.HELLO, it.next()?.first)
        }
    }

    @Test
    fun aStrangerLearnsNothing() = withQuitLockOpen {
        computer(TestSigner("a key this phone does not know")).use {
            it.link()
            assertEquals("not_linked", reason(it.next()))
            assertNull(it.next())
        }
        assertFalse("a stranger must not show as a connected computer", links.connected)
    }

    private fun tag(id: Bytes, message: ByteArray) =
        Mac.getInstance("HmacSHA256").run { init(SecretKeySpec(id.toByteArray(), algorithm)); doFinal(message) }.copyOf(16)

    @Test
    fun onlyAProbeForThisPhoneIsAnswered() = withQuitLockOpen {
        val at = address()
        val network = NetworkInterface.getByInetAddress(at).interfaceAddresses.first { it.address == at }.broadcast
        DatagramSocket(InetSocketAddress(at, 0)).use { socket ->
            socket.broadcast = true
            socket.soTimeout = 1_500
            fun ask(id: Bytes, to: InetAddress): ByteArray? {
                val nonce = ByteArray(16).also(java.security.SecureRandom()::nextBytes)
                val probe = "QLP1".toByteArray() + nonce + tag(id, "probe".toByteArray() + nonce)
                socket.send(DatagramPacket(probe, probe.size, to, WIFI_PORT))
                val answer = DatagramPacket(ByteArray(64), 64)
                val got = runCatching { socket.receive(answer) }.isSuccess
                if (got) assertTrue(answer.data.copyOf(answer.length).contentEquals(WifiProbe.reply(id, Bytes(nonce), WIFI_PORT)))
                return if (got) answer.data.copyOf(answer.length) else null
            }
            assertNotNull("a probe to its address", ask(deviceId, at))
            assertNotNull("a probe to everyone on its network", ask(deviceId, network))
            assertNull("a probe for another phone", ask(Bytes(ByteArray(16) { 8 }), at))
        }
    }

    @Test
    fun nothingListensWhenItIsOff() = withQuitLockOpen {
        val at = address()
        enrol(wifi = false)
        OnScreen.until("off") { links.wifi.state == WifiListener.State.Off }
        val refused = runCatching { Socket().use { it.connect(InetSocketAddress(at, WIFI_PORT), 2_000) } }
        assertTrue("$refused", refused.exceptionOrNull() is java.net.ConnectException)
    }

    private fun statusSaysOn() = links.backend.request("status", Json.Obj(emptyMap()))!!["wifi"] == Json.Bool(true)

    /** At once either way, with no key, no PIN and no delay, and the phone's config stays as it is. */
    @Test
    fun theSwitchInSettingsTurnsItOnAndOff() {
        enrol(wifi = false)
        val before = StateStore(Device.context).load().config
        assertFalse(statusSaysOn())
        ActivityScenario.launch<SettingsActivity>(Intent(Device.context, SettingsActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)).use {
            OnScreen.openTab(R.string.settings_tab_extras)
            // Read from the phone, and not only laid out.
            OnScreen.waitFor(OnScreen.string(R.string.group_settings_detail))
            val row = OnScreen.string(R.string.setting_wifi)
            OnScreen.tapRow(row)
            OnScreen.until("switched on") { OnScreen.switchedOn(row) }
            assertTrue(statusSaysOn())
            address()
            OnScreen.waitFor(OnScreen.string(R.string.settings_wifi_forget))
            OnScreen.tapRow(row)
            OnScreen.until("switched off") { !OnScreen.switchedOn(row) }
            OnScreen.until("off") { links.wifi.state == WifiListener.State.Off }
            assertFalse(statusSaysOn())
        }
        assertEquals(before, StateStore(Device.context).load().config)
    }

    /**
     * A phone on 1.0.0-rc5 keeps what its config said, and a computer of that
     * version can still turn it on and off; any other change leaves the
     * switch where the phone's holder put it.
     */
    @Test
    fun aConfigMovesTheSwitchOnlyWhenItChangesWifiItself() {
        assertTrue("on in the config a phone was updated with", links.wifiOn)
        links.turnWifi(false)
        assertFalse(links.wifiOn)
        StateStore(Device.context).run { save(load().copy(config = Config.DEFAULT.copy(wifi = true, appBlocklist = setOf("com.example.app")).toJson())) }
        assertFalse("another setting changed", links.wifiOn)
        links.turnWifi(true)
        enrol(wifi = false)
        assertFalse("a computer turned it off", links.wifiOn)
        enrol(wifi = true)
        assertTrue("and on again", links.wifiOn)
    }

    @Test
    fun itStopsAWhileAfterQuitLockIsLeft() {
        var on = true
        val listener = WifiListener(Device.context, { on }, links.wifiIdentity, links.backend, { it() }, lingerMs = 300) {}
        try {
            listener.screenShown()
            address(listener)
            assertFalse(listener.lingering)
            listener.screenHidden()
            assertTrue("still listening for a moment, so the app must be kept running", listener.lingering)
            OnScreen.until("stopped") { listener.state == WifiListener.State.Off }
            assertFalse(listener.lingering)
        } finally {
            on = false
        }
    }

    /** Someone who sends a byte now and then must not hold one of the few places for long. */
    @Test
    fun aHandshakeThatDawdlesIsCutOff() = withQuitLockOpen {
        val at = address()
        Socket(at, WIFI_PORT).use { socket ->
            val started = SystemClock.elapsedRealtime()
            socket.soTimeout = 20_000
            // The length of the first message, then its bytes one at a time.
            socket.outputStream.write(byteArrayOf(0, 32))
            Thread {
                runCatching { repeat(20) { SystemClock.sleep(1_000); socket.outputStream.write(1) } }
            }.start()
            assertTrue("closed", runCatching { socket.inputStream.read() }.getOrDefault(-1) < 0)
            val took = SystemClock.elapsedRealtime() - started
            assertTrue("after $took ms", took in 8_000..14_000)
        }
    }

    /** What a removal leaves: no key, and nobody to serve. */
    @Test
    fun aRemovedPhoneHasANewKey() {
        val before = WifiStore(Device.context).publicKey()
        assertEquals(before, WifiStore(Device.context).publicKey())
        WifiStore(Device.context).clear()
        assertNotEquals(before, WifiStore(Device.context).publicKey())
    }
}
