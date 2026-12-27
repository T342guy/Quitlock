---
title: "Everyday use"
description: "Living with an armed phone: connecting to look at it, changing a setting, apps that were suspended, and updating the app."
---

> [!TIP]
> **In short:** once armed, QuitLock needs nothing from you day to day. To look at it or change a setting, plug the phone into your computer, unlock it, and press **Connect to phone** in the desktop app. Any change that weakens protection waits out your delay, and can be cancelled on the phone.

## Reaching the phone

Plug the phone in, unlock it, and press **Connect to phone** in the [desktop app](desktop-app.md). There is nothing to tap on the phone: QuitLock answers while the phone is unlocked. A locked phone is refused, and the desktop app asks you to unlock it.

How the computer reaches the phone depends on the phone's state and on your computer:

- **Not armed (or a dev build):** USB debugging is on, and the computer uses it.
- **Armed, on Linux:** QuitLock keeps USB debugging off, so the computer uses the USB accessory instead. The first time, Android asks which app to open for the QuitLock CLI: choose QuitLock and tick **Always**. While the cable stays in, file transfer is off; unplug to get it back.
- **Armed, on Windows:** Windows' own driver for the phone blocks the accessory, so the computer needs USB debugging. In QuitLock on the phone, tap **Allow USB debugging (5 min)** first; it turns off by itself after 5 minutes, or when you tap **Turn off USB debugging**.

**Over Wi-Fi,** if you turned that on and set this computer up for it, no cable is needed: open QuitLock on the phone, on the same network as the computer. It is meant for an armed phone on Windows too, where a cable needs USB debugging ([Without a cable](desktop-app.md#without-a-cable)).

If no connection works at all, a change can travel as a file instead ([From the command line](#from-the-command-line)).

## Looking

In the desktop app, the **Phone** page shows the state, any countdown and the self-check, and **History** lists the changes made to QuitLock. On the phone, the main screen shows the state and any countdown; **History** lists recent changes, and **Settings**, **Protection** shows the protection in force.

## Changing a setting

In the desktop app, open **Settings**, make your changes, and read the **Review** panel: it says which changes tighten protection and which loosen it. Then press **Sign and send** and type your key's PIN or password ([The desktop app](desktop-app.md#settings)).

To block or allow apps, press **Choose apps…** there: it lists the apps on the phone by name ([Choosing apps](desktop-app.md#choosing-apps)). The phone has the same list, in **Settings**, **Protection** and in **Checks and apps**.

On the phone: **Settings**, **Protection**, and tap the setting. Then **Review**, and **Approve and send** with your phone PIN or password, the same as your key's.

Either way, the same rules apply:

- A change that only **tightens** protection applies at once.
- Anything that **loosens** it waits out the delay on the phone (3 to 72 hours, as you set it), with a countdown that anyone holding the phone can cancel at once. If you allow QuitLock's notifications, the countdown shows there too ([The phone app](phone-app.md#notifications)).
- Only one such change can count down at a time.
- Shortening the delay is itself loosening, and waits out the old delay.
- A new DNS filter is checked from the computer first. The phone only finds out that a filter does not work when it switches to it: arming would fail, and an armed phone would have no working internet. If the new filter does not answer, you are told, and it is sent only if you confirm. A new fallback filter is checked the same way.

## Blocking a service

The DNS filter cannot tell adult posts on a social media service from the others ([Content inside apps](content-in-apps.md)). If one is a problem for you, block all of it:

- **In the desktop app:** **Settings**, **Block a service**, then the service. Look at the review and press **Sign and send**.
- **On the phone:** **Settings**, **Protection**, **Block a service**, then the service. Review it, and approve it with your phone PIN or password.

This adds the service's app to **Blocked apps** and its web sites to **Blocked sites**, so it works on any phone with QuitLock, whatever its version. It only tightens, so it applies at once. To unblock the service, remove those entries: that waits out the delay.

Blocked sites work in Chrome and Vivaldi. Another app can still show a page from the service inside itself.

## Apps that were suspended

With the default settings, an app installed from anywhere but the Play Store or F-Droid is suspended, and so is any browser QuitLock cannot configure, even one that came with the phone ([Browsers](browsers.md)), and any app with a VPN ([Apps with a VPN](app-lists.md#apps-with-a-vpn)). The phone lists the suspended apps and why, under **Checks and apps**, and so does the desktop app's Phone page.

To allow one, tap **Allow** next to it on the phone and approve the change, or press **Allow…** in the desktop app and send the change. To allow several at once, use **Choose apps…** in either. Either way it is a loosening change, so it waits out the delay.

## Updating the app

In the desktop app: **Phone**, then under **QuitLock app**, **Update from GitHub…** or **Update from a file…**.

The phone does not look for updates itself. It reminds you to once a week, and **See the newest version** there opens the release page, so you can tell without a computer whether there is one ([Update reminder](phone-app.md#update-reminder)).

An update installs at once, even on an armed phone, and needs only your approval, not your partners'. The phone installs it only if it is the same app, signed with the same key, and not an older version; it then installs without asking and restarts. The desktop app checks the same things first and shows both versions ("1.0.0 to 1.0.1"). A dev build cannot update itself.

One exception: a phone still running version 1.0.0-rc1 treats an update as a loosening change. While armed it waits out the delay and can be cancelled on the phone, and with partners it needs their approval too. The desktop app says so before you send it. Once that phone is updated, later updates install at once.

## From the command line

Everything on this page can be done from a terminal too ([CLI reference](cli-reference.md)).

**Reaching the phone.** Each command connects by itself and says what it is waiting for. A locked phone is asked to unlock, and the command waits a minute. `--transport usb`, `adb` or `wifi` picks one way.

**No working connection?** `exit request`, `config push`, `update` and `enrol` take `--to-file <path> --device-id <ID>`, with the device ID QuitLock shows under **Leave or recover**, and write the signed file without connecting. Copy the file to the phone and tap **Import bundle from file**.

**Looking:**

```
quitlock status     # state, mode, countdown, self-check
quitlock dash       # a live view: overview, history, config; q quits
quitlock log pull   # the full history of changes, with its hash chain checked
```

**Changing a setting:**

```
quitlock config edit
```

It opens the phone's settings in your text editor (`$VISUAL` or `$EDITOR`; otherwise nano or vi, or Notepad on Windows). Save and close, and it sends what you changed. To keep the settings in a file instead, `quitlock config pull quitlock.toml`, edit it, then `quitlock config push quitlock.toml`. The CLI shows every change and whether it tightens or loosens, and before sending a loosening one asks "Send it?" (skip that with `--yes`). A new DNS filter host that does not answer is sent only if you say yes.

**Allowing a suspended app:** add it to `allowlist` (a browser to `browser_allowlist`) and `config push`. `quitlock status` lists the suspended apps too.

**Updating the app:**

```
quitlock update --github     # or: quitlock update <apk>
```

The CLI refuses the version the phone already has, unless you add `--reinstall`; the desktop app asks instead. `--github` checks the download against the release's `SHA256SUMS` (set `GH_TOKEN` for a private repository). A dev build is reinstalled with `adb install -t -r` instead.

**Drafts:** `--draft` on a command that changes something sends it unsigned. It waits on the phone until you approve it there with your phone PIN or password.
