---
title: "Leaving"
description: "How to remove QuitLock: at once if it is not armed, or by requesting an exit and waiting out your delay if it is. You can always leave."
---

> [!TIP]
> **In short:** you can always leave. If QuitLock is not armed, tap **Remove now** on the phone. If it is armed, request an exit (in the desktop app: **Phone**, then **Request exit…**), wait out your delay, and confirm the uninstall. Lost your key? Tap **Pair a new key** on the phone and make a new one.

How to remove QuitLock depends on its state, which the phone's status screen always shows at the top.

| State on the phone | How to remove it | Wait |
|---|---|---|
| Not the device owner (setup never finished) | Uninstall it like any app | None |
| **Not armed** | In QuitLock, under **Leave or recover**, tap **Remove now**, then confirm the uninstall prompt | None |
| **Armed** | Request an exit, wait out the delay, then confirm the uninstall prompt | The delay tier in your config |
| Armed, key lost | Pair a new key first, then request an exit | As above. With a partner, pairing the new key takes at least 72 hours first |

Removal always ends the same way: QuitLock undoes everything it set (see the last section), stops being the device owner, and only then opens Android's uninstall prompt. If that prompt is dismissed, uninstall QuitLock later from Settings like any app.

## Not armed

Nothing is enforced yet, so removal is instant. Open QuitLock, go to **Leave or recover**, tap **Remove now** and confirm. If it reports that removal did not finish (for example, the phone went offline while Private DNS was being returned to automatic), tap it again: each step is safe to repeat.

## Armed: requesting an exit

An exit is a loosening change, so it waits out the delay tier of the config in force (3, 12, 24 or 72 hours). Shortening the tier first does not help: that is itself a loosening change and waits out the old delay.

