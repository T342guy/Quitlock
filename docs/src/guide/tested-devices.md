---
title: "Tested devices"
description: "The phones and emulators QuitLock has run on, what was checked on each, and how to report a phone of your own."
---

> [!TIP]
> **In short:** so far QuitLock has run on Android emulators and two real phones, both Samsung: a Galaxy S20 FE on Android 13 and a Galaxy S25 Ultra on Android 17. On any other phone, treat setup as a first test, on a phone you could wipe.

QuitLock relies on Android's device-owner features, and phone makers change those in small ways. This page lists the phones and emulators QuitLock has run on, what was checked and what was not. Until your phone or a close relative of it is here, treat setup on it as a first test: use a phone you can wipe, and a dev build first ([tester mode](../dev/building.md#tester-mode) to try it as a release behaves).

## Phones

| Phone | Android | Build | Date | Result |
|---|---|---|---|---|
| Samsung Galaxy S20 FE | 13 (One UI) | Dev | 2026-12-01 | <span class="ql-tag ok">Works</span> for what was checked; see below |
| Samsung Galaxy S20 FE | 13 (One UI) | Tester, armed | 2026-12-03 | <span class="ql-tag ok">Works</span>: the USB accessory from Linux |
| Samsung Galaxy S20 FE | 13 (One UI) | Tester, armed | By 2026-12-16 | <span class="ql-tag ok">Works</span>: changes, removal and teardown |
| Samsung Galaxy S25 Ultra | 17 (One UI 9.0) | Release 1.0.0-rc1, armed | 2026-12-19 | <span class="ql-tag ok">Works</span> for what was checked; two Samsung plugins were suspended, fixed in 1.0.0-rc2; see below |

### Samsung Galaxy S20 FE, Android 13

The owner's own test phone, set up from a Linux computer over adb.

| Checked | Result |
|---|---|
| `quitlock setup` from start to end: preflight, install, device owner, enrolment | <span class="ql-tag ok">Works</span> |
| The settings chosen in setup reach the phone, and read back the same | <span class="ql-tag ok">Works</span> |
| Arming | <span class="ql-tag ok">Works</span> |
| The policies in effect once armed | <span class="ql-tag ok">Works</span> |
| CLI commands over adb with nothing tapped on the phone (`quitlock status` in 0.4 seconds) | <span class="ql-tag ok">Works</span> |
| The USB accessory (Linux, adb off), with a tester build armed (2026-12-03) | <span class="ql-tag ok">Works</span>, after a fix to the program ([Changelog](../dev/changelog.md), milestone 17); the details in [Manual checks](../dev/manual-checks.md#usb-accessory-linux-computer-release-build-armed) are still to do |
| Tester mode, armed (reported by the owner by 2026-12-16): changes apply after their delay, removal and teardown; adb turns off at arming and the desktop program reconnects over the USB accessory by itself | <span class="ql-tag ok">Works</span> |
| Several partners, and one partner on a computer of their own | <span class="ql-tag todo">Not yet</span> |
| Allow USB debugging (5 min) on an armed phone | <span class="ql-tag todo">Not yet</span>: needs a release build, or tester mode, armed |
| Browsers, dev build (2026-12-05): Samsung Internet, Firefox, Opera, Opera Mini, DuckDuckGo and Tor suspended; Vivaldi honours every setting; Chrome and Brave refuse blocked sites ([Browsers](browsers.md)) | <span class="ql-tag ok">Works</span>, after fixes (Tor was missed at first) |
| F-Droid installed from its web site while armed (2026-12-05) | <span class="ql-tag ok">Works</span>, after a fix: it was suspended |
| A delayed exit, Chrome's other managed settings item by item | <span class="ql-tag todo">Not yet</span> |
| From a Windows computer | <span class="ql-tag todo">Not yet</span> |

One thing learned: after the phone switched USB modes, the computer's adb server stopped listing it until it was restarted (`adb kill-server`). [Troubleshooting](troubleshooting.md#adb-lists-no-phone-though-usb-debugging-is-on) has the fix.

### Samsung Galaxy S25 Ultra, Android 17

The owner's own phone (model SM-S938W, One UI 9.0), set up and armed with release 1.0.0-rc1 on 2026-12-19. It is the first phone with Android 17 to run QuitLock, and the first to run a release build armed.

| Checked | Result |
|---|---|
| Setup and arming with release 1.0.0-rc1 | <span class="ql-tag ok">Works</span> |
| **Allow USB debugging** (5 min) on the armed phone, with adb working in that window | <span class="ql-tag ok">Works</span> |
| A Galaxy Watch7 and Galaxy Buds paired after arming | <span class="ql-tag no">Failed</span> in 1.0.0-rc1: Samsung's own apps install each device's plugin, and they are not trusted installers, so both plugins were suspended and Galaxy Wearable stopped working ([Platform facts](../dev/platform-facts.md), item 32). Fixed in 1.0.0-rc2; not yet seen on the phone |
| The update from 1.0.0-rc1 to 1.0.0-rc2, which waits out the delay on a phone running 1.0.0-rc1 ([manual check](../dev/manual-checks.md#changes-over-time-release-build)) | <span class="ql-tag todo">Not yet</span> |

Nothing else has been reported from this phone yet.

### Release builds since

Reported by the owner on 2026-12-24, without saying on which of the two phones.

| Checked | Result |
|---|---|
| The release rehearsal: what only a release build shows ([manual check](../dev/manual-checks.md#release-rehearsal-before-the-first-release)) | <span class="ql-tag ok">Works</span> |
| QuitLock updating itself | <span class="ql-tag ok">Works</span> |
| The USB accessory in everyday use, after setup | <span class="ql-tag ok">Works</span> |
| USB debugging while armed | <span class="ql-tag ok">Works</span>: Android hides that part of the menu, so it cannot be turned on again |

## Emulators

QuitLock was developed on Android's emulators until milestone 12 (November 2026), with the device test suite (`scripts/emulator-test.sh`, see [Testing](../dev/testing.md)). What they confirmed is recorded item by item in [Platform facts](../dev/platform-facts.md).

| Emulator | Android | Used for |
|---|---|---|
| API 29 image | 10, the oldest QuitLock supports | <span class="ql-tag ok">Device owner, adb control, app rules, updates</span> |
| API 36 image | 16 | <span class="ql-tag ok">All of the above, plus connecting over adb</span> |

Emulators have no Chrome and no USB accessory, and they cannot show what a phone maker changes. Both images run the device test suite on GitHub after each change to the phone app ([Testing](../dev/testing.md#in-ci)).

## Adding your phone

If you set QuitLock up on another phone, please fill in [Tested on my phone](https://github.com/T342guy/Quitlock/issues/new?template=6-device-report.yml) on GitHub, whether it worked well or not. The advisory [Compatibility reports wanted](../advisories/compatibility-reports.md) says which phones would help most, what the form asks and where to find each answer. If you went through any of the [manual checks](../dev/manual-checks.md), say what happened, especially anything that differed from what they expect.

A security problem goes to the [security policy](https://github.com/T342guy/Quitlock/security/policy) instead.
