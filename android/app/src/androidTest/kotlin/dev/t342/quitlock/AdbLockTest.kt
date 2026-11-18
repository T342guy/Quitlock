package dev.t342.quitlock

import android.os.UserManager
import android.provider.Settings
import android.util.Log
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The release behaviour: adb off while armed, on only during a session.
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
    fun adbIsOnOnlyDuringASession() {
        var verdict: String
        try {
            Device.resetToUnarmed()
            val core = Device.core(manageAdb = true)
            val enforcer = core.enforcer

            expect("adb on before arming", unlocked())
            expect("arm succeeds", enforcer.arm() == Enforcer.Result.Ok)
            expect("adb off once armed", locked())
            expect("self-check clean", enforcer.selfCheck().isEmpty())

            val session = SessionManager(Device.context, core, limitOverrideMs = 1500)
            session.open(adb = true)
            expect("adb on during session", unlocked())
            expect("self-check leaves an open session alone", enforcer.selfCheck().isEmpty() && unlocked())
            Thread.sleep(3000)
            expect("time limit closed the session", session.remainingMs == null && !SessionManager.isOpen)
            expect("adb off after time limit", locked())

            session.open(adb = true)
            expect("adb on in second session", unlocked())
            session.close()
            expect("adb off after disconnect", locked())

            // Connect to PC without USB debugging: the session is open, adb stays off.
            session.open(adb = false)
            expect("session open without adb", session.remainingMs != null && !session.usesAdb)
            expect("adb stays off in a USB accessory session", locked())
            expect("self-check clean during it", enforcer.selfCheck().isEmpty() && locked())
            session.close()
            expect("still off after it", locked())

            // As if the app had been killed mid-session: adb on, no session known.
            Device.dpm.clearUserRestriction(Device.admin, UserManager.DISALLOW_DEBUGGING_FEATURES)
            Device.dpm.setGlobalSetting(Device.admin, Settings.Global.ADB_ENABLED, "1")
            expect("drift set up", unlocked())
            expect("self-check reports adb left on", enforcer.selfCheck().size == 1)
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
