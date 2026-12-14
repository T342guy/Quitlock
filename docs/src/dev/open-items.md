---
title: "Open items"
---

What has not been checked yet, and what is known to be missing. Decisions waiting for the owner are under [Decisions](decisions.md#open).

## To do

Fixes and checks found in the review of 2026-12-14, not yet made. Each gives the problem, the proposed fix and what it needs.

- [ ] **Save the countdown when the clock changes.** The countdown's checkpoint is saved only when something reads it: the main screen, a computer, or the periodic job every 15 minutes. QuitLock does not listen for `ACTION_TIME_CHANGED`. So a forward jump of the wall clock, followed by a power-off before the next checkpoint, is credited at the next boot as time spent switched off, and can end a countdown early. Settings and adb cannot set the time, but automatic time comes from unauthenticated network time (NTP), which a router the user controls can answer with a future time; the locked DNS filter does not prevent this, since redirecting NTP needs no DNS. Not tried on a device.
  - **Fix:** a manifest receiver for `ACTION_TIME_CHANGED` that brings the countdown up to date (`DelayEngine.current()`), so a jump is absorbed as it happens, as `DelayTest` already requires within a boot. No new permission, no protocol change.
  - **Needs:** a check on an emulator that the broadcast reaches a stopped app (record it in [Platform facts](platform-facts.md)); a test; then [Delays](../design/delays.md) and the [threat model](../design/threat-model.md) updated.
  - **Left open after it:** a jump during boot, before the boot receiver's checkpoint; and the decision [Crediting time spent switched off](decisions.md#crediting-time-spent-switched-off-2026-12-14).
- [ ] **A second fallback that closes the debugging window.** If QuitLock's process dies during a window (a crash, or memory pressure), a one-off job closes it about a minute after the 5-minute limit. An adb shell in that window can cancel QuitLock's jobs (`cmd jobscheduler cancel`), and if the process also dies, adb then stays on until the next boot or until QuitLock is opened. Unlikely, since `am force-stop` is ignored and `am kill` leaves the foreground service alone, but it is the one way a window could outlast its limit.
  - **Fix:** also set an inexact alarm (`AlarmManager.set`, no new permission) for the end of each window, in `DebugWindow`, that runs the same close. `cmd jobscheduler cancel` does not touch alarms.
  - **Needs:** a test beside `AdbLockTest`; a check that the shell cannot cancel another app's alarm; [Platform facts](platform-facts.md), item 16, and the [threat model](../design/threat-model.md) updated.
- [ ] **Make a system proxy useless in browsers.** A global proxy is the one change an adb shell can make that gets around the DNS filter, and Android turns a stored `http_proxy` back into a global proxy at every boot, before QuitLock's boot check clears it ([Platform facts](platform-facts.md), item 16).
  - **Fix:** add Chromium's `ProxyMode` policy, set to `direct`, to the managed configuration every configured browser gets, so it ignores a system proxy.
  - **Needs:** first, confirm in Chrome's policy list that `ProxyMode` applies on Android (not yet confirmed: the policy pages could not be read when this was written). Then a phone test as in [Testing a browser](../guide/browsers.md#testing-a-browser): `chrome://policy` and `vivaldi://policy` show it, and with a proxy set the browser still loads pages directly.
- [ ] **Check that the USB debugging switch is blocked on a real phone.** See the manual check [Developer options while armed](manual-checks.md#the-debugging-window-release-build-armed).

## Not yet checked

- **Real phones.** One so far: a Samsung Galaxy S20 FE on Android 13 (2026-12-01, dev build): setup, arming, the policies and connecting over adb worked; on 2026-12-03, with a tester build armed, the USB accessory worked. Other makers, a release build, and the rest of [Manual checks](manual-checks.md) are still to do.
- **The USB accessory in detail** ([platform facts](platform-facts.md), item 22). It worked on the S20 FE with an armed tester build; not yet checked: the switch from each USB mode, the attach dialog and "Always", reads, writes and packet ends, re-enumeration when adb is switched, unplugging.
- **Milestone 13 on any device.** On 2026-11-17 the emulators' QEMU crashed during boot on the development computer (both API 36 and API 29), so the device suite has not run. On the Galaxy S20 FE (2026-12-01) setup and the rebuilt main screen were used; Settings, Propose a change, the developer tools and the theme were not checked item by item. Run `scripts/emulator-test.sh` and the milestone 13 items in [Manual checks](manual-checks.md) before relying on them.
- **The release workflow on GitHub:** its first run is the first tag. The musl and Windows CLI builds, the attestation, and reproducing CI's own builds.
- **Windows:** CI builds the CLI and the desktop app and runs their tests on Windows, but neither has been used against a phone there, nor have its adb drivers. The message box shown when the desktop app's window cannot open has not been seen.
- **Fixes from the 2026-12-04 review that only a phone can show:** an update across a process kill, the tamper watch after it trips, the Leave screen at rest, the self-check going on past a failing step, and a partner phone PIN reset refused without a partner key ([Manual checks](manual-checks.md#review-fixes-added-2026-12-04)).
- **Two people on two computers:** the partner flows were run with two key folders on one machine.
- **Argon2id on a low-end phone** (item 21), and an accessibility service's own screenshot of the PIN screen (item 18).
- **The adb shell** ([platform facts](platform-facts.md), item 16): `device_config`, `cmd overlay`, `cmd role`, `cmd netpolicy`, secure and system settings were not tried; manufacturer builds add their own commands. Wireless debugging could not be tried on an emulator.
- **The tamper watch in a release build with adb really switched off.**
- **Arming with a waiting change and a countdown on a device:** arming turns adb off, which ends a scripted emulator run.

## Known gaps

- **The self-check's problem texts are English, built in Kotlin,** and go to the event log and the CLI as text. Translating them needs stable problem codes in the log format, which is a protocol change of its own.
- **No command lists the phone's suspended apps from the CLI;** the phone's screen shows them.
- **Screen readers cannot read the PIN keypad,** by design: hiding its keys from accessibility services hides them from screen readers too.
- **Device-to-device transfer is not excluded.** On Android 12 and later, `android:allowBackup="false"` stops cloud backup but not a transfer to a new phone, so QuitLock's stored state (owner public keys, phone-secret hashes, the config, the armed flag) could be copied there. A `data_extraction_rules.xml` that excludes every domain would stop it; not added yet (2026-12-07).
- **Android 13 and later may not show the connection notification,** since QuitLock does not ask to post notifications.
