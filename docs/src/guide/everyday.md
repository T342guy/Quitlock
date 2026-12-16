---
title: "Everyday use"
---

> [!TIP]
> **In short:** once armed, QuitLock needs nothing from you day to day. To look at it or change a setting, plug the phone into your computer, unlock it, and press **Connect to phone** in the desktop app. Any change that weakens protection waits out your delay, and can be cancelled on the phone.

## Reaching the phone

Plug the phone in, unlock it, and run the command, or press **Connect to phone** in the [desktop app](desktop-app.md), which shows the phone, changes its settings and approves changes in a window. How the phone is reached applies to both. There is nothing to tap: QuitLock answers any command while the phone is unlocked, and the command answers at once or says what to do. A locked phone is refused; the command asks you to unlock it and waits a minute.

- **Not armed (or a dev build):** USB debugging is on, and the computer uses adb.
- **Armed, on Linux:** QuitLock keeps USB debugging off, so the computer uses the USB accessory. The first time, Android asks which app to open for the QuitLock CLI: choose QuitLock and tick Always. While the cable stays in, file transfer is off; unplug to get it back.
- **Armed, on Windows:** Windows' own driver for the phone blocks the accessory, so the computer needs adb. In QuitLock on the phone, tap **Allow USB debugging (5 min)** first; it turns off by itself after 5 minutes, or when you tap **Turn off USB debugging**.
- **Command line:** `--transport usb` or `--transport adb` picks one way.
- **No working connection?** `exit request`, `config push`, `update` and `enrol` take `--to-file <path> --device-id <ID>`, with the device ID QuitLock shows under **Leave or recover**, and write the signed file without connecting. Copy the file to the phone and tap **Import bundle from file**.

## Looking

In the desktop app, the **Phone** page shows the state, any countdown and the self-check, and **History** lists recent changes. On the phone, the main screen shows the state and any countdown; **History** lists recent changes, and Settings shows the protection in force.

From the command line:

```
quitlock status     # state, mode, countdown, self-check
quitlock dash       # a live view: overview, history, config; q quits
quitlock log pull   # the full history of changes, with its hash chain checked
```

## Changing a setting

In the desktop app, open **Settings**, make your changes, and read the **Review** panel: it says which changes tighten protection (they apply at once) and which loosen it (they wait out the delay). Then press **Sign and send** and type your key's PIN or password ([The desktop app](desktop-app.md#settings)).

From the command line:

```
quitlock config edit
```

It opens the phone's settings in your text editor (`$VISUAL` or `$EDITOR`; otherwise nano or vi, or Notepad on Windows). Save and close, and it sends what you changed. To keep the settings in a file instead, `quitlock config pull quitlock.toml`, edit it, then `quitlock config push quitlock.toml`.

A new DNS filter host is checked from the computer first: the phone only finds out it does not work when it switches to it, so arming would fail, and an armed phone would have no working internet. If it does not answer, the CLI says so and sends nothing unless you say yes.

Either way, the CLI shows every change and whether it tightens or loosens. A change that only tightens applies at once. Anything else waits out the delay on the phone (3 to 72 hours, as set in the config), shown with a countdown that can be cancelled with one tap; before sending one, the CLI asks "Send it?" (skip that with `--yes`). Only one such change can count down at a time. Shortening the delay is itself loosening, and waits out the old delay.

On the phone: Settings, then **Propose a change**. Edit, review, then **Approve and send** with your phone PIN or password, the same as your key's. The same rules apply.

## Apps that were suspended

With the default settings, an app installed from anywhere but the Play Store or F-Droid is suspended, and so is any browser QuitLock cannot configure, even one that came with the phone ([Browsers](browsers.md)). The phone lists suspended apps and why, and so do the desktop app's Phone page and `quitlock status`. To allow one, tap **Allow** next to it on the phone and approve the change, or **Allow…** in the desktop app and send the change, or add it to `allowlist` (a browser to `browser_allowlist`) and `config push`. Either way it is a loosening change.

## Updating the app

In the desktop app: **Phone**, then under **QuitLock app**, **Update from GitHub…** or **Update from a file…**. With the CLI:

```
quitlock update --github     # or: quitlock update <apk>
```

An update is a loosening change too: while armed it waits out the delay and can be cancelled on the phone. The phone installs it only if it is the same app, signed with the same key, and not an older version; it then installs without asking and restarts. The desktop app and the CLI show both versions ("1.0.0 to 1.0.1") and check the same things first, so a delay never ends in a refusal. The CLI refuses the version the phone already has, unless you add `--reinstall`; the desktop app asks. `--github` checks the download against the release's `SHA256SUMS` (set `GH_TOKEN` for a private repository). A dev build cannot update itself; reinstall it with `adb install -t -r`.

## Drafts

`--draft` on a command that changes something sends it unsigned. It waits on the phone until you approve it there with your phone PIN or password.
