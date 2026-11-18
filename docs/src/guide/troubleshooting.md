# Troubleshooting

## "Waiting for the phone" and nothing happens

- On the phone, open QuitLock and tap **Connect to PC**. A session is only ever opened there.
- Is the cable a data cable? Charging-only cables show nothing at all.
- **Linux:** if the CLI says this computer may not open the phone over USB, run `quitlock setup --udev`, then unplug and replug.
- The first time, Android asks which app to open for the QuitLock CLI. Choose QuitLock and tick **Always**. If you dismissed it, unplug and plug in again.
- **Windows,** or `--transport adb`: on an armed phone, tap **Connect with USB debugging**, not Connect to PC.

## Installing the APK by tapping it fails

- **"The package appears to be invalid"** with a dev build: dev builds are marked test-only, and Android's installer refuses those on purpose, so a dev build cannot be mistaken for a real install. Install it over USB instead: `quitlock setup` or `quitlock provision <apk>` do that, or `adb install -t -r <apk>`.
- **"This app may be harmful"** (Play Protect): Google has not seen the app before, it is not from the Play Store, and it asks for device-admin powers. Tap More details, then Install anyway. Play Protect may offer to send the app to Google for scanning; QuitLock does not need that. Installing with `adb` or the CLI shows the same warning on some phones.

## adb says "unauthorized" or "offline"

- **Unauthorized:** unlock the phone and accept "Allow USB debugging?", ticking "Always allow from this computer". If no prompt appears, unplug and plug in again, or revoke USB debugging authorisations in Developer options and retry.
- **Offline:** unplug and plug in again; restart adb with `adb kill-server`.
- **No permissions** (Linux): run `quitlock setup --udev`. The rule covers adb too.

## Setup refuses to make QuitLock the device owner

The CLI shows what Android's message means, with Android's own words below it. The usual causes:

| Android says (in part) | Meaning |
|---|---|
| accounts on the device | An account is still on the phone. Remove every account (Settings, Accounts), then try again. |
| several users, more than one user | There are extra users or profiles (a work profile, Secure Folder, a guest). Remove them. |
| already set, already has a device owner | Another app is the device owner. Only one can be, and it cannot be taken over. |
| profile owner | An app is a profile owner (a work profile or similar). Remove that profile first. |
| already provisioned | Setup is complete and something is still present: usually an account or an extra user. |
| unknown admin, invalid component | QuitLock is not installed, or not the expected build. |
| not active admin | Android had not finished cleaning up after an earlier attempt. Try again. |
| not allowed to set the device owner | The phone does not let adb set a device owner. On Xiaomi, turn on "USB debugging (Security settings)" and turn off MIUI optimisation in Developer options. |

`quitlock provision --check` lists what is in the way without changing anything.

## The session ended early

The phone's history says why. "Something was changed over USB" means the tamper watch saw a change an adb shell made (a proxy, an app installed over USB, a restriction lifted) and ended the session; the self-check then undid it. A session also ends at its time limit: 15 minutes over the accessory, 5 with USB debugging.

## Problems the self-check reports

- **A proxy in the old `http_proxy` setting:** remove it during a session with USB debugging, `adb shell settings delete global http_proxy`.
- **QuitLock is restricted in the background** (only adb can set that; Settings cannot lift it): during a session with USB debugging, `adb shell cmd appops set dev.t342.quitlock RUN_ANY_IN_BACKGROUND allow`.
- **Battery optimization:** tap the line on the main screen and allow the exemption.

## "The key file is damaged" or "wrong PIN or password"

Three tries are given. If the PIN or password is truly lost, restore the key from its recovery phrase (`quitlock key restore`), or see [Lost key](keys.md#lost-key).

## A change was refused

The phone and the CLI say why in plain words. The common ones: the bundle was made for another phone, has expired (bundles last 24 hours, or 7 days when they need a partner), or is older than the last change the phone accepted (check the computer's clock); or another change is already counting down or waiting for approval.