1. Start the exit, one of two ways (or [from the command line](#from-the-command-line)):
   - **From the desktop app.** Connect the phone, then on the **Phone** page, under **Leave QuitLock**, press **Request exit…** and type your key's PIN or password ([The desktop app](desktop-app.md#phone)).
   - **On the phone**, under **Leave or recover**, tap **Request exit** and type your phone PIN or password (your key's).
2. **In partner mode**, your partners must approve it before the countdown starts, as many as your rule asks: on the phone with their phone PIN or password, or with their own computer, in person or from a file ([Approving](partner.md#approving)).
3. **Wait.** The phone shows "Removing QuitLock" with a countdown. It survives reboots, and changing the clock does not shorten it. **Cancel this change** stops it at once if you change your mind.
4. When the countdown ends, QuitLock tears itself down: at once if the app is open, otherwise at its next periodic check (within about 15 minutes) or when you open it. Android's uninstall prompt then appears; confirm it.

Only one change can be counting down at a time. If another one is already pending, cancel it on the phone or wait for it to finish, then request the exit.

## Armed, and the key is lost

- **If you have the key's recovery phrase** (24 words), restore the key on any computer: in the desktop app, **People**, **Restore from a recovery phrase**. Then request the exit as above.
- **Otherwise**, tap **Pair a new key** on the phone (under **Leave or recover**). Then, with the phone plugged in, open the desktop app's **Set up** page and choose **Make a new key**: setup pairs it with the phone. The new key replaces every key on the phone. In solo mode this is immediate. With a partner, this one step waits at least 72 hours (your delay, if that is longer), so a partner cannot be dropped at once; **Stop waiting**, on the main screen, cancels it. Then request the exit with the new key. Protection stays on throughout, and the exit still waits out the delay.

If the computer cannot reach the phone at all, the new key can be paired from a file instead ([From the command line](#from-the-command-line)).

## The app stops working

If QuitLock's main screen will not open, or keeps closing, it opens **Recovery** instead; long-pressing QuitLock's icon opens it too. Recovery has the ways out on a screen of its own: import a bundle from a file, Pair a new key, Remove now when not armed, and **Leave or recover**. It lifts no protection by itself ([When the app fails](../design/enforcement.md#when-the-app-fails)).

A forgotten phone PIN or password does not block an exit: the key is enough in solo mode. To replace one, see [Keys, PINs and passwords](keys.md#forgotten-phone-pin-or-password).

## Dev builds

A dev build (package `org.quitlock.dev`, marked Dev on its screen) can always be removed at once: with **Remove now** on the Leave screen, armed or not, or with **Remove now (dev build)** in Settings under Developer tools. **Disarm now (dev build)**, beside it, stops protection at once and keeps the keys and config, for arming again. In tester mode (marked DEV · TESTER MODE) the Leave screen works as in a release, and only the button in Settings removes it at once ([Building](../dev/building.md#tester-mode)). Dev builds are for testing, not protection.

## What removal undoes, and what it leaves

Teardown, in this order:

1. Releases every app QuitLock suspended.
2. Clears the browsers' managed settings (incognito, SafeSearch, the adult-site filter, DNS-over-HTTPS, site lists), and QuitLock's list of blocked sites in other apps.
3. Returns Private DNS to automatic.
4. Lifts every user restriction it set: Private DNS, VPN, debugging, network reset, adding users and profiles, date and time.
5. Lifts the block on uninstalling QuitLock.
6. Stops being the device owner.

Left as they were, for you to change if you want: automatic time stays on, and USB debugging stays in whatever state it was (off, on an armed phone unless it was allowed at that moment). QuitLock's own data, including its history of changes, goes with the uninstall. To keep the history, save it first: in the desktop app, **History**, **Save a copy…**, or on the phone, in Settings, **Save a copy**.

If teardown is interrupted (the phone switched off, or a step did not take), QuitLock is left not armed and finishes the removal on its own: at boot, at its next periodic check, or when you open it. You can also tap **Remove now**. Every step is safe to repeat. QuitLock stays device owner until every step it alone can undo is done, so nothing is left behind that nobody could remove.

Private DNS is the exception: if it cannot be set back to automatic (some phones refuse while other users exist), the removal still finishes, and QuitLock tells you the host it is left at. Its lock is already gone, so change it in Settings, under Network and internet, Private DNS.

If the countdown ended while QuitLock was closed, it shows **Uninstall QuitLock** the next time you open it.

## What does not work

- **Uninstalling from Settings or the launcher** while QuitLock is the device owner. Android blocks it.
- **`adb uninstall`**, or removing the device owner over adb (`dpm remove-active-admin`). Android refuses both for a release build that is the device owner ([platform facts](../dev/platform-facts.md), item 16).

## The last resort: factory reset

A factory reset removes QuitLock along with everything else on the phone, whether it is started from Settings or from **recovery mode** (with the phone's buttons). QuitLock does not try to stop it; it is the way out when nothing else is possible. [When something goes badly wrong](emergencies.md#a-factory-reset-the-last-resort) says what to save first, and how to set QuitLock up again afterwards.

> [!CAUTION]
> A factory reset wipes the phone. Back up what you need first, and know your account passwords: after a reset Android may ask for the Google account that was on the phone (factory reset protection).

## From the command line

- **Request an exit:** connect the phone with a USB cable, unlock it, and run `quitlock exit request`.
- **No connection on this computer:** `quitlock exit request --to-file exit.qlb --device-id <ID>`, with the device ID QuitLock shows under **Leave or recover**, writes the exit to a file without connecting. Copy it to the phone and use **Import bundle from file**.
- **Partners** approve with `quitlock partner review` on their computer while the phone is plugged in, or far away with `quitlock partner sign` on the file the CLI wrote. They send it back, and you run `quitlock send <file>`.
- **Restore a lost key** from its recovery phrase: `quitlock key restore <name>`.
- **Pair a new key,** after tapping **Pair a new key** on the phone: `quitlock key new <name>`, then `quitlock enrol`. If the computer cannot reach the phone at all, use the device ID the phone shows after **Pair a new key**: run `quitlock enrol --to-file pair.qlb --device-id <ID> --config <your settings file>`, copy the file to the phone and use **Import bundle from file**. Give the settings the phone already has (or tighter ones): an armed phone refuses a re-pair that loosens them.
- **Keep the history** before leaving: `quitlock log pull --out <file>`.
