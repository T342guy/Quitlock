package org.quitlock

import android.app.Activity
import android.hardware.usb.UsbAccessory
import android.hardware.usb.UsbManager
import android.os.Build
import android.os.Bundle

/**
 * Android starts this, with no screen of its own, when the QuitLock CLI is
 * plugged in as a USB accessory (res/xml/accessory_filter.xml). Being
 * started this way grants the app the accessory; the first time Android
 * asks, and "Always" makes it ask no more. It hands the accessory to
 * [Links] and finishes at once, so the phone stays on whatever screen it was.
 */
class AccessoryActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val accessory: UsbAccessory? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            intent?.getParcelableExtra(UsbManager.EXTRA_ACCESSORY, UsbAccessory::class.java)
        } else {
            @Suppress("DEPRECATION")
            intent?.getParcelableExtra(UsbManager.EXTRA_ACCESSORY)
        }
        val app = applicationContext
        // Opening the accessory waits on the system: not on the main thread.
        Crashes.thread("quitlock-accessory-open") { Links.get(app).accessory(accessory) }.start()
        finish()
    }
}
