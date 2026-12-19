---
title: "The phone app"
description: "The phone app's screens: the main screen with its state and any countdown, Settings, the countdown notification, and proposing a change on the phone."
---

> [!TIP]
> **In short:** the main screen always shows whether QuitLock is armed, and any countdown, which anyone can cancel with one tap. Settings shows the protection in force; a change to it goes through **Propose a change** and the same delay as any other.

## The main screen

From the top:

- **Status:** one of four states in large type, each with one sentence on what comes next. Armed shows a closed lock on blue-green; the others an open lock on grey.
  - **Not set up:** QuitLock is not the device owner. Set it up from your computer ([Setting up a phone](setup.md)): the desktop app's **Set up** page, or `quitlock setup`, which the phone names.
  - **Almost set up:** QuitLock is the device owner, but your computer has not sent your key and settings yet. Run setup again, in the desktop app or with `quitlock setup`.
  - **Not armed:** ready. Nothing is enforced until you tap **Arm**.
  - **Armed.**

  Below the state: the mode, delay and DNS filter, shown only once your settings have reached the phone; and, when armed, one self-check line, such as **All protections in place**. Tap it for the details.
- **Counting down:** a loosening change waiting out the delay, with the time left, a bar that fills as it runs, and **Cancel this change**, which drops it at once and needs nothing.
- **Show countdowns in your notifications?** Once the phone is armed, on Android 13 and later, until you answer: **Allow notifications** or **Not now** ([Notifications](#notifications)).
- **Waiting for approval:** a change that still needs someone, with what it changes, then an **approval bar**: how many approvals it has of how many it needs ("1 of 2 approvals"), and a circle for each person, with a check once they have approved. The owner is marked Owner, and each partner by the start of their key's fingerprint, as on the People screen. Then when it expires, the Approve buttons and Cancel. For a new partner's key, **Confirm the new partner** shows its fingerprint to check against their computer first. Whoever still has to approve but has no phone PIN or password here is told how to approve instead, on their computer. TalkBack reads the bar as one sentence: who has approved and who still needs to.
- **Computer:** whether a computer is connected. On an armed phone, **Allow USB debugging (5 min)** for a computer that cannot use the USB accessory ([Everyday use](everyday.md#reaching-the-phone)); while it is on, the time left and **Turn off USB debugging**. **Import bundle from file** is here too.
- A short list of other screens:
  - **People:** the change waiting for approval, as on the main screen, so a new partner's key can be confirmed right there; the owner and every partner (up to ten), their key fingerprints, whether each one's phone PIN or password is on the phone, and the partners' rule in words; **Add a partner** first among its buttons (filled while there is none), then **Add another partner**.
  - **Add a partner**, once the phone is set up and until it has one: opens People with the two ways to add one, in person or far away ([Partners](partner.md#adding-a-partner)).
  - **Checks and apps:** what the self-check found, a fix for battery optimization, and the apps QuitLock has suspended, each with why and, where a config change can allow it, Allow.
  - **History:** recent changes from the event log. The desktop app's History page shows all of it.
  - **Leave or recover:** how to leave, Request exit, Pair a new key, and Remove now (when not armed, and in dev builds).

The state and any countdown are always on the main screen, and cannot be hidden. The settings button at the top right opens Settings.

If the main screen will not open, or has crashed twice in 10 minutes, QuitLock opens **Recovery** instead; long-pressing QuitLock's icon offers it too. It shows the state and the device ID, and has the ways out on a plain screen of its own: **Import bundle from file**, **Pair a new key**, **Remove now** (when not armed), and **Leave or recover**. It lifts no protection by itself ([Leaving](leaving.md#the-app-stops-working)).

## Settings

- **Appearance:** the theme (follow the system, light or dark), how many entries History shows, and a 24-hour clock for them.
- **Computer:** keep the screen on while a computer is connected or USB debugging is allowed (while QuitLock is showing), and the system settings for the notification shown meanwhile.
- **Countdowns:** the system settings for the countdown notification, or for QuitLock's notifications while they are not allowed ([Notifications](#notifications)).
- **Protection in force:** every setting of the config, in plain words, and **Propose a change**.
- **About:** version and build, package, device ID, key fingerprints, licence.
- **Save a copy:** save the history as a file (`quitlock log verify <file>` checks it on a computer), a plain-text status report for someone helping you, or the app log. The app log says what QuitLock did and where it went wrong; attach it when you report a bug. It names the apps QuitLock checked or suspended, but holds nothing about what you browse or how you use your apps. Android's own save dialog asks where; QuitLock needs no storage permission.

None of these can loosen protection.

## Notifications

While a change that lowers protection counts down, QuitLock can show it in your notifications: what the change is, the time left counting down, and **Cancel this change**, which opens the main screen and asks you to confirm, as the button there does. The notification goes away when the countdown ends or is cancelled. On the lock screen it says only that a change is counting down.

On Android 13 and later QuitLock must be allowed to show notifications. The main screen asks once, after arming; later, **Settings**, **Countdown notification** opens the place to allow them. Allowing them also shows the notice while a computer is connected or USB debugging is on. If you do not allow them, nothing else changes: the main screen always shows a countdown, and the countdown never depends on the notification.

## Changing a setting on the phone

**Propose a change** edits a copy of the config in force: the delay, the DNS filter, which apps may run, SafeSearch, incognito, Chrome's filter of adult sites, and every list. The review at the bottom lists each change and what will happen: a change that only tightens applies at once; anything else waits out the delay, and in partner mode needs your partner first. **Approve and send** asks for your phone PIN or password, the same as your key's; without one on the phone, the screen says so before you edit anything, and the button stays off. It works like a change the desktop app sends with **Send to approve on the phone**. When the change then waits for your partners, it says how they approve it, on the phone or on their computers, and **OK** opens the main screen, where it is shown.

## Dev builds

> [!NOTE]
> These are for testing QuitLock, not for real use.

A **dev build** shows Dev at the top, can be removed instantly even when armed, and has **Developer tools** in Settings:

- **Open developer tools**: the app's inner state, the event log with its chain checked, and buttons to finish or shorten a countdown and to run checks.
- **Tester mode**: the dev build then behaves as a release, and shows Dev · tester mode ([Building](../dev/building.md#tester-mode)). It can be switched while armed.
- **Disarm now (dev build)**: undoes every setting at once and keeps the keys and config, so the phone can be armed again.
- **Remove now (dev build)**: removes QuitLock at once, armed or not, in tester mode too.

None of this exists in a release build.
