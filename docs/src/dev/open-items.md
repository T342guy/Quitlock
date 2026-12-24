---
title: "Open items"
description: "What has not been checked yet in QuitLock, and what is known to be missing."
---

What has not been checked yet, and what is known to be missing. Decisions waiting for the owner are under [Decisions](decisions.md#open), and what may come next is in the [Roadmap](roadmap.md).

## To do

What must happen before the first release (added 2026-12-15).

- [ ] **The release rehearsal** on the spare phone with a throwaway key, for what tester mode cannot show ([manual check](manual-checks.md#release-rehearsal-before-the-first-release)).
- [ ] **Partners:** several partners have not been tried at all, on one computer or on two, and one partner only with two key folders on one computer ([manual checks](manual-checks.md#partners-added-2026-12-16-release-build-or-tester-mode)).
- [ ] **Whether the USB debugging switch can be turned on again while armed.** In tester mode on the S20 FE adb turns off at arming; whether Settings blocks the switch, or lets it on until QuitLock turns it off again, is still to be seen ([manual check](manual-checks.md#the-debugging-window-release-build-armed)).
- [ ] **Android developer verification and self-updates:** setup over adb is not affected, but whether verification applies when QuitLock installs its own update is not said anywhere ([platform facts](platform-facts.md), item 27). Registering the package for full distribution would settle it.
- [ ] **The real release key:** made on 2026-12-17, with its certificate hash recorded in [Releasing](releasing.md) ([Decisions](decisions.md#the-release-key-2026-12-17)). The `release` environment's secrets were set the same day. Still to do: confirm the `QUITLOCK_RELEASE_CERT_SHA256` repository variable and the tag ruleset, a second offline backup, and deleting the v0.1.0 test tag and draft.
- [ ] **The first runs of the Device tests workflow** ([Testing](testing.md#in-ci)), and fixes to it if they fail.


## Not yet checked

- **Real phones.** Two so far. A Samsung Galaxy S20 FE on Android 13 (2026-12-01, dev build): setup, arming, the policies and connecting over adb worked; on 2026-12-03, with a tester build armed, the USB accessory worked; in tester mode, changes, removal and teardown worked (owner, by 2026-12-16). A Samsung Galaxy S25 Ultra on Android 17, One UI 9.0 (2026-12-19), set up and armed with release 1.0.0-rc1, the first release build armed on a phone: the debugging window worked, and two Samsung plugins were suspended until 1.0.0-rc2 ([platform facts](platform-facts.md), item 32). Other makers and the rest of [Manual checks](manual-checks.md) are still to do. Other phones will come from contributors' reports ([Tested devices](../guide/tested-devices.md)).
- **The USB accessory in detail** ([platform facts](platform-facts.md), item 22). It worked on the S20 FE with an armed tester build; not yet checked: the switch from each USB mode, the attach dialog and "Always", reads, writes and packet ends, re-enumeration when adb is switched, unplugging.
- **Milestone 13 on any device.** On 2026-11-17 the emulators' QEMU crashed during boot on the development computer (both API 36 and API 29), so the device suite has not run. On the Galaxy S20 FE (2026-12-01) setup and the rebuilt main screen were used; Settings, Propose a change, the developer tools and the theme were not checked item by item. Run `scripts/emulator-test.sh` and the milestone 13 items in [Manual checks](manual-checks.md) before relying on them. The [Device tests](testing.md#in-ci) workflow (added 2026-12-15) runs the suite on GitHub; its first run is still to come.
- **The clock receiver** ([Delays](../design/delays.md#clock-changes)): Android documents that `ACTION_TIME_CHANGED` still reaches a manifest receiver ([Platform facts](platform-facts.md), item 24), and unit and device tests cover the checkpoint, but no phone or emulator has delivered the broadcast to QuitLock yet ([Manual checks](manual-checks.md#changes-over-time-release-build)).
- **The release workflow on GitHub:** its first run is the first tag. The musl and Windows CLI builds, the attestation, and reproducing CI's own builds.
- **Windows:** CI builds the CLI and the desktop app and runs their tests on Windows, but neither has been used against a phone there, nor have its adb drivers. The message box shown when the desktop app's window cannot open has not been seen.
- **Fixes from the 2026-12-04 review that only a phone can show:** an update across a process kill, the tamper watch after it trips, the Leave screen at rest, the self-check going on past a failing step, and a partner phone PIN reset refused without a partner key ([Manual checks](manual-checks.md#review-fixes-added-2026-12-04)).
- **Argon2id on a low-end phone** (item 21), and an accessibility service's own screenshot of the PIN screen (item 18).
- **The adb shell** ([platform facts](platform-facts.md), item 16): `device_config`, `cmd overlay`, `cmd role`, `cmd netpolicy`, secure and system settings were not tried; manufacturer builds add their own commands. Wireless debugging could not be tried on an emulator.
- **The tamper watch in a release build with adb really switched off.**
- **Android's backup on a QuitLock phone** ([platform facts](platform-facts.md), item 31): off by default with a device owner, from Android's documentation, and not yet seen on a phone ([manual check](manual-checks.md#backups-added-2026-12-18)). Whether QuitLock should turn it back on is [open](decisions.md#android-backup-on-a-quitlock-phone-2026-12-18).
- **Arming with a waiting change and a countdown on a device:** arming turns adb off, which ends a scripted emulator run.
- **A Wi-Fi network's own proxy** (added 2026-12-20). QuitLock clears a global proxy and tells Chrome and Vivaldi to ignore proxies, but a proxy set on one Wi-Fi network in its settings stays. Android's documentation says web pages shown inside other apps (WebView) use the system's proxy unless the app chooses otherwise ([ProxyController](https://developer.android.com/reference/androidx/webkit/ProxyController)). So such a proxy, pointing at a proxy app on the phone that runs without a VPN (Orbot, v2rayNG, Shadowsocks and the like, in their proxy-only modes), may carry pages inside apps around the DNS filter. Not tried on a phone. The best-known proxy apps are on the [standard blocklist](../guide/app-lists.md) since; if the way works, any other proxy app would serve too, so the per-network proxy itself could be watched for.
- **What other apps still show** (added 2026-12-23). Only X (Twitter) and Bluesky have been looked at, and why X's marked images fail to load is not known ([Content inside apps](../guide/content-in-apps.md)). Everything else is a list of questions in [Manual checks](manual-checks.md#content-inside-apps-added-2026-12-23).
- **A restriction that stayed on in one device test run** (2026-12-23). On one API 29 emulator, `PolicyTest` failed twice in a row: `no_add_user` was in force before arming, and clearing it as device owner did not lift it. The same build passed on two new API 29 emulators and on API 36. The cause is not known: it may be the emulator, but a restriction left behind would matter to [Teardown is complete](../design/invariants.md#teardown-is-complete). If it happens again, keep the output of `adb shell dumpsys user`, which shows what holds the restriction.

## Known gaps

- **[Released phones stay reachable](../design/invariants.md#released-phones-stay-reachable) has no check of its own.** Every released phone so far speaks connection protocol 2, the only one the desktop programs speak, so nothing is broken today. But no test keeps a released phone's hello, status and bundle formats, and nothing would fail if a change dropped them.
- **The self-check's problem texts are English, built in Kotlin,** and go to the event log and the CLI as text. Translating them needs stable problem codes in the log format, which is a protocol change of its own.
- **Screen readers cannot read the PIN panel,** by design: hiding what is typed, and QuitLock's own keys, from accessibility services hides them from screen readers too.
- **Android 13 and later may not show the connection notification,** since QuitLock does not ask to post notifications.
