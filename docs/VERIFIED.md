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
| 12 | Private DNS call with unaffiliated users or profiles; result codes | 1 | **The call named in the spec cannot be used**; see below |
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

The spec (section 5.1) says to call `setGlobalPrivateDnsModeSpecifiedHost` and check its result code. **That call cannot work in this app.**

- The reference documents the result codes: `PRIVATE_DNS_SET_NO_ERROR` (0), `PRIVATE_DNS_SET_ERROR_HOST_NOT_SERVING` (1), `PRIVATE_DNS_SET_ERROR_FAILURE_SETTING` (2), and says the call fails when unaffiliated secondary users or profiles exist.
- What the reference does not say: the "connectivity check to the resolver" runs inside the calling app's own process (`android.net.PrivateDnsConnectivityChecker`, called from `DevicePolicyManager`, seen in the stack trace). An app without the INTERNET permission cannot open a socket, so the check fails with `EPERM` and the call returns `HOST_NOT_SERVING` every time, without ever reaching the system service. Observed on the API 36 emulator.
- QuitLock must never hold INTERNET (invariant 4), so the call is unusable.

What the code does instead: the device owner writes the two global settings `private_dns_specifier` and `private_dns_mode` with `DevicePolicyManager.setGlobalSetting`, then reads them back to confirm. The system accepted both names on the API 29 and API 36 emulators. **This is undocumented behaviour:** the reference for `setGlobalSetting` lists the settings it supports and these two are not among them, so a future Android version or a manufacturer's build could refuse them. The code handles a refusal (it reports that arming failed and arms nothing), but on such a device QuitLock could not lock DNS at all without the INTERNET permission. Observed on the API 36 emulator: with these two settings in place a domain in the blocked category stops resolving and an ordinary domain still resolves.

Consequences:

- There is no check at arm time that the host really serves DNS over TLS. A wrong host means no name resolution (fails closed, as section 5.1 intends). The CLI, which does have network access, should test the host before sending a config; this is planned for milestone 4.
- Arming no longer needs the phone to be online.
- Extra users do not block this route. With an unaffiliated secondary user present (created with `pm create-user` after provisioning, API 36 emulator), arming, self-check and teardown all succeeded through `setGlobalSetting`.
- The dedicated call for returning to automatic, `setGlobalPrivateDnsModeOpportunistic`, is not used either. With an unaffiliated user present it throws `SecurityException` ("operation not allowed when device has unaffiliated users") instead of returning an error code as documented, and teardown must not be blockable. Teardown writes `private_dns_mode = opportunistic` through `setGlobalSetting`.
- Checked on API 36 and API 29 emulators. Not checked on real devices.

### 7. `DISALLOW_CONFIG_VPN` (documentation read 2026-11-14)

The [UserManager reference](https://developer.android.com/reference/android/os/UserManager#DISALLOW_CONFIG_VPN) says the restriction "also prevents VPNs from starting", and that from Android 12 (API 31) enforcing it "clears currently active VPN if it was configured by the user". So on API 29 and 30 a VPN that is already connected when QuitLock arms may stay up until it next restarts. To be tested with a real VPN app in milestone 4.

### 9. Private Space restriction (documentation read 2026-11-14)

`UserManager.DISALLOW_ADD_PRIVATE_PROFILE` was added in API 35. The reference says that on a device with a device owner the default is already `true` "and the device owner currently cannot change it to false". So Private Space is blocked on any QuitLock phone from provisioning on, not only once armed, and teardown has nothing to undo for it beyond clearing device owner.

### 10. Ed25519 verification on Android (checked 2026-11-14)

- The platform's own Ed25519 support is not available across the supported range: it arrived in the Android 13 (API 33) crypto provider, and the minimum here is API 29. This is from memory of the platform release notes and was not re-read; it does not matter for the choice below, which avoids the platform provider entirely.
- Chosen: Bouncy Castle `bcprov-jdk18on` 1.87, using the low-level `org.bouncycastle.math.ec.rfc8032.Ed25519.verify`. It is pure Java with no dependence on the Android version or on any security provider being registered, so the same code runs in JVM unit tests and on the phone.
- Checked by test: all shared vectors pass in `android/core` on the JVM, including a signature with the group order added to S, which it rejects, as does the Rust side (`verify_strict`).
- Not checked: the verifier running on a device. Nothing on the phone calls it until milestone 3. The dependency makes the unshrunk release APK about 8 MB; code shrinking for the release build is a milestone 10 matter.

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
