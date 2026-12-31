---
title: "Troubleshooting"
description: "Fixes for common problems. Most are the connection between the computer and the phone: unlock the phone, use a data cable, and plug it in again."
---

> [!TIP]
> **In short:** most problems are the connection between the computer and the phone. Unlock the phone, use a cable that carries data, and plug it in again. The desktop app and the CLI say in words what they are waiting for.

Try these first:

1. **Unlock the phone.** QuitLock does not answer while it is locked.
2. **Use a data cable.** Many cheap cables only charge; with one of those, the computer sees nothing at all.
3. **Unplug the phone and plug it in again,** and watch the phone for a question to answer (allow USB debugging, or which app to open: choose QuitLock and tick **Always**).
4. **Read what the desktop app or the CLI says.** Both explain in words what they are waiting for.

If that does not help, find your problem below. If something has gone badly wrong, such as the app not opening at all or a lost key, see [When something goes badly wrong](emergencies.md).

## A command cannot reach the phone

The desktop app and the CLI say what is wrong. Besides the checks above:

- **"did not answer over adb":** QuitLock on the phone is missing or older than the CLI. `quitlock update` cannot help, since it needs the app to answer. On a phone not set up yet, `quitlock setup` installs the matching app. On a phone where QuitLock is already the device owner, install the APK of the same version as the CLI over adb: `adb install -r quitlock-<version>.apk` (`adb install -t -r` for a dev build). It must be signed by the same key as the app on the phone.
- **Linux:** if this computer may not open the phone over USB, use **Allow USB access…** on the desktop app's Phone page ([USB access on Linux](desktop-app.md#usb-access-on-linux)) or run `quitlock setup --udev`, then unplug and replug.
- The first time over the USB accessory, Android asks which app to open for the QuitLock CLI. Choose QuitLock and tick **Always**. If you dismissed it, unplug and plug in again.
- **Windows,** or `--transport adb`, on an armed phone: in QuitLock, tap **Allow USB debugging (5 min)** first.

## Wi-Fi does not find the phone

[Connecting without a cable](desktop-app.md#without-a-cable) needs all of these:

- **It is turned on:** on the phone, **Settings**, **Extras**, **Connect over Wi-Fi**.
- **QuitLock is open on the phone, and the phone is unlocked.** It stops answering 3 minutes after you leave it. The main screen, under **Computer**, shows the phone's address while it can be reached, and says what is wrong otherwise.
- **Both are on the same network.** Mobile data does not count, a VPN on the computer can get in the way, and guest networks and some public ones keep devices apart. If the computer still finds nothing, type the address from the phone's screen: **Not found on Wi-Fi? Type the phone's address** in the desktop app, or `--address` on the command line.
- **Android 17 and later:** QuitLock may use the local network. If you refused, tap **Allow the local network** on the main screen.
- **This computer is still set up.** "The phone no longer takes this computer" means that its key was removed, a year has passed, or **Forget computers on Wi-Fi** was used on the phone. Plug the phone in and set the computer up again.

If none of that helps, a cable always works.

## adb lists no phone, though USB debugging is on

The adb server on the computer can miss a phone that came back after switching USB modes (for example after the USB accessory was used). Restart it: `adb kill-server`, then `adb devices`. If the phone then shows as "unauthorized", see below.

## The phone says "Almost set up"

QuitLock is the device owner, but your key and settings never arrived, so setup stopped partway. Run setup again, on the desktop app's **Set up** page or with `quitlock setup`: it keeps QuitLock as it is and goes on to your key and settings. If you have the settings saved, `quitlock enrol --config quitlock.toml` sends them directly.

## Arming fails because of the DNS filter

The phone tests the DNS filter host when it switches to it, and refuses to arm if the host does not answer DNS over TLS. Check the phone is online. If it is, the host is probably wrong. Change it in the desktop app's **Settings**, where **Check** tries it from the computer, or with `quitlock config edit`, which checks the new one before sending it (`quitlock config validate <file>` checks a saved file).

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

## USB debugging turned off early

The phone's history says why. "Something was changed over USB" means the tamper watch saw a change an adb shell made (a proxy, an app installed over USB, a restriction lifted) and turned USB debugging off; the self-check then undid the change. Otherwise it turns off after 5 minutes.

## Problems the self-check reports

- **A proxy in the old `http_proxy` setting:** remove it while USB debugging is allowed, `adb shell settings delete global http_proxy`.
- **QuitLock is restricted in the background** (only adb can set that; Settings cannot lift it): while USB debugging is allowed, `adb shell cmd appops set org.quitlock RUN_ANY_IN_BACKGROUND allow`.
- **Battery optimization:** tap the self-check line on the main screen, then **Leave QuitLock out of battery optimization**, and allow it.

## A search engine or an archive does not open

Chrome or Vivaldi, or an app that shows web pages, says the page is blocked by your organization or administrator, for a site that is not adult and not on your **Blocked sites**. QuitLock blocks some sites itself: search engines that cannot be held to SafeSearch, web proxies, web archives and pages translated by Google ([Sites QuitLock blocks](browsers.md#sites-quitlock-blocks)). If searching from the address bar fails, choose another search engine in the browser's settings, such as Google, Bing or DuckDuckGo. To open one of these sites anyway, add it to **Allowed sites**, spelled as on that page.

## "The key file is damaged" or "wrong PIN or password"

Three tries are given. If the PIN or password is truly lost, restore the key from its recovery phrase (in the desktop app, People, **Restore from a recovery phrase**, or `quitlock key restore`), or see [Lost key](keys.md#lost-key).

## A change was refused

The phone and the CLI say why in plain words. The common ones: the bundle was made for another phone, has expired (bundles last 24 hours, or 7 days when they need a partner), or is older than the last change the phone accepted (check the computer's clock); or another change is already counting down or waiting for approval.
