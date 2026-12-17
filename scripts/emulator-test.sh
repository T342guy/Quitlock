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

APP=org.quitlock.dev
ADMIN="$APP/org.quitlock.QuitLockAdminReceiver"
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
    adb uninstall "org.quitlock.testapp.$app" >/dev/null 2>&1 || true
done
adb install -t -r app/build/outputs/apk/debug/app-debug.apk
adb install -t -r app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk
if ! adb shell dpm set-device-owner "$ADMIN"; then
    # Android refuses while any account or extra user is on the device:
    # name what is there, so the log says why.
    echo "Users and accounts on the emulator:" >&2
    adb shell pm list users >&2 || true
    adb shell dumpsys account | grep -E 'Accounts:|Account \{|User UserInfo' >&2 || true
    exit 1
fi
# What the user agrees to in a system dialog before arming. Tests with a
# shell grant it again; the detached one relies on this.
adb shell cmd deviceidle whitelist "+$APP" >/dev/null

# A class that hangs is cut off after 15 minutes, so the rest still run.
limit=()
command -v timeout >/dev/null && limit=(timeout 900)

# `am instrument` exits 0 even when tests fail, so read its report. Its
# output is shown as it comes, so the log names a class that hangs, and
# kept in a file to read after: not /dev/stderr, which cannot be opened
# when it is a socket, as on GitHub's runners.
run() {
    local file out
    file=$(mktemp)
    echo "== $1"
    ${limit[@]+"${limit[@]}"} adb shell am instrument -w -e class "$1" "$RUNNER" | tee "$file" || true
    out=$(tr -d '\r' <"$file")
    rm -f "$file"
    echo "$out" | grep -q '^OK (' && return 0
    if ! echo "$out" | grep -qE '^(FAILURES!!!|Tests run:)'; then
        echo "FAILED: $1 gave no report: it hung past the limit, or the emulator stopped answering" >&2
    else
        echo "FAILED: $1" >&2
    fi
    return 1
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

# The network first: without the DNS filter every network test would fail
# in turn, for one reason that is not the app's.
if ! run org.quitlock.NetworkReadyTest; then
    echo "The emulator cannot reach the DNS filter's Private DNS port; the device tests need it. Not running them." >&2
    exit 1
fi

status=0
run org.quitlock.ArmTest || status=1
run org.quitlock.PolicyTest || status=1
run org.quitlock.PendingTest || status=1
run org.quitlock.PartnersTest || status=1
run org.quitlock.LinksTest || status=1
run org.quitlock.UpdateTest || status=1
run org.quitlock.AppRulesTest || status=1
run org.quitlock.SecretPadTest || status=1
run org.quitlock.TamperTest || status=1
run org.quitlock.StateStoreTest || status=1
run_detached org.quitlock.AdbLockTest || status=1
# These give up device owner, so each runs alone, last.
# A removal test that failed leaves the app as owner, so setting it again
# fails too; that must not stop the rest, nor the cleanup below.
run org.quitlock.RemovalTest || status=1
adb shell dpm set-device-owner "$ADMIN" >/dev/null || status=1
run org.quitlock.InterruptedRemovalTest || status=1
adb shell dpm set-device-owner "$ADMIN" >/dev/null || status=1
run org.quitlock.ExitTest || status=1

# dumpsys, not `dpm list-owners`, which API 29 does not have (platform facts).
# Only the line after "Device Owner:" counts: an active admin is listed too.
owners=$(adb shell dumpsys device_policy 2>/dev/null || true)
if awk -v app="{$APP/" '/Device Owner:/ { getline; if (index($0, app)) found = 1 } END { exit !found }' <<<"$owners"; then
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
