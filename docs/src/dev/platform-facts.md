---
title: "Platform facts"
description: "The facts about Android and Chrome that QuitLock relies on, each checked against the documentation or an emulator, with when and what was found."
---

QuitLock relies on these facts about Android and Chrome. Each was checked against current documentation, and where possible on an emulator, before the code relied on it. This page records the result for each: what was checked, where, when, and what was found.

Each item is checked in the milestone that first depends on it. Details for checked items are under Findings.

| # | Assumption | Needed by milestone | Status |
|---|---|---|---|
| 1 | `clearDeviceOwnerApp` still works for a non-test device owner | 1 | **Confirmed** on API 36 and API 29 emulators; see below |
| 2 | Chrome policy names, types and Android support | 4 | **Confirmed** from the Chromium source; behaviour in real Chrome not tested; see below |
| 3 | How to learn about new installs reliably | 6 | **Runtime receiver plus periodic job**, checked on API 36 and API 29 emulators; see below |
| 4 | Package visibility for listing apps and resolving browser intents | 6 | **Needs `QUERY_ALL_PACKAGES`**, even as device owner; checked on API 36; see below |
| 5 | Installer-source API per API level; Play and F-Droid package names; adb installs | 6 | **Confirmed** for adb installs on API 36 and API 29 emulators; Play and F-Droid names from documentation only; see below |
| 6 | Device owner can install an APK without a user prompt | 9 (done early) | **Confirmed** on API 36 and API 29 emulators, with release-variant builds; dev builds cannot update themselves; see below |
| 7 | `DISALLOW_CONFIG_VPN` stops installed VPN apps connecting | 4 | Yes on the API 37 emulator; on API 29 a VPN approved before stays usable, and the DNS filter still applies inside it. See below |
| 8 | Automatic-time API at API 29 versus 30 and later | 4 | **Confirmed** from documentation and by test; see below |
| 9 | API level of the Private Space restriction | 4 | **API 35**; see below |
| 10 | Ed25519 verification library for Android API 29 and later | 2 | **Chosen: Bouncy Castle**; see below |
| 11 | Output formats of `dumpsys account`, `pm list users`, `dumpsys device_policy` | 7 | **Captured** on API 36 and API 29 emulators, with the `dpm set-device-owner` errors; accounts only without any; see below |
| 12 | Private DNS call with unaffiliated users or profiles; result codes | 1 | **Works only with the INTERNET permission**; see below |
| 13 | Device owner can toggle adb with no developer-options step | 3 | **Confirmed** on API 36 and API 29 emulators, and in a release build on API 36; see below |
| 14 | adb authorisation survives adb being switched off and on | 3 | Cannot be checked on an emulator; on the manual checklist |
| 15 | App-local socket reachable through adb forwarding; peer is checkable as shell | 3 | **Confirmed** on the API 36 emulator, partly on API 29; see below |
| 16 | What an adb shell can change against a device owner | 3, 10 | **Examined** on API 36 and API 29 emulators: four ways through, each now caught by the tamper watch or the self-check; see below |
| 17 | Where adb can push a file the system file picker can see | 3 | **Confirmed** on the API 36 emulator; see below |
| 18 | `FLAG_SECURE` keeps screenshots and recordings out | 9 | **Confirmed** for `screencap` and `screenrecord` on API 36 and API 29; an accessibility service's screenshot not checked; see below |
| 19 | Views marked not important for accessibility are hidden from services | 9 | **False**; fixed with an accessibility delegate, tested on API 36 and API 29; see below |
| 20 | Confirm-credential screen usable by the device owner app | 9 | **Confirmed** on API 29 with a PIN; see below |
| 21 | Argon2id time on a low-end phone | 9 | Not checked: no such phone; see below |
| 22 | The USB accessory transport on real phones | 12 | **Works** on a Galaxy S20 FE (Android 13) with an armed tester build, from Linux (2026-12-03); other phones and the details not yet; see below |

## Findings

### 1. `clearDeviceOwnerApp` (checked 2026-11-14)

