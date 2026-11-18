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
}
