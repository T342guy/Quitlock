package dev.t342.quitlock

import android.content.Context
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import dev.t342.quitlock.core.Bytes
import dev.t342.quitlock.core.Config
import dev.t342.quitlock.core.Enrolment
import dev.t342.quitlock.core.Json
import dev.t342.quitlock.core.PendingKind

/** Damaged files never stop the app; the backup copy is used first. */
@RunWith(AndroidJUnit4::class)
class StateStoreTest {
    private val context get() = Device.context.createDeviceProtectedStorageContext()
    private fun file(name: String) = context.getSharedPreferences(name, Context.MODE_PRIVATE)
    private val owner = Bytes(ByteArray(32) { 7 })
    private val enrolment = Enrolment(deviceId = Bytes(ByteArray(16) { 1 }), ownerKeys = listOf(owner), lastSeq = 5, config = Config.DEFAULT.toJson())

    @Before
    fun setUp() {
        if (Device.isOwner) Device.resetToUnarmed()
    }

    @After
    fun tearDown() {
        StateStore(Device.context).clearEnrolment()
    }

    @Test
    fun aDamagedFileIsRestoredFromTheBackup() {
        val store = StateStore(Device.context)
        store.save(enrolment)
        file("quitlock_state").edit().putString("owner_keys", "zz").putString("config", "{").commit()

        assertEquals(enrolment, store.load())
        // And the main file was repaired from it.
        assertEquals(owner.toHex(), file("quitlock_state").getString("owner_keys", null))
    }

    @Test
    fun withBothDamagedTheAppStillStartsInStrictMode() {
        val store = StateStore(Device.context)
        store.save(enrolment)
        for (name in listOf("quitlock_state", "quitlock_state_backup")) {
            file(name).edit().putString("people", "[").putString("device_id", "nope").commit()
        }
        val loaded = store.load()
        assertTrue(loaded.damaged)
        assertNull(loaded.deviceId)
        assertEquals(listOf(owner), loaded.ownerKeys)
        // The marker was stored: it lasts until the next enrolment.
        assertTrue(StateStore(Device.context).load().damaged)
    }

    @Test
    fun aCancelledActionNeverComesBackFromTheBackup() {
        val store = StateStore(Device.context)
        val engine = dev.t342.quitlock.core.DelayEngine(store, DeviceClock(Device.context))
        engine.start(PendingKind.EXIT, Json.Obj(emptyMap()), 3_600_000)
        assertTrue(engine.cancel())
        assertNull(store.loadPending())
    }

    @Test
    fun aDamagedCountdownStartsAgainInFull() {
        val store = StateStore(Device.context)
        val engine = dev.t342.quitlock.core.DelayEngine(store, DeviceClock(Device.context))
        engine.start(PendingKind.EXIT, Json.Obj(emptyMap()), 3_600_000)
        file("quitlock_state").edit().putString("pending_remaining_ms", "x").commit()
        val pending = store.loadPending()!!
        assertEquals(PendingKind.EXIT, pending.kind)
        assertEquals(3_600_000, pending.countdown.remainingMs)
        assertFalse(pending.countdown.done)
        engine.cancel()
    }
}
