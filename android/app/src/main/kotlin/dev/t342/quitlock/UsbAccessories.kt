package dev.t342.quitlock

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.usb.UsbAccessory
import android.hardware.usb.UsbManager
import android.os.Build
import android.os.ParcelFileDescriptor
import dev.t342.quitlock.core.AccessoryLink
import java.io.FileInputStream
import java.io.FileOutputStream
import java.io.IOException

/**
 * The QuitLock CLI as a USB accessory (Android Open Accessory): the session
 * transport that needs no adb (docs/src/design/sessions.md).
 *
 * The CLI switches the phone into accessory mode and names itself with
 * [MANUFACTURER] and [MODEL]. The first time, Android asks which app should
 * handle it; choosing QuitLock with "Always" grants the permission for good
 * (res/xml/accessory_filter.xml). Otherwise the app asks for permission when
 * a session needs the accessory.
 *
 * The accessory is opened only for a session, and then kept open until the
 * cable goes: see [AccessoryLink] for why.
 */
class UsbAccessories(
    context: Context,
    private val onLink: (AccessoryLink) -> Unit,
    /** A link ended (cable out, or USB reconfigured when adb was switched). Called on the link's thread. */
    private val onEnded: () -> Unit,
) {
    private val appContext = context.applicationContext
    private val usb: UsbManager? = appContext.getSystemService(UsbManager::class.java)
    private var link: AccessoryLink? = null
    private var asked = false

    private val permissionReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.getBooleanExtra(UsbManager.EXTRA_PERMISSION_GRANTED, false)) current(ask = false)?.let(onLink)
        }
    }

    init {
        val filter = IntentFilter(ACTION_PERMISSION)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            appContext.registerReceiver(permissionReceiver, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            @Suppress("UnspecifiedRegisterReceiverFlag") // Before API 33 there is no flag; the action is the app's own.
            appContext.registerReceiver(permissionReceiver, filter)
        }
    }

    /**
     * The open link, opening it if the CLI's accessory is attached and the
     * app may use it. With [ask], asks the user for permission when it may
     * not (once per attachment); the link then arrives through onLink.
     */
    @Synchronized
    fun current(ask: Boolean): AccessoryLink? {
        link?.takeIf { it.isOpen }?.let { return it }
        link = null
        val manager = usb ?: return null
        val accessory = manager.accessoryList?.firstOrNull(::isCli)
        if (accessory == null) {
            asked = false
            return null
        }
        if (!manager.hasPermission(accessory)) {
            if (ask && !asked) {
                asked = true
                manager.requestPermission(accessory, permissionIntent())
            }
            return null
        }
        val fd: ParcelFileDescriptor = try {
            manager.openAccessory(accessory)
        } catch (e: RuntimeException) {
            // Refused, or detached between the list and here.
            null
        } ?: return null
        val opened = AccessoryLink(FileInputStream(fd.fileDescriptor), FileOutputStream(fd.fileDescriptor)) {
            try {
                fd.close()
            } catch (e: IOException) {
                // Already closed.
            }
            onEnded()
        }
        opened.start()
        link = opened
        return opened
    }

    private fun permissionIntent(): PendingIntent {
        val intent = Intent(ACTION_PERMISSION).setPackage(appContext.packageName)
        // Mutable: the system adds the result as extras. Explicit, so nothing else can receive it.
        val flags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
        return PendingIntent.getBroadcast(appContext, 0, intent, flags or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    companion object {
        /** What the CLI calls itself (cli/src/aoa.rs). Matched by res/xml/accessory_filter.xml too. */
        const val MANUFACTURER = "QuitLock"
        const val MODEL = "QuitLock CLI"

        private const val ACTION_PERMISSION = "dev.t342.quitlock.USB_PERMISSION"

        fun isCli(accessory: UsbAccessory) = accessory.manufacturer == MANUFACTURER && accessory.model == MODEL
    }
}
