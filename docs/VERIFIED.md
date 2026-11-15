# Verified platform facts

`QUITLOCK_SPEC.md` section 16 lists assumptions that must be checked against current Android and Chrome documentation before the code relies on them. This file records the result for each: what was checked, where, when, and what was found.

Each item is checked in the milestone that first depends on it. Details for checked items are under Findings.

| # | Assumption | Needed by milestone | Status |
|---|---|---|---|
| 1 | `clearDeviceOwnerApp` still works for a non-test device owner | 1 | **Confirmed** on API 36 and API 29 emulators; see below |
| 2 | Chrome policy names, types and Android support | 4 | Not yet checked |
| 3 | How to learn about new installs reliably | 6 | Not yet checked |
| 4 | Package visibility for listing apps and resolving browser intents | 6 | Not yet checked |
| 5 | Installer-source API per API level; Play and F-Droid package names; adb installs | 6 | Not yet checked |
| 6 | Device owner can install an APK without a user prompt | 9 | Not yet checked |
| 7 | `DISALLOW_CONFIG_VPN` stops installed VPN apps connecting | 4 | Documentation read; see below. Not yet tested |
| 8 | Automatic-time API at API 29 versus 30 and later | 4 | Not yet checked |
| 9 | API level of the Private Space restriction | 4 | **API 35**; see below |
| 10 | Ed25519 verification library for Android API 29 and later | 2 | **Chosen: Bouncy Castle**; see below |
| 11 | Output formats of `dumpsys account`, `pm list users`, `dumpsys device_policy` | 7 | Not yet checked |
| 12 | Private DNS call with unaffiliated users or profiles; result codes | 1 | **Works only with the INTERNET permission**; see below |
| 13 | Device owner can toggle adb with no developer-options step | 3 | **Confirmed** on API 36 and API 29 emulators; see below |
| 14 | adb authorisation survives adb being switched off and on | 3 | Cannot be checked on an emulator; on the manual checklist |
| 15 | App-local socket reachable through adb forwarding; peer is checkable as shell | 3 | **Confirmed** on the API 36 emulator, partly on API 29; see below |
| 16 | What an adb shell can change against a device owner | 3, 9 | Not yet checked |
| 17 | Where adb can push a file the system file picker can see | 3 | **Confirmed** on the API 36 emulator; see below |

## Findings

### 1. `clearDeviceOwnerApp` (checked 2026-11-14)

