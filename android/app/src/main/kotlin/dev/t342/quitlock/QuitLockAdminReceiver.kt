package dev.t342.quitlock

import android.app.admin.DeviceAdminReceiver

/**
 * The component that holds device owner status. It has no behaviour of its
 * own; policy is applied by [Enforcer].
 */
class QuitLockAdminReceiver : DeviceAdminReceiver()
