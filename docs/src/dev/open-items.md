# Open items

What has not been checked yet, and what is known to be missing. Decisions waiting for the owner are under [Decisions](decisions.md#open).

## Not yet checked

- **Real phones.** One so far: a Samsung Galaxy S20 FE on Android 13 (2026-12-01, dev build): setup, arming, the policies and connecting over adb worked. Other makers, a release build, and the rest of [Manual checks](manual-checks.md) are still to do.
- **The USB accessory on a phone** ([platform facts](platform-facts.md), item 22): the switch from each USB mode, the attach dialog and "Always", reads, writes and packet ends, re-enumeration when adb is switched, unplugging.
- **Milestone 13 on any device.** On 2026-11-17 the emulators' QEMU crashed during boot on the development computer (both API 36 and API 29), so the device suite has not run. On the Galaxy S20 FE (2026-12-01) setup and the rebuilt main screen were used; Settings, Propose a change, the developer tools and the theme were not checked item by item. Run `scripts/emulator-test.sh` and the milestone 13 items in [Manual checks](manual-checks.md) before relying on them.
- **The release workflow on GitHub:** its first run is the first tag. The musl and Windows CLI builds, the attestation, and reproducing CI's own builds.
- **Windows:** the CLI type-checks for it, but has not run there, nor have its adb drivers.
- **Two people on two computers:** the partner flows were run with two key folders on one machine.
- **Argon2id on a low-end phone** (item 21), and an accessibility service's own screenshot of the PIN screen (item 18).
- **The adb shell** ([platform facts](platform-facts.md), item 16): `device_config`, `cmd overlay`, `cmd role`, `cmd netpolicy`, secure and system settings were not tried; manufacturer builds add their own commands. Wireless debugging could not be tried on an emulator.
- **The tamper watch in a release build with adb really switched off.**
- **Arming with a waiting change and a countdown on a device:** arming turns adb off, which ends a scripted emulator run.

## Known gaps

- **The self-check's problem texts are English, built in Kotlin,** and go to the event log and the CLI as text. Translating them needs stable problem codes in the log format, which is a protocol change of its own.
- **No command lists the phone's suspended apps from the CLI;** the phone's screen shows them.
- **Screen readers cannot read the PIN keypad,** by design: hiding its keys from accessibility services hides them from screen readers too.
- **Android 13 and later may not show the connection notification,** since QuitLock does not ask to post notifications.
