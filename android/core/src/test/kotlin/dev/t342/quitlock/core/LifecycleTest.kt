package dev.t342.quitlock.core

import kotlin.test.Test
import kotlin.test.assertEquals

class LifecycleTest {
    @Test
    fun notOwnerWinsOverArmedFlag() {
        assertEquals(Lifecycle.NOT_OWNER, Lifecycle.resolve(isDeviceOwner = false, armedFlag = false))
        assertEquals(Lifecycle.NOT_OWNER, Lifecycle.resolve(isDeviceOwner = false, armedFlag = true))
    }

    @Test
    fun ownerIsUnarmedUntilArmed() {
        assertEquals(Lifecycle.UNARMED, Lifecycle.resolve(isDeviceOwner = true, armedFlag = false))
        assertEquals(Lifecycle.ARMED, Lifecycle.resolve(isDeviceOwner = true, armedFlag = true))
    }

    @Test
    fun setupStageSaysHowFarSetupGot() {
        val enrolled = Enrolment(ownerKeys = listOf(Bytes(ByteArray(32))), config = Json.Obj(emptyMap()))
        val keysOnly = Enrolment(ownerKeys = listOf(Bytes(ByteArray(32))))
        assertEquals(SetupStage.NOT_OWNER, SetupStage.of(Lifecycle.NOT_OWNER, enrolled))
        assertEquals(SetupStage.NO_KEYS, SetupStage.of(Lifecycle.UNARMED, Enrolment()))
        assertEquals(SetupStage.NO_KEYS, SetupStage.of(Lifecycle.UNARMED, keysOnly))
        assertEquals(SetupStage.READY, SetupStage.of(Lifecycle.UNARMED, enrolled))
        // A dev build may arm with nothing enrolled; armed is armed.
        assertEquals(SetupStage.ARMED, SetupStage.of(Lifecycle.ARMED, Enrolment()))
    }
}
