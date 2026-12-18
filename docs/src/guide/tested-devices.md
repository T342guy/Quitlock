---
title: "Tested devices"
---

> [!TIP]
> **In short:** so far QuitLock has run on Android emulators and one real phone, a Samsung Galaxy S20 FE on Android 13. On any other phone, treat setup as a first test, on a phone you could wipe.

QuitLock relies on Android's device-owner features, and phone makers change those in small ways. This page lists the phones and emulators QuitLock has run on, what was checked and what was not. Until your phone or a close relative of it is here, treat setup on it as a first test: use a phone you can wipe, and a dev build first ([tester mode](../dev/building.md#tester-mode) to try it as a release behaves).

## Phones

| Phone | Android | Build | Date | Result |
|---|---|---|---|---|
| Samsung Galaxy S20 FE | 13 (One UI) | Dev | 2026-12-01 | <span class="ql-tag ok">Works</span> for what was checked; see below |
| Samsung Galaxy S20 FE | 13 (One UI) | Tester, armed | 2026-12-03 | <span class="ql-tag ok">Works</span>: the USB accessory from Linux |
| Samsung Galaxy S20 FE | 13 (One UI) | Tester, armed | By 2026-12-16 | <span class="ql-tag ok">Works</span>: changes, removal and teardown |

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
| Whether the USB debugging switch can be turned on again while armed | <span class="ql-tag todo">Not yet clear</span>: adb is turned off at arming; whether Settings blocks the switch is still to be checked |
| Several partners, and one partner on a computer of their own | <span class="ql-tag todo">Not yet</span> |
| Allow USB debugging (5 min) on an armed phone | <span class="ql-tag todo">Not yet</span>: needs a release build, or tester mode, armed |
| Browsers, dev build (2026-12-05): Samsung Internet, Firefox, Opera, Opera Mini, DuckDuckGo and Tor suspended; Vivaldi honours every setting; Chrome and Brave refuse blocked sites ([Browsers](browsers.md)) | <span class="ql-tag ok">Works</span>, after fixes (Tor was missed at first) |
| F-Droid installed from its web site while armed (2026-12-05) | <span class="ql-tag ok">Works</span>, after a fix: it was suspended |
| Self-update, a delayed exit, Chrome's other managed settings item by item | <span class="ql-tag todo">Not yet</span> |
| From a Windows computer | <span class="ql-tag todo">Not yet</span> |

One thing learned: after the phone switched USB modes, the computer's adb server stopped listing it until it was restarted (`adb kill-server`). [Troubleshooting](troubleshooting.md#adb-lists-no-phone-though-usb-debugging-is-on) has the fix.

## Emulators

QuitLock was developed on Android's emulators until milestone 12 (November 2026), with the device test suite (`scripts/emulator-test.sh`, see [Testing](../dev/testing.md)). What they confirmed is recorded item by item in [Platform facts](../dev/platform-facts.md).

| Emulator | Android | Used for |
|---|---|---|
| API 29 image | 10, the oldest QuitLock supports | <span class="ql-tag ok">Device owner, adb control, app rules, updates</span> |
| API 36 image | 16 | <span class="ql-tag ok">All of the above, plus connecting over adb</span> |

Emulators have no Chrome and no USB accessory, and they cannot show what a phone maker changes. Since 2026-11-17 both images crash at boot on the development computer, so later milestones have not run there ([Open items](../dev/open-items.md)).

## Adding your phone

If you set QuitLock up on another phone, please fill in [Tested on my phone](https://github.com/T342guy/Quitlock/issues/new?template=6-device-report.yml), which asks for:

- the phone's maker and model, and its Android version;
- which build you used (release, dev, or dev in tester mode), and the app and CLI versions (`quitlock status` shows the app's, `quitlock --version` the CLI's);
- your computer's system (Linux or Windows);
- which of the [manual checks](../dev/manual-checks.md) you went through, and what happened, especially anything that differed from what they expect.

Leave out account names, your device ID and anything from your history you would rather keep private. A security problem goes to the [security policy](https://github.com/T342guy/Quitlock/security/policy) instead.
