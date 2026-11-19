#!/usr/bin/env bash
# Run the instrumented (device owner) tests against a running emulator.
#
# Needs: ANDROID_HOME set, adb on PATH or under ANDROID_HOME, and exactly one
# emulator booted from an AOSP image without Google services (such an image
# has no accounts, so the dev build can be made device owner directly).
# The emulator needs network access: setting Private DNS checks the resolver.
#
# This installs the DEV build and makes it device owner. Never point it at a
# real phone; it refuses anything that is not an emulator.
set -euo pipefail
cd "$(dirname "$0")/../android"

: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
PATH="$ANDROID_HOME/platform-tools:$PATH"

APP=dev.t342.quitlock.dev
ADMIN="$APP/dev.t342.quitlock.QuitLockAdminReceiver"
RUNNER="$APP.test/androidx.test.runner.AndroidJUnitRunner"

if [ "$(adb shell getprop ro.kernel.qemu | tr -d '\r')" != 1 ] &&
   [ "$(adb shell getprop ro.boot.qemu | tr -d '\r')" != 1 ]; then
    echo "The connected device is not an emulator. Refusing." >&2
    exit 1
fi

# Start clean: drop ownership left by an interrupted run, then the apps.
adb shell dpm remove-active-admin "$ADMIN" >/dev/null 2>&1 || true
adb uninstall "$APP.test" >/dev/null 2>&1 || true
adb uninstall "$APP" >/dev/null 2>&1 || true

./gradlew --quiet :app:assembleDebug :app:assembleDebugAndroidTest \
    :testapps:browser:assembleDebug :testapps:plain:assembleDebug :testapps:hidden:assembleDebug
# Code-free apps the app-rules tests install through the shell.
adb shell rm -rf /data/local/tmp/quitlock-testapps
adb shell mkdir -p /data/local/tmp/quitlock-testapps
for app in browser plain hidden; do
    adb push "testapps/$app/build/outputs/apk/debug/$app-debug.apk" "/data/local/tmp/quitlock-testapps/$app.apk" >/dev/null
    adb uninstall "dev.t342.quitlock.testapp.$app" >/dev/null 2>&1 || true
done
adb install -t -r app/build/outputs/apk/debug/app-debug.apk
adb install -t -r app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk
adb shell dpm set-device-owner "$ADMIN"
# What the user agrees to in a system dialog before arming. Tests with a
# shell grant it again; the detached one relies on this.
adb shell cmd deviceidle whitelist "+$APP" >/dev/null

# `am instrument` exits 0 even when tests fail, so read its report.
run() {
    local out
    out=$(adb shell am instrument -w -e class "$1" "$RUNNER" | tr -d '\r')
    echo "$out"
    echo "$out" | grep -q '^OK (' || { echo "FAILED: $1" >&2; return 1; }
}

# A test that turns adb off cannot report through adb. It is started
# detached and leaves one PASS or FAIL line in logcat.
run_detached() {
    adb logcat -c
    adb shell am instrument -e class "$1" "$RUNNER" >/dev/null
    sleep 12
    adb wait-for-device
    local line
    line=$(adb logcat -d -s QuitLockTest | grep -E 'QuitLockTest: (PASS|FAIL)' | tail -1 | tr -d '\r')
    echo "$1: ${line#*QuitLockTest: }"
    echo "$line" | grep -q 'QuitLockTest: PASS' || { echo "FAILED: $1" >&2; return 1; }
}

status=0
run dev.t342.quitlock.ArmTest || status=1
run dev.t342.quitlock.PolicyTest || status=1
run dev.t342.quitlock.PendingTest || status=1
run dev.t342.quitlock.SessionTest || status=1
run dev.t342.quitlock.UpdateTest || status=1
run dev.t342.quitlock.AppRulesTest || status=1
run dev.t342.quitlock.SecretPadTest || status=1
run dev.t342.quitlock.TamperTest || status=1
run dev.t342.quitlock.StateStoreTest || status=1
run_detached dev.t342.quitlock.AdbLockTest || status=1
# These give up device owner, so each runs alone, last.
run dev.t342.quitlock.RemovalTest || status=1
adb shell dpm set-device-owner "$ADMIN" >/dev/null
run dev.t342.quitlock.InterruptedRemovalTest || status=1
adb shell dpm set-device-owner "$ADMIN" >/dev/null
run dev.t342.quitlock.ExitTest || status=1

if adb shell dpm list-owners 2>/dev/null | grep -q "$APP"; then
    if [ "$status" -eq 0 ]; then
        echo "FAILED: the app is still device owner after the removal tests" >&2
        status=1
    fi
    adb shell dpm remove-active-admin "$ADMIN" >/dev/null 2>&1 || true
fi
adb uninstall "$APP.test" >/dev/null 2>&1 || true
adb uninstall "$APP" >/dev/null 2>&1 || true

[ "$status" -eq 0 ] && echo "Instrumented tests passed."
exit "$status"
