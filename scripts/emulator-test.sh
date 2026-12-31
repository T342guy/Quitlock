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
#
# A class that fails is run once more; passing then is a pass with a
# "flaky" warning (docs/src/dev/testing.md). Each try's output, and for a
# failed one its logcat, device policy state and screen, are kept in
# android/build/device-tests/, in a folder RUN_NAME if that is set. A run
# that got through every class leaves a file "finished" there; one stopped by
# the emulator or its network does not. On GitHub, failures are annotations
# on the run page and the job summary has a table of classes.
set -euo pipefail
cd "$(dirname "$0")/../android"
source ../scripts/lib/device-tests.sh

case ${RUN_NAME:-} in *[!a-z0-9-]*) echo "RUN_NAME: a-z, 0-9 and - only" >&2; exit 1 ;; esac

: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
PATH="$ANDROID_HOME/platform-tools:$PATH"

APP=org.quitlock.dev
ADMIN="$APP/org.quitlock.QuitLockAdminReceiver"
RUNNER="$APP.test/androidx.test.runner.AndroidJUnitRunner"
REPORTS=build/device-tests${RUN_NAME:+/$RUN_NAME}

if [ "$(adb shell getprop ro.kernel.qemu | tr -d '\r')" != 1 ] &&
   [ "$(adb shell getprop ro.boot.qemu | tr -d '\r')" != 1 ]; then
    echo "The connected device is not an emulator. Refusing." >&2
    exit 1
fi

rm -rf "$REPORTS"
mkdir -p "$REPORTS"
trap write_summary EXIT
wait_ready
API_LEVEL=$(adb shell getprop ro.build.version.sdk | tr -d '\r')
echo "Emulator ready: API $API_LEVEL"
fix_app_memory

# Start clean: drop ownership left by an interrupted run, then the apps.
adb shell dpm remove-active-admin "$ADMIN" >/dev/null 2>&1 || true
adb uninstall "$APP.test" >/dev/null 2>&1 || true
adb uninstall "$APP" >/dev/null 2>&1 || true

./gradlew --quiet :app:assembleDebug :app:assembleDebugAndroidTest \
    :testapps:browser:assembleDebug :testapps:plain:assembleDebug :testapps:hidden:assembleDebug \
    :testapps:vpn:assembleDebug :testapps:tabs:assembleDebug :testapps:torbrowser:assembleDebug \
    :testapps:keyboard:assembleDebug :testapps:pages:assembleDebug
# Small apps the tests install through the shell.
adb shell rm -rf /data/local/tmp/quitlock-testapps
adb shell mkdir -p /data/local/tmp/quitlock-testapps
for app in browser plain hidden vpn tabs torbrowser keyboard pages; do
    adb push "testapps/$app/build/outputs/apk/debug/$app-debug.apk" "/data/local/tmp/quitlock-testapps/$app.apk" >/dev/null
    adb uninstall "org.quitlock.testapp.$app" >/dev/null 2>&1 || true
done
adb install -t -r app/build/outputs/apk/debug/app-debug.apk
adb install -t -r app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk
set_owner || exit 1
echo "The dev build is device owner."
# What the user agrees to in a system dialog before arming. Tests with a
# shell grant it again; the detached one relies on this.
adb shell cmd deviceidle whitelist "+$APP" >/dev/null

# The network first: without the DNS filter every network test would fail
# in turn, for one reason that is not the app's.
if ! run_class org.quitlock.NetworkReadyTest; then
    give_up "The emulator's network is not ready: $WHY"
fi

status=0
for class in ArmTest ArmScreenTest PolicyTest PendingTest PartnersTest LinksTest UpdateTest \
    AppRulesTest AppPagesTest SecretPadTest BlockServiceTest ChooseAppsTest HomeScreenTest TamperTest StateStoreTest LogsTest AppIconTest UpdateReminderTest GroupTest WifiTest ScreenLockTest; do
    run_class "org.quitlock.$class" || status=1
done
run_class org.quitlock.AdbLockTest 2 try_detached || status=1
# These give up device owner, so each runs alone, last, and is not tried
# again: a second try would start from wherever the first left the phone.
# One that failed may leave the app as owner; set_owner then has nothing
# to do, and the rest still run, as does the cleanup below.
run_class org.quitlock.RemovalTest 1 || status=1
set_owner || status=1
run_class org.quitlock.InterruptedRemovalTest 1 || status=1
set_owner || status=1
run_class org.quitlock.GroupRemovalTest 1 || status=1
set_owner || status=1
run_class org.quitlock.ExitTest 1 || status=1

if is_owner; then
    if [ "$status" -eq 0 ]; then
        annotate error "Device owner" "The app is still device owner after the removal tests."
        status=1
    fi
    adb shell dpm remove-active-admin "$ADMIN" >/dev/null 2>&1 || true
fi
adb uninstall "$APP.test" >/dev/null 2>&1 || true
adb uninstall "$APP" >/dev/null 2>&1 || true

echo "status $status" >"$REPORTS/finished"
[ "$status" -eq 0 ] && echo "Instrumented tests passed."
exit "$status"
