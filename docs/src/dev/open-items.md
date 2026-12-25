---
title: "Open items"
description: "What has not been checked yet in QuitLock, and what is known to be missing."
---

What has not been checked yet, and what is known to be missing. Decisions waiting for the owner are under [Decisions](decisions.md#open), and what may come next is in the [Roadmap](roadmap.md).

## To do

What must happen before 1.0.0.

- [ ] **Partners:** several partners have not been tried at all, on one computer or on two, and one partner only with two key folders on one computer ([manual checks](manual-checks.md#partners-added-2026-12-16-release-build-or-tester-mode)).
- [ ] **Protecting releases:** a ruleset on GitHub for tags `v*`, so only maintainers can push them (none on 2026-12-24; the `release` environment's own `v*` filter, which keeps the signing key to version tags, is in place), and a second offline backup of the release key, without which no phone could be updated if the first were lost ([Releasing](releasing.md)). The key itself has signed every release since 1.0.0-rc1.
- [ ] **Android developer verification:** register `org.quitlock` with Google once the owner's identity check, pending since 2026-12-24, is done ([steps](releasing.md#registering-with-google-once)). It should be finished before verification reaches every installation source in 2027: updates of unregistered apps will be refused, and an armed phone might then not be able to update itself ([platform facts](platform-facts.md), item 27).

## Not yet checked

- **Real phones.** Two so far. A Samsung Galaxy S20 FE on Android 13 (2026-12-01, dev build): setup, arming, the policies and connecting over adb worked; on 2026-12-03, with a tester build armed, the USB accessory worked; in tester mode, changes, removal and teardown worked (owner, by 2026-12-16). A Samsung Galaxy S25 Ultra on Android 17, One UI 9.0 (2026-12-19), set up and armed with release 1.0.0-rc1, the first release build armed on a phone: the debugging window worked, and two Samsung plugins were suspended until 1.0.0-rc2 ([platform facts](platform-facts.md), item 32). Since then the release rehearsal, self-updates and the USB accessory have worked, and the USB debugging setting is hidden while armed (owner, 2026-12-24). Other makers and the rest of [Manual checks](manual-checks.md) are still to do. Other phones will come from contributors' reports ([Tested devices](../guide/tested-devices.md)).
- **Milestone 13's screens, item by item.** Setup and the rebuilt main screen were used on the Galaxy S20 FE (2026-12-01); Settings, Propose a change, the developer tools and the theme are still to be gone through ([Manual checks](manual-checks.md#added-in-milestone-13-any-build-unless-noted)). The device test suite runs on GitHub ([Testing](testing.md#in-ci)).
- **The clock receiver** ([Delays](../design/delays.md#clock-changes)): Android documents that `ACTION_TIME_CHANGED` still reaches a manifest receiver ([Platform facts](platform-facts.md), item 24), and unit and device tests cover the checkpoint, but no phone or emulator has delivered the broadcast to QuitLock yet ([Manual checks](manual-checks.md#changes-over-time-release-build)).
- **Checking a release from outside.** The release workflow has built and signed every release since 1.0.0-rc1. Not yet recorded: checking a release's attestation, and rebuilding one to compare it with what CI made ([Releasing](releasing.md)).
- **Windows:** CI builds the CLI and the desktop app and runs their tests on Windows, but neither has been used against a phone there, nor have its adb drivers. The message box shown when the desktop app's window cannot open has not been seen.
- **Fixes from the 2026-12-04 review that only a phone can show:** an update across a process kill, the tamper watch after it trips, the Leave screen at rest, the self-check going on past a failing step, and a partner phone PIN reset refused without a partner key ([Manual checks](manual-checks.md#review-fixes-added-2026-12-04)).
- **Argon2id on a low-end phone** (item 21), and an accessibility service's own screenshot of the PIN screen (item 18).
- **The adb shell** ([platform facts](platform-facts.md), item 16): `device_config`, `cmd overlay`, `cmd role`, `cmd netpolicy`, secure and system settings were not tried; manufacturer builds add their own commands. Wireless debugging could not be tried on an emulator.
- **The tamper watch in a release build with adb really switched off.**
- **Android's backup on a QuitLock phone** ([platform facts](platform-facts.md), item 31): off by default with a device owner, from Android's documentation, and not yet seen on a phone ([manual check](manual-checks.md#backups-added-2026-12-18)). Whether QuitLock should turn it back on is [open](decisions.md#android-backup-on-a-quitlock-phone-2026-12-18).
- **Arming with a waiting change and a countdown on a device:** arming turns adb off, which ends a scripted emulator run.
- **A Wi-Fi network's own proxy** (added 2026-12-20). QuitLock clears a global proxy and tells Chrome and Vivaldi to ignore proxies, but a proxy set on one Wi-Fi network in its settings stays. Android's documentation says web pages shown inside other apps (WebView) use the system's proxy unless the app chooses otherwise ([ProxyController](https://developer.android.com/reference/androidx/webkit/ProxyController)). So such a proxy, pointing at a proxy app on the phone that runs without a VPN (Orbot, v2rayNG, Shadowsocks and the like, in their proxy-only modes), may carry pages inside apps around the DNS filter. Not tried on a phone. The best-known proxy apps are on the [standard blocklist](../guide/app-lists.md) since; if the way works, any other proxy app would serve too, so the per-network proxy itself could be watched for.
- **What other apps still show** (added 2026-12-23). Only X (Twitter) and Bluesky have been looked at, and neither is filtered ([Content inside apps](../guide/content-in-apps.md)). Everything else is a list of questions in [Manual checks](manual-checks.md#content-inside-apps-added-2026-12-23).
- **AI chat sites the default DNS filter misses** (added 2026-12-25). They stay open on the default settings until Cloudflare adds them ([Decisions](decisions.md#ai-chat-sites-and-x-2026-12-25)). Still to do: the owner's reports to Cloudflare, then asking its filter again ([Manual checks](manual-checks.md#other-apps)).
- **A restriction that stayed on in one device test run** (2026-12-23). On one API 29 emulator, `PolicyTest` failed twice in a row: `no_add_user` was in force before arming, and clearing it as device owner did not lift it. The same build passed on two new API 29 emulators and on API 36. The cause is not known: it may be the emulator, but a restriction left behind would matter to [Teardown is complete](../design/invariants.md#teardown-is-complete). If it happens again, keep the output of `adb shell dumpsys user`, which shows what holds the restriction.

## Known gaps

- **[Released phones stay reachable](../design/invariants.md#released-phones-stay-reachable) has no check of its own.** Every released phone so far speaks connection protocol 2, the only one the desktop programs speak, so nothing is broken today. But no test keeps a released phone's hello, status and bundle formats, and nothing would fail if a change dropped them.
- **The self-check's problem texts are English, built in Kotlin,** and go to the event log and the CLI as text. Translating them needs stable problem codes in the log format, which is a protocol change of its own.
- **Screen readers cannot read the PIN panel,** by design: hiding what is typed, and QuitLock's own keys, from accessibility services hides them from screen readers too.
- **Android 13 and later may not show the connection notification,** since QuitLock does not ask to post notifications.
