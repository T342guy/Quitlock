---
title: "Open items"
---

What has not been checked yet, and what is known to be missing. Decisions waiting for the owner are under [Decisions](decisions.md#open).

## To do

Fixes and checks found in the review of 2026-12-14, not yet made. Each gives the problem, the proposed fix and what it needs.

Before the first release (added 2026-12-15):

- [ ] **The release rehearsal** on the spare phone with a throwaway key ([manual check](manual-checks.md#release-rehearsal-before-100)).
- [ ] **Android developer verification:** find out whether Google's verification of Android developers affects installing QuitLock over adb at setup, or its own updates, on certified phones, and whether the project must register. Record the answer in [platform facts](platform-facts.md).
- [ ] **The real release key:** make it, back it up offline, set the CI secrets and the certificate hash ([Releasing](releasing.md)), and delete the v0.1.0 test tag and draft with its secrets.
- [ ] **Settle "Crediting time spent switched off"** ([Decisions](decisions.md#crediting-time-spent-switched-off-2026-12-14)).
- [ ] **The first runs of the Device tests workflow** ([Testing](testing.md#in-ci)), and fixes to it if they fail.

From the review of 2026-12-14:

- [ ] **Check that the USB debugging switch is blocked on a real phone.** See the manual check [Developer options while armed](manual-checks.md#the-debugging-window-release-build-armed).

## Not yet checked

- **Real phones.** One so far: a Samsung Galaxy S20 FE on Android 13 (2026-12-01, dev build): setup, arming, the policies and connecting over adb worked; on 2026-12-03, with a tester build armed, the USB accessory worked. Other makers, a release build, and the rest of [Manual checks](manual-checks.md) are still to do.
- **The USB accessory in detail** ([platform facts](platform-facts.md), item 22). It worked on the S20 FE with an armed tester build; not yet checked: the switch from each USB mode, the attach dialog and "Always", reads, writes and packet ends, re-enumeration when adb is switched, unplugging.
- **Milestone 13 on any device.** On 2026-11-17 the emulators' QEMU crashed during boot on the development computer (both API 36 and API 29), so the device suite has not run. On the Galaxy S20 FE (2026-12-01) setup and the rebuilt main screen were used; Settings, Propose a change, the developer tools and the theme were not checked item by item. Run `scripts/emulator-test.sh` and the milestone 13 items in [Manual checks](manual-checks.md) before relying on them. The [Device tests](testing.md#in-ci) workflow (added 2026-12-15) runs the suite on GitHub; its first run is still to come.
- **The clock receiver** ([Delays](../design/delays.md#clock-changes)): Android documents that `ACTION_TIME_CHANGED` still reaches a manifest receiver ([Platform facts](platform-facts.md), item 24), and unit and device tests cover the checkpoint, but no phone or emulator has delivered the broadcast to QuitLock yet ([Manual checks](manual-checks.md#changes-over-time-release-build)).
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
- **Screen readers cannot read the PIN keypad,** by design: hiding its keys from accessibility services hides them from screen readers too.
- **Android 13 and later may not show the connection notification,** since QuitLock does not ask to post notifications.
