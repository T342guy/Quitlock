package org.quitlock

import android.os.UserManager
import android.provider.Settings
import android.util.Log
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The release behaviour: adb off while armed, on only while allowed on the phone (a debugging window).
 *
 * This turns adb off, which cuts the connection the test runner reports
 * through. So it must be started detached (`am instrument` without -w) and it
 * reports through logcat instead: one line tagged QuitLockTest, starting with
 * PASS or FAIL. scripts/emulator-test.sh does this. Whatever happens, adb is
 * switched back on at the end.
 */
@RunWith(AndroidJUnit4::class)
class AdbLockTest {
    private val steps = StringBuilder()

    private fun expect(what: String, condition: Boolean) {
        if (!condition) throw AssertionError(what)
        steps.append(what).append("; ")
    }

    private fun locked() = !Device.adbOn && Device.debuggingLocked
    private fun unlocked() = Device.adbOn && !Device.debuggingLocked

    @Test
    fun adbIsOnOnlyWhileAllowed() {
        var verdict: String
        try {
            Device.resetToUnarmed()
            val core = Device.core(manageAdb = true)
            val enforcer = core.enforcer

            expect("adb on before arming", unlocked())
            expect("arm succeeds", enforcer.arm() == Enforcer.Result.Ok)
            expect("adb off once armed", locked())
            expect("self-check clean", enforcer.selfCheck().isEmpty())

            val window = DebugWindow(Device.context, core, limitOverrideMs = 1500)
            expect("window opens", window.open())
            expect("adb on during the window", unlocked())
            expect("the window's alarm is set", WindowAlarmReceiver.isSet(Device.context))
            expect("self-check leaves an open window alone", enforcer.selfCheck().isEmpty() && unlocked())
            Thread.sleep(3000)
            expect("time limit closed the window", window.remainingMs == null && !DebugWindow.isOpen)
            expect("adb off after time limit", locked())
            expect("the alarm is cancelled with the window", !WindowAlarmReceiver.isSet(Device.context))

            expect("second window opens", window.open())
            expect("adb on in second window", unlocked())
            window.close()
            expect("adb off after turning it off", locked())
            expect("no alarm left after turning it off", !WindowAlarmReceiver.isSet(Device.context))

            // Serving the computer over the USB accessory or a wake-up never touches adb.
            Links.get(Device.context).wake()
            expect("adb stays off while listening", locked())
            expect("self-check clean meanwhile", enforcer.selfCheck().isEmpty() && locked())

            // As if the app had been killed with debugging allowed: adb on, no window known.
            Device.holdingPolicy {
                Device.dpm.clearUserRestriction(Device.admin, UserManager.DISALLOW_DEBUGGING_FEATURES)
                Device.dpm.setGlobalSetting(Device.admin, Settings.Global.ADB_ENABLED, "1")
                expect("drift set up", unlocked())
                expect("self-check reports adb left on", enforcer.selfCheck().size == 1)
            }
            expect("self-check turned adb off", locked())

            verdict = "PASS $steps"
        } catch (e: Throwable) {
            verdict = "FAIL after [$steps]: $e"
        } finally {
            Device.resetToUnarmed()
        }
        Log.i("QuitLockTest", verdict + (if (Device.adbOn) "" else " (WARNING: adb still off)"))
        if (verdict.startsWith("FAIL")) throw AssertionError(verdict)
    }
}