- Documentation ([DevicePolicyManager reference](https://developer.android.com/reference/android/app/admin/DevicePolicyManager#clearDeviceOwnerApp(java.lang.String))): deprecated since API 26, described as "expected to be used for testing purposes only". It is still present and no restriction to test-only apps is stated. The reference also says clearing policies afterwards is "a best-effort process and some other policies will still remain in place", which is why teardown undoes every policy itself before calling it ([Teardown is complete](../design/invariants.md#teardown-is-complete)).
- Experiment: a debug-signed build **without** `android:testOnly` was made device owner on AOSP emulators and `RemovalTest` was run. The call succeeded and `dpm list-owners` reported no owners afterwards.
- Not checked: real devices from any manufacturer. This goes on the manual checklist.

### 2. Chrome policies (checked 2026-11-14)

Source: the policy definitions in the Chromium repository (`components/policy/resources/templates/policy_definitions/Miscellaneous/<name>.yaml`, branch `main`).

| Policy | Type | Android support | Value used |
|---|---|---|---|
| `IncognitoModeAvailability` | integer enum | from Chrome 30 | `1` (disabled) when `disable_incognito` is on, else `0`. Value `2` (forced) is not supported on Android. |
| `ForceGoogleSafeSearch` | boolean | from Chrome 41 | as `force_safesearch` |
| `DnsOverHttpsMode` | string enum: `off`, `automatic`, `secure` | from Chrome 85 | always `off` |
| `ProxyMode` | string enum: `direct`, `auto_detect`, `pac_script`, `fixed_servers`, `system` | from Chrome 30 | always `direct` |
| `URLBlocklist` | list of strings | from Chrome 86 | `chrome.url_blocklist` |
| `URLAllowlist` | list of strings | from Chrome 86 | `chrome.url_allowlist` |
| `SafeSitesFilterBehavior` | integer enum 0, 1 | from Chrome 116 | `1` (filter adult sites) when `chrome.safe_sites` is on, else `0` |
| `ForceYouTubeRestrict` | integer enum 0, 1, 2 | from Chrome 55 | not set; it is not among the [browser settings](../design/enforcement.md#browsers) and there is no config field for it |

`ProxyMode` (read 2026-12-15, `Proxy/ProxyMode.yaml`): supported on Android from Chrome 30; `direct` means never use a proxy, so a system proxy set from an adb shell (item 16) does not reach the browser. The definition marks it deprecated in favour of `ProxySettings`, whose own definition could not be read when this was written, so `ProxyMode` is used as it stands. If Chromium drops it, the system proxy becomes a way around the DNS filter in browsers again until the boot check clears it. **Not checked on a phone** ([manual check](manual-checks.md)).

`SafeSitesFilterBehavior` (checked 2026-12-14, `Miscellaneous/SafeSitesFilterBehavior.yaml`): only two values, `0` (do not filter) and `1` (filter adult sites, by Google's classification); there is no stricter level. Supported on Android from Chrome 116, with dynamic refresh, and `URLAllowlist` takes precedence over it. The definition names no feature flag, though an older version of Chromium's code gated the Android path behind one (`kSafeSitesFilterBehaviorPolicyAndroid`). The owner found it listed in `chrome://policy` in Chrome on a Galaxy S20 FE (Android 13). Checked by the owner on 2026-12-14, on that phone with a dev build: with `chrome.safe_sites` on, Chrome blocks adult sites that the DNS filter let through. Vivaldi is not checked yet ([manual check](manual-checks.md)).

The app passes these to `setApplicationRestrictions` for `com.android.chrome`, and since issue #15 for every verified and candidate browser in [Browsers](../guide/browsers.md), as an int, a boolean, a string and two string arrays, which are among the value types that method documents. Checked by test: the stored restrictions read back with these keys and values (`PolicyTest`). **Not checked: that Chrome, or any other browser, obeys them.** The AOSP emulator images have no Chrome; this is on the manual checklist, and the results go in the [Browsers](../guide/browsers.md) table. Setting restrictions for a package that is not installed works (`PolicyTest.everyConfiguredBrowserGetsThePolicyInstalledOrNot`). Not checked: that a browser installed later reads them on first launch.

Other browsers (2026-12-05, from vendor documentation, not tested): Microsoft documents these policies for Edge on Android, and Brave says it supports Chromium's policies. Mozilla offers no managed configuration in Firefox for Android. Samsung documents its browser policies for Windows only. Opera documents none, and its free VPN is a proxy inside the browser, which by its own help page carries page loads, WebRTC and DNS ([Opera](https://help.opera.com/en/android/vpn/), read again 2026-12-31).

### 3. Learning about new installs (checked 2026-11-15)

- **A manifest receiver does not get `PACKAGE_ADDED`.** On the API 29 emulator the system log shows "Background execution not allowed" for it, as expected since API 26 made it an implicit broadcast. A receiver registered at run time does get it, also with `RECEIVER_NOT_EXPORTED` on API 33 and later (system broadcasts still arrive with that flag).
- The app therefore uses three triggers: a runtime receiver for `PACKAGE_ADDED` and `PACKAGE_CHANGED`, registered whenever the app's process starts; a periodic `JobScheduler` job every 15 minutes (the shortest period allowed), persisted across reboots; and the boot receiver. Each runs the self-check, which includes the app rules. The screen's refresh runs it too.
- Checked by test (`AppRulesTest.aNewInstallIsCaughtWhileTheAppRuns`): an app installed with the process running is suspended within 15 seconds without anything else being called. Passes on both images.
- So **an app installed while the process is not running can run for up to about 15 minutes** before the job catches it. Not measured: how late the job runs under Doze on a real phone; the system may defer it further while the phone is idle.

### 4. Package visibility (checked 2026-11-15)

- **Being device owner gives no exemption from package visibility filtering** (API 30 and later). Without a `<queries>` entry, `getPackageInfo` for a test app threw `NameNotFoundException` and `getInstalledPackages` left it out, on the API 36 emulator, with the app as device owner.
- The app now holds `QUERY_ALL_PACKAGES`. It must see every installed app to judge it, and a `<queries>` element cannot name packages not known in advance. Play restricts this permission to listed uses; QuitLock is not published on Play (it is a device-owner app installed by the CLI), so this is accepted. API 29 has no visibility filtering and the permission does nothing there.
- **Browser detection** asks the package manager for activities that handle `ACTION_VIEW` + `CATEGORY_BROWSABLE` for `http://` and `https://` links to a host that cannot exist (`quitlock-browser-check.invalid`, RFC 2606). An app that opens links only for its own sites does not match. One query at each check finds them all, and what it found is remembered. `MATCH_ALL` is needed; without it the system answers only with the default browser. Checked by test with a code-free test app that declares only that intent filter (`android/testapps/browser`), on both images.
- **From the computer,** setup asks the same with `cmd package query-activities --components`, once with `--query-flags 0x20000` (`MATCH_ALL`) and once without, and adds known browsers from `pm list packages -e`. Not checked: which Android versions take `--query-flags`, and whether a query without it names only the default browser (on the [manual checklist](manual-checks.md)).
- **Known browsers are matched by name as well.** Tor Browser does not answer that query (it does not offer to open links from other apps): on a Galaxy S20 FE (Android 13, 2026-12-05) it was left running while Firefox, Opera, Opera Mini and DuckDuckGo were suspended. Every package in the browser table (`Browsers.kt`) therefore counts as a browser whatever it answers.
- **Other signs of a browser,** for one that does not answer that query, are in item 45.
- **Cannot be detected:** an app that shows web pages in Android's WebView and has none of those signs (a "browser" inside another app). That is outside what the rules can see; see [Known limits](../guide/limits.md).

### 5. Installer source (checked 2026-11-15)

| API level | Call used | adb install (`pm install`) | `pm install -i com.android.vending` |
|---|---|---|---|
| 30 and later | `getInstallSourceInfo`: `initiatingPackageName`, else `installingPackageName` | initiating `com.android.shell` (API 36) | initiating still `com.android.shell`; the installer name was not set (API 36, an image without Play) |
| 29 | `getInstallerPackageName` | not checked separately | **installer recorded as `com.android.vending`**: adb can claim any installer |

- The initiating package is recorded by the system and cannot be claimed by the installer, so on API 30 and later an adb install is always recognised. The app treats `com.android.shell` as never trusted.
- **On API 29 the installer name can be faked from adb.** Since adb is on only during a session, the app records when sessions are open and, on API 29, treats any app first installed during a session (with two seconds of slack either side) as coming through adb. Checked by test (`AppRulesTest.anInstallDuringASessionIsNeverTrusted`, which installs with `-i com.android.vending` during a session) on both images. From API 30 the window is not applied (changed 2026-11-15 at the owner's request): there the initiating package is recorded by the system and an adb install always shows `com.android.shell` whatever `-i` says, as checked on API 36, so a real Play Store install that happens to finish during a session is judged normally. API 30 to 35 were not run; that they behave like 36 rests on the documentation of `InstallSourceInfo.getInitiatingPackageName` (added in API 30). The decision itself is unit-tested (`AppRulesTest.theSessionWindowCountsOnlyWhereTheInstallerCanBeFaked`).
- **Package names** of the default trusted installers: `com.android.vending` (Play Store) and `org.fdroid.fdroid` (F-Droid). From documentation only; the test images have neither. Not checked: what is recorded when F-Droid installs through its privileged extension (`org.fdroid.fdroid.privileged`), or by F-Droid forks and other stores. Those can be added to `trusted_installers`. On the manual checklist.

### 6. A device owner installing an APK without a prompt (checked 2026-11-15)

Pulled forward from milestone 9 at the project owner's request.

- **Silent self-update works** on the API 36 and API 29 emulators: a `PackageInstaller` session created and committed by the device owner app installs a newer version of the same app with no prompt. No extra permission was needed (no `REQUEST_INSTALL_PACKAGES`). The app stays device owner, its stored state survives, and the process restarts. Checked by hand with release-variant builds signed with a throwaway key, versions 1 to 2 (API 36) and 1 to 3 (API 29). On a real phone, self-updates work too (owner, 2026-12-24).
- **A dev build cannot update itself.** It is marked `testOnly`, and the installer then fails with `INSTALL_FAILED_TEST_ONLY`. Setting the hidden `INSTALL_ALLOW_TEST` flag by reflection was allowed by the hidden-API check but had no effect (API 36): the platform evidently honours it only for installs from the shell. Dev builds are updated with `adb install -t -r`; the CLI warns.
- **Reading an archive's signer:** on API 29, `getPackageArchiveInfo(path, GET_SIGNING_CERTIFICATES)` returns `signingInfo == null`. Adding `GET_SIGNATURES` to the flags fills it. On API 36 the `PackageInfoFlags` form works with `GET_SIGNING_CERTIFICATES` alone. The app passes both flags below API 33; API 30 to 32 were not tested. `UpdateTest` covers this on both test images.
- Refused, on both images, with `apk_rejected` before anything was consumed: an older version code, the same package signed by another key, and another package. A bundle whose APK was changed after signing was refused with `apk_mismatch`.
- On API 36 the delayed path was run with a dev build: the APK was kept through the countdown, a cancel deleted it, and when the countdown was made to finish (by editing the dev build's stored state) the install ran and its result (`INSTALL_FAILED_TEST_ONLY`, as expected for a dev build) was shown on the status screen.
- A side note from testing: `adb uninstall` of a device owner app on API 29 left the device-owner record in place with no active admin, and installs then needed user confirmation (`STATUS_PENDING_USER_ACTION`). That emulator had to be wiped. Normal use never uninstalls a device owner app this way.

Not checked: a real phone; a delayed update reaching a real install (needs a release build armed; on the emulator a stub app named `com.android.chrome` makes that possible, see item 13, but the update itself was not run); updates across an Android version upgrade.

### 7. `DISALLOW_CONFIG_VPN` (documentation read 2026-11-14, tested 2026-12-26)

The [UserManager reference](https://developer.android.com/reference/android/os/UserManager#DISALLOW_CONFIG_VPN) says the restriction "also prevents VPNs from starting", and that from Android 12 (API 31) enforcing it "clears currently active VPN if it was configured by the user". So on API 29 and 30 a VPN that is already connected when QuitLock arms may stay up until it next restarts.

Tested on emulators with two DNS apps from F-Droid that work as a VPN, RethinkDNS and personalDNSfilter, each approved in Android's own dialog first. The filter was asked for Cloudflare's test name `nudity.testcategory.com`, which it answers with an address that leads nowhere:

- **API 37, a dev build armed while RethinkDNS was connected:** Android disconnected it and took back the approval of both apps (`ACTIVATE_VPN` went from `allow` to `default`). Starting it again opened Android's dialog, which closed by itself, and no VPN came up. The test name, which RethinkDNS had let through, was refused again.
- **An adb shell can still approve one** (`appops set <package> ACTIVATE_VPN allow`), also while armed, and the app then connects. So a debugging window could be used for it, and neither the tamper watch nor the self-check notices.
- **The DNS filter still applies inside such a VPN.** Android uses the Private DNS host on a VPN's network too. With RethinkDNS connected that way the test name was still refused. With personalDNSfilter no name resolved at all.
- **API 29, with the restriction and Private DNS set from a root shell, without QuitLock:** the VPN stayed connected, and connected again after the app was stopped and started. It kept its approval. No name resolved while it was up. API 30 was not tried.

**A VPN app can be recognised.** The [VPN guide](https://developer.android.com/develop/connectivity/vpn) has such an app declare a service with the action `android.net.VpnService`, guarded by `BIND_VPN_SERVICE`. All six VPN and DNS apps looked at declare it (RethinkDNS, personalDNSfilter, NetGuard, AdAway, Orbot, InviZible Pro), and none of nine others do. `adb shell cmd package query-services --brief -a android.net.VpnService` lists them on a phone.

### 8. Automatic time (checked 2026-11-14)

`setAutoTimeEnabled` was added in API 30; `setAutoTimeRequired` is deprecated from API 30 in its favour. The app calls `setAutoTimeEnabled(true)` on API 30 and later and `setAutoTimeRequired(true)` on API 29, with `DISALLOW_CONFIG_DATE_TIME` on both. `PolicyTest` confirms the `auto_time` setting is 1 after arming on the API 36 and API 29 emulators.

### 9. Private Space restriction (documentation read 2026-11-14)

`UserManager.DISALLOW_ADD_PRIVATE_PROFILE` was added in API 35. The reference says that on a device with a device owner the default is already `true` "and the device owner currently cannot change it to false". So Private Space is blocked on any QuitLock phone from provisioning on, not only once armed, and teardown has nothing to undo for it beyond clearing device owner.

### 10. Ed25519 verification on Android (checked 2026-11-14)

- The platform's own Ed25519 support is not available across the supported range: it arrived in the Android 13 (API 33) crypto provider, and the minimum here is API 29. This is from memory of the platform release notes and was not re-read; it does not matter for the choice below, which avoids the platform provider entirely.
- Chosen: Bouncy Castle `bcprov-jdk18on` 1.87, using the low-level `org.bouncycastle.math.ec.rfc8032.Ed25519.verify`. It is pure Java with no dependence on the Android version or on any security provider being registered, so the same code runs in JVM unit tests and on the phone.
- Checked by test: all shared vectors pass in `android/core` on the JVM, including a signature with the group order added to S, which it rejects, as does the Rust side (`verify_strict`).
- Not checked: the verifier running on a device. Nothing on the phone calls it until milestone 3. The dependency makes the unshrunk release APK about 8 MB; code shrinking for the release build is a milestone 10 matter.

### 11. Preflight command output (checked 2026-11-15)

Captured on the API 36 and API 29 emulators into `desktop/core/tests/fixtures/preflight/api36` and `api29`; the parsers in `desktop/core/src/preflight.rs` are tested against them.

- `pm list users`: the same on both, `Users:` then one `UserInfo{id:name:flags}` line per user, ` running` after it when running. A name given to `pm create-user` through `adb shell` is cut at the first space by the phone's shell (it is not quoted), so the test user is just "Preflight".
- `dumpsys account`: a block per user (`User UserInfo{0:Owner:...}:`) with `Accounts: N`. **No account could be added on these images** (no Google services), so the line for an account, `Account {name=..., type=...}`, comes from the AOSP source (`AccountManagerService`) and the test using it is synthesised, not captured. The parser keeps the type and drops the name at once. Check against a real phone with accounts.
- `dumpsys device_policy`: with a device owner, both show a `Device Owner:` heading with `admin=ComponentInfo{package/class}` under it; API 29 also has `package=`. Without one, API 36 still prints `Device Owner Type: -1`, so the parser matches the heading exactly. A profile owner's heading (`Profile Owner (User N):`) is from the AOSP source; not captured, since a work profile could not be made on these images.
- `dpm set-device-owner` errors. API 36 prints `Exception occurred while executing 'set-device-owner':` and the exception with its stack; API 29 prints only the exception for some errors, and for an unknown component the whole `dpm` usage text, then `Error: Unknown admin: ...` (API 36 says `Invalid component ... for device owner`). The usage text mentions device and profile owners, so errors are matched on the `Error:` and `...Exception:` lines only. Captured: several users, already set, unknown admin.
- **On API 36, the attempt after a refused one failed** with `Not active admin`, and the one after that worked. The refused attempt seems to leave an admin half set up. `quitlock provision` tries once more after two seconds when it sees that. On API 29 the next attempt simply worked.
- `dpm list-owners` does not exist on API 29, so the CLI reads `dumpsys device_policy` for owners on every version.
- The emulators report `ro.product.manufacturer` as `unknown`; the manufacturer notes were not seen on a real phone.
- **A real phone** (2026-12-01): a Samsung Galaxy S20 FE on Android 13 was set up end to end by `quitlock setup` (the owner's test, dev build): preflight, device owner, enrolment, arming. Its output was not captured as fixtures.

### 12. Setting Private DNS (checked 2026-11-14)

[Enforcement](../design/enforcement.md#dns) calls `setGlobalPrivateDnsModeSpecifiedHost` and checks its result code.

What the reference documents: the result codes `PRIVATE_DNS_SET_NO_ERROR` (0), `PRIVATE_DNS_SET_ERROR_HOST_NOT_SERVING` (1), `PRIVATE_DNS_SET_ERROR_FAILURE_SETTING` (2); that the call blocks on "a connectivity check to the resolver"; and that it fails when unaffiliated secondary users or profiles exist.

What it does not say, found by experiment on the API 36 emulator:

- **The connectivity check runs inside the calling app's own process** (`android.net.PrivateDnsConnectivityChecker`, called from `DevicePolicyManager`, seen in a stack trace). Without the INTERNET permission the app cannot open a socket, the check fails with `EPERM`, and the call returns `HOST_NOT_SERVING` every time without reaching the system service.
- This contradicted the first wording of No monitoring (no INTERNET). **Decision by the project owner, 2026-11-14: the app holds INTERNET for this one call**, and the invariant was amended; it is now part of [No third-party services](../design/invariants.md#no-third-party-services). `scripts/check-invariants.sh` now enforces an exact list of permissions and the absence of networking code instead.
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
- **Release build** (2026-11-16, API 36 emulator): a release APK signed with a throwaway key, made device owner, enrolled with a CLI carrying that key's certificate hash, and armed (with a stub app installed as `com.android.chrome`, since arming needs Chrome). On arming, `adb devices` showed the emulator `offline`. A tap on Connect to PC, sent through the emulator console, brought adb back; `quitlock status` reported "0.1.0 (release build)", all policies in place; adb was `offline` again as soon as the CLI finished.
- **On a real phone** (owner, 2026-12-24): while armed, Android hides the USB debugging part of Developer options, so it cannot be turned on again there. The debugging window worked on a Galaxy S25 Ultra (2026-12-19).

### 14. adb authorisation surviving an off/on cycle

The AOSP emulator images have `ro.adb.secure=0`, so there is no authorisation to lose. This can only be checked on a real phone.

### 15. Session socket through adb (checked 2026-11-14)

- An abstract-namespace `LocalServerSocket` in the app is reachable with `adb forward tcp:0 localabstract:<name>`; `tcp:0` makes adb pick a free port and print it.
- `LocalSocket.getPeerCredentials()` reports UID 2000 (shell) for a connection that arrives through adb: the CLI completed sessions against the API 36 emulator with the check in force. A connection from the app's own UID is refused (then `SessionTest`, now `LinksTest`; API 36 and API 29).
- On API 29 the full path through adb was not exercised with the CLI; only the listening socket, the refusal of a non-shell peer, and that `adb shell` runs as UID 2000 there.
- Closing a `LocalServerSocket` does not wake a thread blocked in `accept()`; the app wakes it with a throwaway connection.

### 16. What an adb shell can change (checked 2026-11-16)

Checked on the API 36 and API 29 AOSP emulators, with the dev build armed as device owner, by running each command from `adb shell` (UID 2000, the same as a session gives).

**Refused, on both API levels:**

| Command | Result |
|---|---|
| `settings put global private_dns_mode off`, `... private_dns_specifier <host>` | Silently ignored: the value stays (the `DISALLOW_CONFIG_PRIVATE_DNS` restriction covers shell writes) |
| `settings put global auto_time 0` | Silently ignored |
| `am force-stop`, `am stop-app` (API 36) | Ignored: logcat says "Ignoring request to force stop protected package" |
| `pm clear` | Refused (API 36: no `CLEAR_APP_USER_DATA`; API 29: "protected package") |
| `pm disable-user` | Refused: "Cannot disable a protected package" |
| `pm suspend` of QuitLock; `pm unsuspend` of an app QuitLock suspended | API 36: no change; API 29: "Cannot suspend/unsuspend packages. User 0 has an active DO or PO" |
| `pm hide` | Needs `MANAGE_USERS` |
| `pm uninstall [-k] --user 0` | `DELETE_FAILED_DEVICE_POLICY_MANAGER` (36), `DELETE_FAILED_OWNER_BLOCKED` (29) |
| `pm create-user` | Refused: `no_add_user` |
| `setprop persist.sys.safemode 1` | Refused, while QuitLock still set `DISALLOW_SAFE_BOOT`; it no longer does (2026-12-15), so this may now be allowed. Safe mode itself leaves QuitLock's protections in force ([Manual checks](manual-checks.md#filtering)) |
| `pm revoke` of `QUERY_ALL_PACKAGES` | Not a changeable permission |
| `am set-standby-bucket` | Ignored: a device owner stays `EXEMPTED` (36) or `ACTIVE` (29) |
| `am crash` (API 36) | No effect |

**Allowed:**

1. **A global proxy** (`settings put global http_proxy host:port`). The system copies it into `global_http_proxy_host`, and the shell can also write that directly. The self-check clears it with `setRecommendedGlobalProxy(null)`, but the `http_proxy` string stays, a device owner cannot clear it, and **at the next boot Android turns it back into a global proxy** (seen on API 36 after a cold start). The boot receiver's self-check clears that each time. The self-check now also reports the stored string, with the command that removes it (`adb shell settings delete global http_proxy`, while USB debugging is allowed).
2. **Cancelling QuitLock's jobs** (`cmd jobscheduler cancel <package>`). Without the periodic job nothing checks while the app is closed. The self-check now schedules it again.
3. **Restricting QuitLock in the background** (`cmd appops set <package> RUN_ANY_IN_BACKGROUND ignore`). Settings cannot do this for a device owner: on both API levels its battery page shows the control greyed out ("Background usage can't be restricted" on 29, "This app requires unrestricted battery usage" on 36), and its battery optimization list says "Battery optimization not available" for QuitLock. Only a shell can set it, and a device owner cannot lift it. What it does differs:
   - API 29: the periodic job never runs (`dumpsys jobscheduler` shows `readyNotRestrictedInBg: false`).
   - API 36: no effect on the job (`readyNotRestrictedInBg: true`, job marked "User BG restricted"), since a device owner sits in the `EXEMPTED` standby bucket.
   - On Android's power allowlist (`cmd deviceidle whitelist +<package>`), the job is ready again on API 29 with the restriction in place.

   A device owner cannot add itself to that allowlist: `DevicePolicyManager.setApplicationExemptions` needs `MANAGE_DEVICE_POLICY_APP_EXEMPTIONS`, which is `internal|role` (API 36 emulator). Settings showing QuitLock as not optimized does not put it on the list either (`dumpsys deviceidle whitelist` does not name it). So QuitLock asks once before arming, through the system dialog (`ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`, permission `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`). A shell can take it back (`cmd deviceidle whitelist -<package>`), which the tamper watch counts (`battery_optimized`). The self-check reports a restriction with the adb command that lifts it, and a missing exemption with a tap that asks again.
4. **Killing QuitLock's process** with `am kill` once the app is not on screen. Combined with 3 (on API 29, without the battery exemption), during a session this would leave adb on until the next boot or until the app is opened. Now, a foreground service runs for the length of each session, and `am kill` left the process alone with it running (both API levels). A process that dies anyway is followed by a one-off job just after the session's time limit, and its session is logged as closed (`app_stopped`) when the app starts again. Since `cmd jobscheduler cancel` (2) could remove that job, an inexact alarm a minute after the limit starts the app as well (`WindowAlarm`, 2026-12-15). Whether a shell can cancel another app's alarm is a [manual check](manual-checks.md#the-debugging-window-release-build-armed).

**The tamper watch** (`TamperWatch`) checks, every second and at once on any global setting change, install, unsuspension or restriction change, for: a proxy, Private DNS mode or lock, the restrictions, automatic time, the uninstall block, wireless debugging, a background restriction, the periodic job, released apps, and an install that came through adb. The first finding ends the session, is logged and is repaired by the closing self-check. A background restriction or missing battery exemption that was already there when the session opened does not end it: QuitLock cannot undo either, and the restriction can only be lifted from a session. `TamperTest` covers the proxy, the job, the background restriction and the battery exemption (each new and existing), an install over adb, drift from before the session and QuitLock's own changes, on both API levels.

Checked by hand only: that `am kill` leaves the process alone during a session (the instrumented test runs in the app's own process); that a session whose process was killed (as root, standing in for a crash or a low-memory kill) is logged as `app_stopped` when the app next starts. On API 29, with the process killed and the app left alone, the one-off job started it again 6 minutes after the session opened (the limit is 5 minutes; the job may run from 30 to 60 seconds after it), which logged the session as closed; the self-check that turns adb off in that case is covered by `AdbLockTest`.

Not checked:

- **Wireless debugging.** `settings put global adb_wifi_enabled 1` stayed 0 on the API 36 emulator, which has no real Wi-Fi to debug over. Whether a device owner may write it with `setGlobalSetting` is not known; the code tries and relies on `DISALLOW_DEBUGGING_FEATURES` otherwise.
- **Commands not tried**: `device_config`, `cmd overlay`, `cmd role`, `cmd netpolicy`, and settings in the secure and system tables beyond those above. The watch looks only at global settings. None of those found so far affects DNS, restrictions or app suspension, but the list of shell commands is long and changes with each Android version.
- **Real phones.** Manufacturer builds add their own shell commands and may treat a device owner differently.

**In a release build** (2026-11-16, API 36 emulator, the build described under item 13): `dpm remove-active-admin` was refused ("Attempt to remove non-test admin"), and `adb uninstall` and `pm uninstall --user 0` gave `DELETE_FAILED_DEVICE_POLICY_MANAGER`, all before arming. Armed, in a session opened on the phone, `settings put global http_proxy` ended the session: adb was `offline` 222 ms later. The next session's `quitlock log pull` showed the tamper entry, the closing self-check clearing the proxy, and an intact chain.

Known and not closed here: `adb reboot recovery` reaches recovery mode, where a factory reset removes QuitLock (a [known limit](../guide/limits.md)); a phone can also be put into recovery with its buttons.

### 17. Getting a bundle file to the file picker (checked 2026-11-14)

A file pushed with `adb push <file> /sdcard/Download/` appears under Downloads in the system file picker opened by `ACTION_OPEN_DOCUMENT`, and importing it worked. It did not appear under Recent. Checked on API 36 only.

### 18. `FLAG_SECURE` against screenshots and recordings (checked 2026-11-15)

- API 36 emulator: `adb exec-out screencap` while the PIN dialog was open gave the rest of the screen with the dialog's area solid black.
- API 29 emulator: `screencap` refused to capture at all while the dialog was open (no output, exit status 1), as it did for Android's own confirm-credential screen. A 3-second `screenrecord` showed the dialog's area black.
- Not checked: a screenshot taken by an accessibility service (`AccessibilityService.takeScreenshot`, API 30 and later).

### 19. Hiding views from accessibility services (checked 2026-11-15)

- **`IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS` is not enough.** A service that sets `FLAG_INCLUDE_NOT_IMPORTANT_VIEWS` sees such views anyway, and any service may set it. `uiautomator dump`, which does so by default, listed every key label of the password keyboard on API 29; a test listening that way received `TYPE_VIEW_CLICKED` with the text `7`, then `3`, as the keys were pressed: the PIN, digit by digit.
- **What works:** an `AccessibilityDelegate` on the keys and the typed-text display that gives their node no text, content description or hint, and sends no events, and on the dialog's root one whose `onRequestSendAccessibilityEvent` returns false, so nothing from inside reaches a service. From Android 14 the root is also marked `ACCESSIBILITY_DATA_SENSITIVE_YES`, which keeps it from every service that is not an accessibility tool.
- `SecretPadTest` (instrumented) checks it: listening as a service that includes not-important views, it sees the dialog's title but no key label, nothing typed and no click. It fails on the earlier code and passes on the new, on API 29 and (from 2026-11-16) API 36.
- A service can still see that the dialog has unlabelled clickable boxes, and their positions. Without events it cannot tell which were pressed.

### 20. Confirming the phone's screen lock (checked 2026-11-15)

Not used from 2026-12-14 to 2026-12-26 ([Decisions](decisions.md#approving-with-the-screen-lock-2026-12-26)). Item 47 has the later and fuller check.

API 29 emulator, with a PIN set by `locksettings set-pin`: once the phone had a screen lock, "This phone's screen lock" was offered for the owner. `KeyguardManager.createConfirmDeviceCredentialIntent` opened Android's `ConfirmLockPassword` from the device owner app. A wrong PIN kept that screen up; the right one returned `RESULT_OK` and the draft waiting for the owner was approved. Back returned without `RESULT_OK` and the change kept waiting. Not checked on API 36, or with a pattern or biometrics.

A side effect seen on the way: after a restart with a screen lock set, the app's activity "does not exist" until the user unlocks, because the app is not direct-boot aware. Enforcement does not depend on the activity.

### 21. Argon2id time on a low-end phone

Not checked: there is no low-end phone here. On the emulators (x86_64, desktop CPU) setting and checking a phone secret at 64 MiB and 3 iterations took well under the 4 seconds the scripted steps waited. The parameters are stored with each secret, so they can be lowered for new secrets if a real phone is too slow.

### 22. The USB accessory transport

**Works.** In everyday use after setup, too (owner, 2026-12-24). On 2026-12-03 the owner used the accessory from a Linux computer with a tester build armed on a Galaxy S20 FE (Android 13), adb off. It first failed with "the sync was answered before it was sent": the phone answered in the same moment the computer's write reported done. The program now collects that write and goes on ([Changelog](changelog.md), milestone 17), and then it worked. The USB modes, a large transfer and a killed program, in [Manual checks](manual-checks.md#usb-accessory-linux-computer-release-build-armed), are still to do.

Before that, emulators had no USB accessory and no phone was attached. What was checked then:

- **Both ends' logic, in unit tests.** `AccessoryLinkTest` (Kotlin, `android/core`) drives the phone's link over in-memory pipes: stale bytes and an old sync before a session listens are discarded; the sync is answered before the hello; a session served over adb gets no answer; a closed session's channel can neither read nor write into the next one; whole-packet writes are split; the cable going ends the link. `aoa.rs` (Rust) tests the CLI's search for the answer at every split point, past stale bytes, an older answer and a near miss.
- **No other device is touched.** On the development PC (a Keychron keyboard, a Razer mouse, an Elgato Stream Deck and an ASUS AURA LED controller, whose interface is vendor-specific `ff/ff/ff`), no device matched the filter, so none was opened or sent a request.
- **Builds:** the CLI type-checks and passes clippy for Linux (glibc and musl) and Windows; nusb is a Linux-only dependency, so the Windows build does not change.

What rests on documentation and kernel source, to be checked on phones ([Manual checks](manual-checks.md)):

- AOA requests 51 to 53 work in MTP, PTP and charging-only modes; the phone re-enumerates as `18d1:2d00` (or `2d01` with adb).
- Closing an accessory file descriptor does not wake a blocked read, and opening it again fails until that read returns (`f_accessory`'s exclusive open). This is why the link stays open between sessions.
- A read shorter than a packet loses data, and a zero-length read reaches Java as the end of the stream. This is why the app reads 16384 bytes at a time and neither side sends a zero-length packet.
- Turning adb on while in accessory mode re-enumerates USB; the app reopens the accessory after a second.
- The "Always" choice in Android's attach dialog grants the accessory permission for later sessions.

### 23. A cached app's process is frozen (seen 2026-12-14)

On a Galaxy S20 FE (Android 13), a dev build streaming its log stopped sending once QuitLock was in the background, and started again as soon as the app was opened. That matches Android's cached apps freezer (Android 11 and later), which stops the threads of a process with nothing in the foreground: the stream's sending thread and its timer were frozen, not killed. LinkService now stays in the foreground, with a notification, while the stream is on, which keeps the process out of the cached state. **Not checked yet that this keeps it sending** ([manual check](manual-checks.md)). Enforcement does not depend on it: policies are set in Android, and the periodic check runs from WorkManager.

### 24. The clock-set broadcast (read 2026-12-15)

Android's list of implicit broadcasts that still reach receivers declared in the manifest, despite the limits of Android 8, includes `ACTION_TIME_CHANGED` (`android.intent.action.TIME_SET`) and `ACTION_TIMEZONE_CHANGED`. It is a protected broadcast: only the system can send it. QuitLock's `ClockReceiver` listens for it to checkpoint countdowns ([Delays](../design/delays.md#clock-changes)). From Android's documentation only; **not yet seen on a phone or emulator** ([manual check](manual-checks.md#changes-over-time-release-build)). A stopped app gets no broadcasts, but QuitLock is opened during setup and Android ignores `am force-stop` for a device owner (item 16).

### 25. Backups and transfers to a new phone (read 2026-12-15)

Android's Auto Backup page says that for apps targeting Android 12 or later, `android:allowBackup="false"` "disables cloud-based backup and restore … but doesn't disable device-to-device transfers" on some manufacturers' phones. Rules for each mode go in a file named by `android:dataExtractionRules`; a mode with no `<include>` copies everything not excluded, and a mode with no section at all copies everything but the cache and no-backup folders. The domains are `root`, `file`, `database`, `sharedpref`, `external` and their `device_` twins for device-protected storage, where QuitLock keeps its state; `path="."` covers a domain's whole folder. QuitLock excludes every domain from both `<cloud-backup>` and `<device-transfer>` (`res/xml/data_extraction_rules.xml`), and keeps `allowBackup="false"` for Android 10 and 11. Transfers to an iPhone (Android 16 QPR2) happen only for an app that declares them, and QuitLock does not. **Not checked with a real transfer** ([manual check](manual-checks.md)).

### 26. pkexec, for the udev rule (read 2026-12-16)

From `pkexec(1)` (polkit 127, Fedora): `pkexec PROGRAM [ARGUMENTS...]` runs the program as root with the arguments given, in a minimal environment, after the session's authentication agent (its password window) says yes. It exits with the program's own code, or 126 if the person closed the password window, or 127 if permission could not be got or something went wrong. With no agent registered it falls back to asking on the terminal, unless given `--disable-internal-agent`; the desktop app passes it, since it may have no terminal. The desktop app runs `pkexec --disable-internal-agent /bin/sh -c <script> sh <rule> <path>`, with exit codes 3 to 5 of its own for the script's steps (`desktop/core/src/udev.rs`). Read from the manual only; **not yet run with a real password window** ([manual check](manual-checks.md)).

### 27. Android developer verification (read 2026-12-16)

From Google's [developer verification guide](https://developer.android.com/developer-verification/guides) and [its FAQ](https://support.google.com/android-developer-console/answer/16561738). Apps installed on certified Android devices must come from a registered, verified developer, "regardless of your app's download source". It goes live on 30 September 2026 in Brazil, Indonesia, Singapore and Thailand (the FAQ leaves out Brazil), and globally from 2027. The first phase checks installs from the stores of Google, Honor, OPlus, Samsung, Transsion, vivo and Xiaomi. "Developers and power users can still use Android Debug Bridge (ADB) to … install modified or unverified apps", so setting a phone up over adb is not affected. Apps "distributed through your organization's store, on managed devices" need no verification; nothing is said about a device owner installing its own update. Registering costs $25 with identity checks for full distribution; limited distribution is free, up to 50 devices.

**Not answered by either page:** whether verification applies to an update of an app already installed, and to an install that a device owner commits through `PackageInstaller`, which is how QuitLock updates itself; and how and when the system checks. If such updates were refused on a certified phone where verification is in force, an armed phone could only be updated with `adb install -r` in a debugging window (recorded as outside QuitLock's own update) or after an exit. Registering the package for full distribution would settle it. Self-updates work on the owner's Galaxy S25 Ultra (2026-12-24), which does not answer this: verification is not yet in force in most countries.

**Read again 2026-12-24,** which answers part of it:

- **Updates count.** "Unregistered apps can only be installed or updated when the advanced flow is enabled or by using ADB" ([developer FAQ](https://developer.android.com/developer-verification/guides/faq)). The [advanced flow](https://android-developers.googleblog.com/2026/03/android-developer-verification.html) is a one-time setup on the phone that starts in developer mode and takes a day. Whether an armed phone can go through it has not been tried.
- **Managed devices are exempt, but QuitLock's phones may not count as managed.** Google: "The system considers a device managed if it is enrolled in Android Enterprise management. This includes fully managed or Work Profile modes through an EMM or MDM solution" ([Managed Google Play Help](https://support.google.com/googleplay/work/answer/17266330?hl=en)). QuitLock is made device owner over adb, with no such enrolment.
- **The same question, for the same setup, has no answer from Google.** Another developer asked about a device owner set over adb that updates itself through `PackageInstaller`. The one reply, from a community member, says not to assume it is exempt, and to register ([Android Enterprise community](https://www.androidenterprise.community/android-enterprise-general-discussions-3/clarification-on-android-developer-verification-exemption-for-adb-provisioned-device-owner-devices-and-self-updates-via-packageinstaller-3221), November 2026).
- **When:** the worldwide rollout begins in January 2027 with seven app stores, then spreads to all countries and "all installation sources" over several months ([Google, November 2026](https://developer.android.com/blog/posts/android-developer-verification-2027)).
- **Registering a package** comes after the identity check, and takes its name and the signing certificate's SHA-256. For existing package names, "you must sign an APK with your private key and upload it", with a snippet from the console in its assets folder ([console guide](https://developer.android.com/developer-verification/guides/android-developer-console)), named `adi-registration.properties` ([API reference](https://developer.android.com/developer-verification/guides/developer-console-api)). Not found on the pages read: which package name that APK must have, which of the developer's details are made public, and whether anything is registered again for each release (the steps speak only of a name and a key).

### 28. Keyboards and the PIN panel (read 2026-12-16)

From Android's reference pages, for the phone PIN and password panel ([Authorisation](../design/authorisation.md#phone-secrets)):

- **A device owner cannot switch a downloaded keyboard off.** [`setPermittedInputMethods`](https://developer.android.com/reference/android/app/admin/DevicePolicyManager#setPermittedInputMethods(android.content.ComponentName,%20java.util.List%3Cjava.lang.String%3E)): "Any non-system input method service that's currently enabled must be included in the list", and the call returns `false` otherwise. "System input methods are always available to the user." So QuitLock does not restrict keyboards, and the panel uses the one the person chose. (Until 2026-12-26 it used keys of its own while a keyboard that did not come with the phone was turned on.)
- **Accessibility services may be given passwords.** The deprecation note on `Settings.Secure.ACCESSIBILITY_SPEAK_PASSWORD` (API 26) says "Apps should ignore this setting and provide complete information to accessibility at all times." So the field keeps the accessibility delegate of item 19 rather than relying on the password input type.
- **`FLAG_SECURE` names only its own window:** "treat the content of the window as secure, preventing it from appearing in screenshots". Nothing is said of the keyboard, which is a window of its own, so key presses might show in a recording. While the panel is open, QuitLock also calls `setScreenCaptureDisabled(admin, true)`, and lifts it when the panel closes, at the app's start and at teardown. On the API 36 emulator (2026-12-25), the window that was showing stays black in screenshots after that, until it is opened again; other windows are back at once.
- `EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING` asks the keyboard not to learn from the field, but "the flag is not a guarantee, and some IMEs may not respect it".
- **Opening the keyboard with the panel.** [`showSoftInput`](https://developer.android.com/reference/android/view/inputmethod/InputMethodManager) counts a view as focused "only if both it itself has view focus, and its containing window has window focus. Otherwise the call fails", and a window just shown gets focus a moment later. [`SOFT_INPUT_STATE_ALWAYS_VISIBLE`](https://developer.android.com/reference/android/view/WindowManager.LayoutParams#SOFT_INPUT_STATE_ALWAYS_VISIBLE) is "ignored unless there is a focused view that returns true from View.onCheckIsTextEditor() when the window is focused", and `SHOW_IMPLICIT` has had no effect since API 36. Android's [keyboard visibility guide](https://developer.android.com/develop/ui/views/touch-and-input/keyboard-input/visibility) recommends the window's insets controller, whose call "is guaranteed to be scheduled after the window is focused". With the "always visible" mode and `showSoftInput`, the keyboard opened on the API 29 emulator but none showed on the API 36 one (CI, 2026-12-16). So from API 30, where the insets controller exists, the panel and the dialogs that open with the keyboard use it; API 29 keeps the earlier way. With that, the keyboard opened on the API 36 emulator too (CI, 2026-12-16). `SecretPadTest` reports what the panel's window and an accessibility service each saw.
- **A keyboard may stay closed on an emulator.** The API 36 and 37 emulators say they have a physical keyboard, and by default [`onEvaluateInputViewShown`](https://developer.android.com/reference/android/inputmethodservice/InputMethodService#onEvaluateInputViewShown()) then keeps the on-screen one hidden, unless the setting `show_ime_with_hard_keyboard` is on. With that on, HeliBoard 4.2 from F-Droid, chosen as the phone's keyboard, opened with the panel on API 36 with a number pad, the panel sat on top of it, and a PIN typed on it was accepted (2026-12-26).

Read from the reference only; **not yet seen on a phone**: that a recording made while the panel is open shows nothing of the keyboard, and how Samsung Keyboard behaves ([manual check](manual-checks.md#secrets-and-screens)). `SecretPadTest` checks the rest on the emulators.

### 29. When a periodic job runs (read 2026-12-16)

[`JobInfo.Builder.setPeriodic`](https://developer.android.com/reference/android/app/job/JobInfo.Builder#setPeriodic(long)): the job recurs "not more than once per period. You have no control over when within this interval this job will be executed". The page does not single out the first period, so the periodic job that arming schedules may run seconds later, and upkeep and the self-check with it. QuitLock relies on nothing about that timing: the self-check takes one lock (`POLICY_LOCK`) wherever it runs from, and repairs whatever has drifted. The device tests that change policy behind QuitLock's back hold the lock until their own self-check has looked (`Device.holdingPolicy`). `ArmTest` once failed on the API 29 emulator without it (CI, 2026-12-16): its self-check found nothing to repair, most likely because background upkeep had repaired it first.

### 30. A password field's dots (read 2026-12-17)

From the [`TextView.setSingleLine`](https://developer.android.com/reference/android/widget/TextView#setSingleLine(boolean)) reference: "sets the properties of this field (number of lines, horizontally scrolling, transformation method) to be for a single-line input". The transformation method is what draws a password as dots, so calling it after making the field a password field puts the text back in clear. `setInputType` does not do this: for a type without the multi-line flag it makes the field one line and keeps a password transformation (AOSP `TextView.setInputType`, which applies single line "only if we are not in password mode"). The phone PIN and password panel did exactly that, and its password showed in clear on the S20 FE with Samsung Keyboard (2026-12-17); it now leaves `setSingleLine` out.

A transformation also has to return a view of the text, not a copy. The field keeps what `getTransformation` returned and redraws it as the keyboard edits the text in place, as the platform's own password transformation does (AOSP `PasswordTransformationMethod.PasswordCharSequence`). QuitLock's extends `PasswordTransformationMethod`, so the field stays a password field for copying and accessibility, and returns a view whose every character is a dot, never the last one typed. `SecretPadTest` types into the field as a keyboard does and checks that only dots are drawn, for a PIN and a password; **still to see on a phone:** Samsung Keyboard on the S20 FE ([manual check](manual-checks.md#secrets-and-screens)).

### 31. Android's backup service with a device owner (read 2026-12-18)

The documentation of `DevicePolicyManager.setBackupServiceEnabled` (Android SDK sources, API 37) says: "By default, backup service is disabled on a device with device owner, and within a managed profile." Each user has its own backup service, which "manages the backup and restore mechanisms in that user", and disabling it "will prevent data from being backed up or restored"; a device owner's call applies to every user on the phone. QuitLock never calls it, so on a phone where QuitLock is the device owner, Android's own backup of the phone's apps and settings is presumably off from setup on. QuitLock's own data stays out of backups either way (item 25). The guide asks for a full backup before setup ([When something goes badly wrong](../guide/emergencies.md#save-what-you-can-first)), and whether QuitLock should turn the service back on is [open](decisions.md#android-backup-on-a-quitlock-phone-2026-12-18). From the documentation only; **not yet checked on a phone** ([manual check](manual-checks.md#backups-added-2026-12-18)).

### 32. Galaxy Wearable's plugins (seen 2026-12-19)

On a Galaxy S25 Ultra (SM-S938W) running One UI 9.0 (Android 17, API 37), armed, the app rules suspended two plugins once a watch and earbuds were paired, and Galaxy Wearable stopped working (owner's report). Read from the phone over adb in a debugging window the same day (`dumpsys package`, and `apksigner verify --print-certs` on each APK pulled):

| Package | Installed by (initiating package) | System app | Suspended |
|---|---|---|---|
| `com.samsung.wearable.watch7plugin` (Galaxy Watch7) | `com.samsung.android.app.watchmanager` (Galaxy Wearable) | No | Yes |
| `com.samsung.accessory.paranmgr` (Galaxy Buds) | `com.samsung.accessory.budsunitemgr` | No | Yes |
| `com.samsung.android.app.watchmanager` | `com.samsung.android.app.omcagent` (Samsung's setup agent), before arming | No | No (baseline) |
| `com.samsung.accessory.budsunitemgr` | Itself, an update to a preinstalled app | Yes | No (baseline) |

The plugins do not come from a store: the Samsung app that manages the device installs each one itself, and it is not a trusted installer, so the install policy took them for apps from an untrusted source. All four are signed with the same certificate, "Samsung Cert" (`CN=Samsung Cert, OU=DMC, O=Samsung Corporation`), SHA-256 `34df0e7a9f1cf1892e45c056b4973cd81ccf148a4050d11aea4ac5a65f900a42`. The two plugins are on the list in `Essentials.kt` with it, and the certificate is on its list of phone makers', so a plugin for another watch or earbuds, which has a name of its own, passes when a Samsung app signed with it installs it ([Enforcement](../design/enforcement.md#app-rules)).

### 33. Private DNS in strict mode, and network validation (read 2026-12-20)

What the fallback filter rests on ([Enforcement](../design/enforcement.md#the-fallback-filter)):

- **The platform's test cannot reach a fallback while the first host is down.** `setGlobalPrivateDnsModeSpecifiedHost` runs `PrivateDnsConnectivityChecker.canConnectToPrivateDnsServer(host)` in the calling app's process before it calls the system service (Android SDK sources, API 37: `android/app/admin/DevicePolicyManager.java`, `android/net/PrivateDnsConnectivityChecker.java`). That check makes an `InetSocketAddress(host, 853)`, which looks the name up through the phone's normal resolver, then makes a TLS handshake. In strict mode that resolver is the Private DNS host now set, so while it does not answer, the fallback's name cannot be looked up and the call returns `PRIVATE_DNS_SET_ERROR_HOST_NOT_SERVING` without changing anything. QuitLock writes the settings directly in that case, as it already does to restore a setting offline (item 12). The other way, on a working fallback, the test looks the first host up through the fallback, so it is a fair test of whether the first host answers.
- **A failing strict-mode host makes the network not validated.** In AOSP's NetworkStack (`NetworkMonitor.java`, `main`, read 2026-12-20), `EvaluatingPrivateDnsState` handles a strict-mode host that cannot be resolved or does not answer with `handlePrivateDnsEvaluationFailure()`, which reports `NETWORK_VALIDATION_RESULT_INVALID` and tries again later with a growing delay; only a success leads to `ValidatedState`. The HTTP and HTTPS probes run first. That the result clears `NET_CAPABILITY_VALIDATED` is ConnectivityService's part, which was not read. `NetworkCapabilities.isPrivateDnsBroken()` would say it outright, but it is a `@SystemApi`, not open to apps.
- **Reading it needs `ACCESS_NETWORK_STATE`.** `ConnectivityManager.getActiveNetwork`, `getNetworkCapabilities` and `registerDefaultNetworkCallback` require it. `NET_CAPABILITY_VALIDATED` and `NET_CAPABILITY_CAPTIVE_PORTAL` are public from API 23.
- **Not yet seen on a phone:** how soon Android notices a host that stops answering on a network it had validated, and so how soon the fallback is set ([manual check](manual-checks.md#filtering)).

### 34. What the DNS filters block (tested 2026-12-20)

The owner found CleanBrowsing's Family filter, the default until then, blocking Reddit and putting YouTube in Restricted Mode. Asked from a computer, over plain DNS to each filter's address and over DNS over TLS on port 853 to its host name, with the same answers both ways:

| Filter | Reddit | YouTube | SafeSearch forced | An adult site |
|---|---|---|---|---|
| CleanBrowsing Family (`family-filter-dns.cleanbrowsing.org`, 185.228.168.168) | Blocked (no address) | Restricted Mode (`restrictmoderate.youtube.com`'s address) | Google, Bing, DuckDuckGo, Brave Search, Ecosia | Blocked |
| CleanBrowsing Adult (`adult-filter-dns.cleanbrowsing.org`, 185.228.168.10) | Open | Unrestricted | Google, Bing, DuckDuckGo, Brave Search, Ecosia | Blocked |
| Cloudflare for families (`family.cloudflare-dns.com`, 1.1.1.3) | Open | Unrestricted | Google, Bing, DuckDuckGo; not Brave Search or Ecosia | Blocked (`0.0.0.0`) |

- Both new defaults serve DNS over TLS with certificates for their names: `*.cleanbrowsing.org` from Let's Encrypt, and `*.cloudflare-dns.com` from SSL.com.
- `one.one.one.one` resolves to 1.1.1.1 and 1.0.0.1, Cloudflare's own resolver, which is why the provider rule counts it as `cloudflare-dns.com` ([Config](../design/config.md)).
- CleanBrowsing's own pages disagree on whether the Adult filter enforces SafeSearch; the answers above say it does, on the five engines listed.
- Mullvad's public DNS, another candidate, closed on 2026-11-02.
- Lists change on the provider's side without notice. These are answers on one day, from one place, not promises.

### 35. The name and message Android shows for a device owner (read 2026-12-22)

From the [DevicePolicyManager reference](https://developer.android.com/reference/android/app/admin/DevicePolicyManager):

- `setOrganizationName` (API 24; a device owner from API 26) sets the name of the organisation managing the phone. Null clears it. No length limit is given.
- `setShortSupportMessage` (API 24) sets the message shown "in settings screens where functionality has been disabled by the admin". Null clears it, and past 200 characters it may be cut.
- **A device owner cannot read its name back.** `getOrganizationName` is for managed profiles only and throws `SecurityException` for a device owner (AOSP `DevicePolicyManagerService`, Android 10 and 16; both emulators in CI, 2026-12-22). Reading it first kept the name from being set at all. Both setters write nothing when the text is the same, so QuitLock sets them each time; the tests read the name from `dumpsys device_policy`.
- Neither follows the phone's language: the app must set it again when that changes.
- `setDeviceOwnerLockScreenInfo` is another text on the lock screen. It overrides the owner information the user wrote there and stops them changing it, so QuitLock does not use it.
- **Not yet seen on a phone:** where each phone maker shows the two, and whether a suspended app's dialog uses the message ([manual check](manual-checks.md#filtering)).

### 36. Looking names up while Private DNS changes (emulators, 2026-12-22)

Four things made the device tests fail now and then, first on GitHub and then on emulators here:

- **Private DNS set off and back to the same host can leave the phone without lookups for minutes** (API 29 and 36). Each change empties the network's list of DNS-over-TLS servers, and Android's network check fills it again once it has looked the host up. But if the check is still under way for that same host, it takes the host as looked up already and does not pass the addresses on; it then tries again with growing pauses (AOSP `NetworkMonitor.java`, `EvaluatingPrivateDnsState`, Android 16, and the emulators' logs). It fails closed: nothing is looked up unfiltered. QuitLock does this only when it puts back a setting that something else changed, moments after it was set. Not seen on a phone.
- **On API 29, a lookup under way as the network goes away can block for more than 100 seconds.**
- **CleanBrowsing's family filter does not look up Cloudflare's names, and the answer outlives it.** `family-filter-dns.cleanbrowsing.org` answers NXDOMAIN for `family.cloudflare-dns.com` and `one.one.one.one`. The adult filter, QuitLock's default fallback, answers both, and Cloudflare's family filter answers CleanBrowsing's. While the family filter is in use, the platform's test of a Cloudflare host (item 33) therefore fails even when that host works. On API 29 both names still failed at once, minutes after Private DNS was back to automatic, while other names were found.
- **After several Private DNS changes in a row, Android can move from Wi-Fi to mobile data and back,** when its network check fails in between. A connection made at that moment fails with "network is unreachable" (API 29, an emulator's log: the switch, and 49 ms later arming's check of the filter). Arming is then refused, and works when tried again.

So the device tests use Cloudflare's filters only. A test releases Private DNS before it waits for the network, waits before it arms again, takes "offline" from Android rather than from a failed lookup, and tries again when arming is refused because the filter did not answer (`Device.kt`).

### 37. The memory limit of an API 29 emulator (2026-12-22)

On GitHub, `UpdateTest` ran out of memory on an API 29 emulator where each app had 16 MB, too little for the two copies of the APK it holds.

- **The AOSP image has a race at boot.** It starts `zygote`, the process every app is copied from, about 0.1 s before `init.ranchu.rc` sets `dalvik.vm.heapsize` (log of an emulator here). If `zygote` reads the limit first, it takes Android's fallback of 16 MB, and so does every app until `zygote` starts again. `getprop` shows the right limit all the same.
- Reproduced here by starting `zygote` with no limit set: the same test failed with the same error. Restarting `zygote` alone (`ctl.restart`) with the limit set put it right each time. Restarting all of Android's framework (`stop`, `start`) crashed the emulator once in three tries.
- API 36's image sets the limit earlier. Only the emulator image is known to do this; it is not something seen on a phone.

So the test script reads the room `zygote` really has, and restarts it when that is too small (`fix_app_memory` in `scripts/lib/device-tests.sh`).

### 38. What the DNS filters answer for social media (tested 2026-12-23)

Asked from a computer, over plain DNS to Cloudflare for families (1.1.1.3) and CleanBrowsing Adult (185.228.168.10), with Cloudflare's unfiltered 1.1.1.1 beside them:

| Service | Hosts asked for | Both filters |
|---|---|---|
| X (Twitter) | `x.com`, `twitter.com`, `pbs.twimg.com`, `video.twimg.com`, `abs.twimg.com`, `ton.twimg.com` | Open |
| Bluesky | `bsky.app`, `cdn.bsky.app`, `video.bsky.app`, `video.cdn.bsky.app` | Open |
| Reddit | `reddit.com`, `i.redd.it`, `v.redd.it`, `preview.redd.it`, `external-preview.redd.it` | Open |
| Redgifs, a clip host | `redgifs.com`, and its `www`, `media` and `api` hosts | Blocked: `0.0.0.0` from Cloudflare, no such name from CleanBrowsing |
| Pixiv | `pixiv.net`, `www.pixiv.net`, `app-api.pixiv.net`, `oauth.secure.pixiv.net`, `i.pximg.net`, `s.pximg.net` | Open |
| Others | `tumblr.com`, `64.media.tumblr.com`, `cdn.discordapp.com`, `media.discordapp.net`, `telegram.org`, `t.me`, `i.imgur.com`, `mastodon.social` | Open |

- So the DNS filter does not explain why images X marks as explicit fail to load ([Content inside apps](../guide/content-in-apps.md)), unless X serves them from a host not in this list. The app's own lookups have not been watched.
- "Open" means the name resolves. It says nothing about what the app then shows.
- These are answers on one day, from one place, as in item 34.

### 39. Java 27 class files on Android (built and run 2026-12-24)

- Android's documentation names Java 17 as the newest language version and gives no newest class file. The D8 in Android plugin 9.5.3 (version 9.5.29) refuses class files newer than major version 71, which is Java 27.
- With Kotlin 2.5.0 and Java 27, the release APK refers to no Android or Java method missing from API 29 that the APK built for Java 17 did not refer to too, by the SDK's `api-versions.xml`. The device tests pass on API 29 and 36 emulators.
- Lint refuses to run on a Java older than the one built for, so it has the same toolchain ([Building](building.md#kotlin-and-java)).

### 40. AI chat sites, X, and blocking a service (tested 2026-12-25)

The owner found explicit images loading on X, and an AI role-play chat site opening in Chrome and Vivaldi. Asked from a computer as in item 38; the chat sites and X twice that day, with the same answers, and the reported site and X over DNS over TLS too:

| Kind of site | Asked for | Cloudflare for families | CleanBrowsing Adult |
|---|---|---|---|
| AI role-play and companion chat | 14 sites | Refuses none | Refuses 11 |
| Adult sites of other kinds | 8 sites | Refuses all | Refuses all |
| X (`x.com`, `twitter.com`, `pbs.twimg.com`, `video.twimg.com`) | 4 hosts | Open | Open |
| Bluesky, Reddit, Tumblr, Pixiv, Discord, Telegram, YouTube | Their main hosts | Open | Open |
| Sex education and health | 4 sites | Open | Refuses 1 |

- The sites are not named here, since that would be a list of ways round the filter. The three chat sites CleanBrowsing leaves open are general ones, which it may not count as adult.
- **DNS4EU's child filter and AdGuard's family filter** also refused every one of the 7 chat sites they were asked for, over DNS over TLS. DNS4EU's is offered to people in Europe and also blocks gambling; AdGuard's forces YouTube's Restricted Mode and blocks a dating app. Control D's family filter and OpenDNS FamilyShield refused none.
- **Speed is about the same.** Over one open DNS-over-TLS connection, 360 lookups each, from one computer: the median was 12 to 14 ms with Cloudflare and 13 to 16 ms with CleanBrowsing, with none failing. Connecting took 22 to 24 ms and 31 ms.
- **Cloudflare already knew the reported sites,** as "Adult themes" (owner, 2026-12-25, when reporting them). So its filter for families lets at least some sites in that category through.
- **Chrome's adult-site filter missed the site too.** It was on, on that phone (owner, 2026-12-25), so Google's classification does not count the site as an adult one.
- **Cloudflare takes reports** of sites that are wrongly blocked or allowed, anonymously, at `radar.cloudflare.com/categorization-feedback/` ([1.1.1.1 setup](https://developers.cloudflare.com/1.1.1.1/setup/)). How long a review takes is not said.
- **How Chrome matches a blocked site** ([URL blocklist filter format](https://support.google.com/chrome/a/answer/9942583)): an entry that is only a host covers its subdomains too, and a dot in front turns that off. The most specific entry decides, and between a blocked and an allowed one that are equally specific, the allowed one wins. So **Block a service** takes the service's own sites off the allowed sites. The same page says that apps showing pages with Android's WebView do not follow the browser's lists; they do follow one of their own (item 49).
- **Package names,** each found on the Play Store that day: `com.twitter.android` (X), `xyz.blueskyweb.app` (Bluesky), `com.reddit.frontpage` (Reddit), `com.tumblr` (Tumblr) and `jp.pxv.android` (Pixiv).

### 41. Two app icons to choose from (tested 2026-12-25)

An app shows another icon by having two launcher entries, each an `activity-alias` of the main screen with an icon of its own, and turning one on and the other off with `setComponentEnabledSetting` ([The phone app](../guide/phone-app.md#app)). On the API 29 and API 36 emulators, where not said otherwise:

- **An app may turn its own entries on and off** with no permission, armed or not, and with `DONT_KILL_APP` it keeps running.
- **`getLaunchIntentForPackage` names the entry that is on,** and the main screen can still be started by its own name, as setup does, with no launcher filter of its own.
- **The Recovery shortcut moves along.** Each alias names `shortcuts.xml` itself, and Android moves the shortcut to the one that is on.
- **A home-screen icon keeps its place** on Android's own home screen (Launcher3, API 36): through the update that replaced the main screen's entry with the aliases, and when the icon is changed. Other home screens are a [manual check](manual-checks.md#the-main-screen).
- **Android's settings show the application's icon,** which does not change.

### 42. Notifications and their permission (read 2026-12-19, seen 2026-12-26)

- **Asking.** From the [notification permission](https://developer.android.com/develop/ui/views/notifications/notification-permission) page: "Android 13 (API level 33) and higher supports a runtime permission for sending non-exempt" notifications, `POST_NOTIFICATIONS`. "If the user selects the don't allow option, your app can't send notifications unless it qualifies for an exemption." Swiping the dialog away leaves "the state of the notification permission" unchanged. The page does not say whether the dialog stops showing after two refusals, or whether turning notifications on in the app's settings grants the permission. So QuitLock's Settings row opens those settings rather than counting on the dialog ([Phone app](../guide/phone-app.md#notifications)).
- **Foreground services.** "Apps don't need to request the POST_NOTIFICATIONS permission in order to launch a foreground service." Without it, the user sees the service's notice "in the Task Manager" but not "in the notification drawer". So the connection and debugging window notices need nothing new, and appear in the drawer once notifications are allowed.
- **Ongoing notifications on Android 14.** From the [Android 14 behaviour changes](https://developer.android.com/about/versions/14/behavior-changes-all): users may now dismiss "non-dismissable foreground notifications", except "When the phone is locked" and "If the user selects a Clear all notification action". The use cases this does not apply to include "Device policy controller (DPC) and supporting packages for enterprise". The page does not say whether a device owner that is not an enterprise app counts as one, so the countdown notification may be dismissible. QuitLock does not rely on it either way: the main screen always shows the countdown ([No stealth](../design/invariants.md#no-stealth)).
- **The countdown itself.** From the [`Notification.Builder`](https://developer.android.com/reference/android/app/Notification.Builder) reference: `setChronometerCountDown` (API 24) "Sets the Chronometer to count down instead of counting up", if `setUsesChronometer(true)` was set; `setTimeoutAfter` (API 26) gives "a duration in milliseconds after which this notification should be canceled". `setPublicVersion` supplies "a replacement Notification whose contents should be shown in insecure contexts (i.e. atop the secure lockscreen)". So the notification counts down by itself, with no update every second, and is gone at the deadline instead of counting on below zero.

**On the API 37 emulator** (dev build, armed, 2026-12-26):

- **It works as read above.** Android's dialog came from **Allow notifications**, the notification counted down by itself, **Cancel this change** in it opened the main screen's confirmation, and cancelling there removed it.
- **It cannot be swiped away there:** Android gave it the flag `NO_DISMISS`, which only the system sets. That fits the exemption for device policy controllers quoted above.
- **While a computer is connected, Android puts it in one group with the connection notice,** by itself. The timer and **Cancel this change** then show after opening the group. Both are in the silent section, which is what Android groups by.

**Not yet seen on a phone** ([manual check](manual-checks.md#countdown-notification-added-2026-12-19)).

### 43. Which network addresses are local (2026-12-26)

The [Wi-Fi link](../protocol/wifi.md#when-the-phone-listens) listens only on addresses that the user's own network can reach. Java's `NetworkInterface` tells them apart, with no permission:

- **`InterfaceAddress.getBroadcast()`** ([reference](https://developer.android.com/reference/java/net/InterfaceAddress)) returns "the broadcast address or `null` if there is no broadcast address". `isPointToPoint()` ([reference](https://developer.android.com/reference/java/net/NetworkInterface)) says whether an interface is a link to one other end.
- **On the API 37 emulator** the Wi-Fi interface (`wlan0`) and the wired one (`eth0`) each have a broadcast address, and QuitLock listened on those two and on nothing else. The loopback interface has none.
- **Mobile data and VPNs** can have an address from a private range too, with other people behind it, so the range alone is not enough. As far as is known they have no broadcast address, and a VPN is a link to one other end. No emulator image shows a real mobile network: a [manual check](manual-checks.md#wi-fi-added-2026-12-26).
- **UDP broadcasts reach a socket bound to the wildcard address** on API 37 (device test, sent by the phone to its own network's broadcast address). Some real phones drop broadcasts while their screen is off, or need a multicast lock for them. QuitLock's screen is on while someone uses it, so none is taken; also a manual check.

### 44. The local network permission (read 2026-12-19, seen 2026-12-26)

From [Local network permission](https://developer.android.com/privacy-and-security/local-network-permission), for an app that targets Android 17 (API 37) or later:

- **`ACCESS_LOCAL_NETWORK` is a runtime permission** in the group of nearby devices. Without it, connections to and from the local network fail: opening one, accepting one, and sending or receiving UDP. The page names no exception for a device owner.
- **On the API 37 emulator, QuitLock as device owner did not have it** until the user answered. Android's dialog asked "Allow QuitLock to find, connect to, and determine the relative position of nearby devices?". Refused, QuitLock listened on nothing and its main screen said so; allowed, it listened a few seconds later.
- **`NetworkInterface` still lists the phone's addresses without it,** so QuitLock can tell "not allowed" from "no network".
- **A device owner could grant it to itself** with `setPermissionGrantState`. QuitLock does not ([No stealth](../design/invariants.md#no-stealth), [Decisions](decisions.md#wi-fi-2026-12-26)).
- **On Android 16 and earlier** there is no such permission, and nothing is asked.

### 45. What gives a browser or a VPN app away (2026-12-26)

735 apps were looked at from the outside: each one's manifest and the names of the libraries in it, not its code. 727 are from F-Droid: 400 picked at random from those that use the internet, and every VPN app, browser, wallet, messenger, password manager and launcher there. Eight are Google's and Android's own, from the server GrapheneOS installs them from. The apps on the Play Store are not among them, so the shares there may differ.

| Sign | Apps with it | What they are |
|---|---|---|
| A VPN service (guarded by `BIND_VPN_SERVICE`) | 79 | 77 are VPN, DNS or firewall apps by F-Droid's own categories. The others are the DuckDuckGo browser and a launcher |
| Firefox's engine (`libxul.so`) | 4 | All browsers. Tor Browser, looked at apart from these, has it too |
| Custom Tabs (a service for `android.support.customtabs.action.CustomTabsService`), without opening web links | 0 | Tor Browser is the one app found so |
| Tor (`libtor.so` and the like) | 23 | One browser, four VPN apps, and 18 others, mostly wallets and messengers |
| Handles web searches (`WEB_SEARCH`), without opening web links | 1 | A search launcher |

- **So Tor counts only in an app that calls itself a browser or a dark web app,** and handling web searches does not count at all ([Decisions](decisions.md#apps-with-a-vpn-and-browsers-that-hide-2026-12-26)).
- **Google Play services declares no VPN service** (version 264032035). That matters where it is an app like any other, as on GrapheneOS; elsewhere it came with the phone and is left alone.
- **On the API 37 emulator,** armed with an older build and then updated: RethinkDNS, installed and running before, was suspended at the first check, and personalDNSfilter, on the allowlist, was not. Tor Browser 16.0.4 was found by its Custom Tabs. Briar and the BitBanana wallet, which contain Tor, were not taken for browsers.
- **Looking into an app takes 5 to 14 ms** there, once per app and update. Not measured on a phone.
- **An app cannot hide that it has a VPN, but it can leave out the action.** Android's code (`Vpn.java`, `establish`, read in AOSP's main branch) refuses a VPN from a service that is not guarded by `BIND_VPN_SERVICE`. It looks the service up by its class name, so the intent filter the documentation asks for may be missing. QuitLock therefore looks for the permission, not the action. All 79 apps had both. A service that is switched off is found with `MATCH_DISABLED_COMPONENTS` (device test, `android/testapps/vpn`, which has neither the filter nor the service on).

### 46. Apps with their own DNS, or a whole system inside (2026-12-26)

The code of 726 F-Droid apps was searched, not run: those among its 5184 whose name or description has words for content from many sites, DNS and proxies, or Linux and terminals. The source of the ones that mattered was read after that. None was tried on a phone.

- **60 hold DNS over HTTPS of their own,** by the text `application/dns-message`, `/dns-query` or the like in their code. Many are VPN and DNS apps, which the VPN rule covers. Others are a password manager, a weather app, music players and messengers, so this cannot be a sign by itself.
- **In the comic readers, the torrent search and the Pixiv app** on the [standard blocklist](../guide/app-lists.md#the-standard-blocklist) it is a setting for what the app loads, so names are looked up out of the sight of the phone's Private DNS. All but the Pixiv app also have a switch or a label for sources with 18+ content.
- **17 hold `proot` or a PC emulator** (`libproot.so`, `libqemu-system-x86_64.so`), which run Linux without root. Code editors and AI helpers are among them, so this is no sign by itself either.
- **What such a system does with DNS was not tried.** Linux programs there read their own settings, and a desktop browser has its own DNS over HTTPS, so the filter cannot be counted on.

### 47. The screen lock as an approval (read and tested 2026-12-26)

Read on developer.android.com, then tried with a small app as device owner on AOSP emulators with API 29, 36 and 37, with a PIN and a fingerprint set up through the shell.

**The dialog**

- `BiometricPrompt.authenticate` needs `USE_BIOMETRIC`, a normal permission. Allowing `BIOMETRIC_STRONG or DEVICE_CREDENTIAL` together works from API 30.
- **API 36 and 37:** the right PIN and the right finger succeed. A wrong finger only shakes the dialog. After too many, Android moves on to the PIN by itself. Choosing the PIN instead of the finger works too. Back and Home both end with `BIOMETRIC_ERROR_USER_CANCELED`, and no screen lock with an error at once. The pattern screen opens; drawing one was not tried.
- **API 29:** the matching call there, `setDeviceCredentialAllowed`, works without a fingerprint. With one set up, choosing the PIN, or being moved to it after wrong fingers, reports `BIOMETRIC_ERROR_CANCELED` before the PIN screen opens, and a right PIN is then never reported. So QuitLock uses `KeyguardManager.createConfirmDeviceCredentialIntent` there, which returned `RESULT_OK` for the finger, for the PIN chosen instead, and for the PIN after too many wrong fingers. It opens as a screen of its own, and its answer reaches the app's screen before that screen's `onStart`.

**A key that ends with the lock**

- A keystore key made with `setUserAuthenticationRequired(true)` can be made only while there is a screen lock: `InvalidAlgorithmParameterException` otherwise.
- It survives changing the PIN with the old one. It is destroyed when the screen lock is removed, and stays so when a new one is set.
- A destroyed key looks different: on API 36 and 37 its name is gone, while on API 29 the name is there and `getKey` throws `UnrecoverableKeyException`. One that is still good throws `UserNotAuthenticatedException` when used, unless the phone was just unlocked.

Not checked: a real fingerprint sensor or face unlock, and other makers' dialogs ([Manual checks](manual-checks.md#secrets-and-screens)).

### 48. Search engines and copies of pages (2026-12-31)

**What the DNS filters do.** Asked from a computer, over plain DNS to each filter's address:

| Asked for | Cloudflare for families | CleanBrowsing Adult |
|---|---|---|
| Google, Bing, DuckDuckGo (`duckduckgo.com` and `www.`) | Safe results | Safe results |
| DuckDuckGo's `html.`, `lite.`, `start.` and `noai.` addresses | **Not locked** | Safe results |
| Yandex: `yandex.com`, `yandex.ru`, `ya.ru` and six country sites | The address of Yandex's family search | The same |
| Yandex: `yandex.kz`, `yandex.com.tr`, `yandex.com.ge` | **Not locked** | The address of Yandex's family search |
| Brave Search, Ecosia | **Not locked** | Safe results |
| Every other search engine [on the list](../guide/browsers.md#search-engines) | **Not locked** | Not locked; `4get.ca` is refused |
| Whole-page translators, web archives and web proxies [on the list](../guide/browsers.md#web-proxies-and-copies-of-pages) | Open, but for six of archive.today's seven addresses, which it refuses | Open |

- "Not locked" means the filter gives the engine's ordinary address. The owner saw adult results on Brave Search and others, with every filter of QuitLock's on (issue #46).
- `bing.com` without `www.`, and Yandex's sites for some other countries, only send the browser on to an address that is locked.
- **Left off the list:** Swisscows, which says it has no unfiltered results; search engines made for one country or language; and AI answer sites.

**Chromium's lists** (source, branch `main`, read 2026-12-31):

- **It reads at most 1500 entries** of `URLBlocklist` (`kMaxUrlFiltersPerPolicy`, 1000 until December 2024) and ignores the rest. A config's list may hold 1000, so QuitLock puts its own first.
- An entry with a path (`yandex.kz/search`) covers every page whose path starts that way, on subdomains too. Seen in WebView 133 on emulators with API 29 and 36.
- **A policy overrules an extension.** `chrome.proxy` settings that an extension makes give way to `ProxyMode` ([Chrome's documentation](https://developer.chrome.com/docs/extensions/reference/api/types)). That fits what the owner saw in Vivaldi, where Proton VPN and Tor extensions did not connect on an armed phone (reported 2026-12-31), though why they failed was not looked into.

### 49. Blocked sites in pages an app shows (read and tested 2026-12-31)

Android's WebView has two Chromium policies for lists of sites, which it reads from the managed configuration of **the app that shows the page**: `com.android.browser:URLBlocklist` and `com.android.browser:URLAllowlist` (Chromium source, `android_webview/`, `AwPolicyProvider`; the policy's definition says `webview_android:86-`). Google's [help page](https://support.google.com/chrome/a/answer/9942583) says that apps with a WebView do not follow blocked sites, so it was tried, with a small app and a device owner on AOSP emulators:

| WebView | Android | Result |
|---|---|---|
| 133 | 16 (API 36) | A blocked host, its subdomain and a blocked path fail with `ERR_BLOCKED_BY_ADMINISTRATOR`. Other pages do not |
| 133, installed by hand | 10 (API 29) | The same |
| 74, the image's own | 10 (API 29) | Nothing is blocked: it is from before the policy |

- **A change reaches a running app** a moment later, without a restart. The page being opened at that instant may still load.
- **An app can read its own managed configuration** (`RestrictionsManager.getApplicationRestrictions`), these lists included. So QuitLock gives apps nothing that says something about the user.
- **Uninstalling the app does not remove the setting,** on Android 10 and 16: it is still there when the app is installed again.
- **It is quick:** for 58 apps on Android 16, setting 100 entries took 32 ms and reading them back 14 ms; for 46 apps on Android 10, 103 ms and 57 ms.
- `AppPagesTest` checks the page itself on every run of the device tests with a recent enough WebView: Android 16 and 17, not the Android 10 image.

Not checked: a phone maker's build, and whether any app behaves differently because it has a managed configuration at all ([Manual checks](manual-checks.md#ways-round-that-any-app-could-have)).

## Other findings

- **`DISALLOW_ADD_MANAGED_PROFILE` is always in force on a device with a device owner,** armed or not, and clearing it as device owner has no effect (API 36 and API 29 emulators). The app still applies it at arm, which is harmless, and it goes away when device owner is cleared.
- **`ACTION_DELETE` for the app's own package needs `REQUEST_DELETE_PACKAGES`.** Without it the system uninstaller refuses silently. The app declares it; the user still confirms in the system prompt.
- **The API 37.0 AOSP emulator image (revision 6)** did not boot on 2026-11-17: `system_server` crashed in a loop in `AdvancedProtectionService`. On 2026-12-26 the same revision booted with emulator 37.2.13, and every device test passed on it. The device tests in CI still run on API 36 and API 29.
- **Android 17 does not force-stop a device owner from a shell:** `am force-stop` on QuitLock logs "Ignoring request to force stop protected package", and the app keeps running (API 37 emulator, not armed, 2026-12-26).