- Documentation ([DevicePolicyManager reference](https://developer.android.com/reference/android/app/admin/DevicePolicyManager#clearDeviceOwnerApp(java.lang.String))): deprecated since API 26, described as "expected to be used for testing purposes only". It is still present and no restriction to test-only apps is stated. The reference also says clearing policies afterwards is "a best-effort process and some other policies will still remain in place", which is why teardown undoes every policy itself before calling it (invariant 11).
- Experiment: a debug-signed build **without** `android:testOnly` was made device owner on AOSP emulators and `RemovalTest` was run. The call succeeded and `dpm list-owners` reported no owners afterwards.
- Not checked: real devices from any manufacturer. This goes on the manual checklist.

### 12. Setting Private DNS (checked 2026-11-14)

The spec (section 5.1) says to call `setGlobalPrivateDnsModeSpecifiedHost` and check its result code.

What the reference documents: the result codes `PRIVATE_DNS_SET_NO_ERROR` (0), `PRIVATE_DNS_SET_ERROR_HOST_NOT_SERVING` (1), `PRIVATE_DNS_SET_ERROR_FAILURE_SETTING` (2); that the call blocks on "a connectivity check to the resolver"; and that it fails when unaffiliated secondary users or profiles exist.

What it does not say, found by experiment on the API 36 emulator:

- **The connectivity check runs inside the calling app's own process** (`android.net.PrivateDnsConnectivityChecker`, called from `DevicePolicyManager`, seen in a stack trace). Without the INTERNET permission the app cannot open a socket, the check fails with `EPERM`, and the call returns `HOST_NOT_SERVING` every time without reaching the system service.
- This contradicted invariant 4 as first written (no INTERNET). **Decision by the project owner, 2026-11-14: the app holds INTERNET for this one call**, and invariant 4 was amended. `scripts/check-invariants.sh` now enforces an exact list of permissions and the absence of networking code instead.
- With an unaffiliated secondary user present, `setGlobalPrivateDnsModeOpportunistic` throws `SecurityException` ("operation not allowed when device has unaffiliated users") rather than returning code 2. The code treats an exception from either call as a failure.

How the code uses it:

- **Arming** uses the documented call only. No network, or a host that does not serve DNS over TLS, means arming is refused and nothing is left applied (`ArmTest.armIsRefusedWhenTheResolverCannotBeReached`).
- **Self-check repair** tries the documented call, and if that fails writes the settings `private_dns_specifier` and `private_dns_mode` directly with `DevicePolicyManager.setGlobalSetting`, which makes no connectivity check. So a drifted setting is restored even offline (`ArmTest.selfCheckRestoresDnsEvenWhenOffline`).
- **Teardown** uses `setGlobalPrivateDnsModeOpportunistic`, with the same direct write as fallback so that extra users cannot block removal.

About the fallback: the `setGlobalSetting` reference lists the settings it supports and these two are not among them. The system accepted them on the API 29 and API 36 emulators, including with an unaffiliated user present, but this is undocumented and a future Android version or a manufacturer build could refuse it. If it is refused, the self-check reports that it could not re-apply the setting.

Also observed with the filter in place (API 36 emulator): a domain in the blocked category stopped resolving and an ordinary domain still resolved.

Not checked: real devices; teardown with an unaffiliated user present was tested with the earlier settings-only code, not re-run since the documented call was put first.

### 13. Device owner switching adb on and off (checked 2026-11-14)

- Documentation: the `setGlobalSetting` reference lists `Settings.Global.ADB_ENABLED` as supported and says to use it "to turn adb on", with `UserManager.DISALLOW_DEBUGGING_FEATURES` to stop the user enabling it. The restriction's own entry says that set by a device owner "it disables debugging features altogether, including USB debugging".
- Experiment (`AdbLockTest`): arming set `adb_enabled` to 0 with the restriction on, and the host lost its adb connection. Opening a session cleared the restriction and set `adb_enabled` to 1; closing it, and the time limit, reversed that. No developer-options step was involved. Setting adb on by hand while no session was open was caught and reversed by the self-check.
- Not checked: a real phone, where developer options may additionally have to be enabled once for adb to start. This goes on the manual checklist.

### 14. adb authorisation surviving an off/on cycle

The AOSP emulator images have `ro.adb.secure=0`, so there is no authorisation to lose. This can only be checked on a real phone.

### 15. Session socket through adb (checked 2026-11-14)

- An abstract-namespace `LocalServerSocket` in the app is reachable with `adb forward tcp:0 localabstract:<name>`; `tcp:0` makes adb pick a free port and print it.
- `LocalSocket.getPeerCredentials()` reports UID 2000 (shell) for a connection that arrives through adb: the CLI completed sessions against the API 36 emulator with the check in force. A connection from the app's own UID is refused (`SessionTest`, API 36 and API 29).
- On API 29 the full path through adb was not exercised with the CLI; only the listening socket, the refusal of a non-shell peer, and that `adb shell` runs as UID 2000 there.
- Closing a `LocalServerSocket` does not wake a thread blocked in `accept()`; the app wakes it with a throwaway connection.

### 17. Getting a bundle file to the file picker (checked 2026-11-14)

A file pushed with `adb push <file> /sdcard/Download/` appears under Downloads in the system file picker opened by `ACTION_OPEN_DOCUMENT`, and importing it worked. It did not appear under Recent. Checked on API 36 only.

## Other findings

- **`am force-stop` does not stop a device owner app.** Seen on the API 36 emulator. Relevant to item 16.
- **`ACTION_DELETE` for the app's own package needs `REQUEST_DELETE_PACKAGES`.** Without it the system uninstaller refuses silently. The app declares it; the user still confirms in the system prompt.
- **The API 37.0 AOSP emulator image (revision 6) does not boot:** `system_server` crashes in a loop in `AdvancedProtectionService`. Device tests run on API 36 and API 29 instead.
