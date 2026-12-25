---
title: "Connecting"
description: "How the desktop programs reach the phone over USB, through the USB accessory or adb, what every transport must guarantee, and why a connection adds convenience, not trust."
---

A desktop program reaches the app over USB, does its work and disconnects. There is nothing to open on the phone first: the app answers any computer while the phone is **unlocked**, and refuses while it is locked. The wire format is in [Connection protocol](../protocol/sessions.md).

A connection adds convenience, not trust ([One way in](invariants.md#one-way-in)). Every change is a signed bundle, checked exactly as an imported file is ([Acceptance](../protocol/verification.md#acceptance)). The rest is read-only: the status, the config, the waiting change and the event log.

## Transports

A transport carries connections between a desktop program and the app. Each transport, today's and any added later, must:

- **carry only the connection protocol.** Everything that arrives goes to the same acceptance path as an imported file;
- **be treated as untrusted.** No transport makes a bundle more trusted, and none replaces a signature;
- **be served only while the phone is unlocked**, so a phone left on a desk tells nothing to whatever it is plugged into;
- **keep a shell to a debugging window.** A transport that also gives a shell on the phone, as adb does, is open on an armed phone only during a debugging window opened on the phone ([adb is off while armed](invariants.md#adb-is-off-while-armed));
- **identify the device at the other end before it answers anything, if more than the device in hand can reach it.** Over USB the cable decides who can read the status, the config and the event log. On a network, any device there could ask. A transport like that is allowed only between the devices of the owner and partners, with no server or relay between them, except a group's own server that the holder of the phone joined ([No third-party services](invariants.md#no-third-party-services)). There the phone calls the server, over HTTPS and at the address the holder typed, and never answers a call. What the server sends waits until the holder accepts it on the phone.

There are two transports today:

- **adb.** Used when the phone has USB debugging on: not armed, a dev build, or an armed phone during a [debugging window](#the-debugging-window). The desktop program wakes the app with a broadcast (`am broadcast -a org.quitlock.LISTEN`) and connects to its socket through `adb forward`. Only the adb shell user can send the broadcast (the receiver requires `android.permission.DUMP`) or connect to the socket. The app listens for 30 seconds after the last connection ends.
- **The USB accessory** (Android Open Accessory, Linux only). Used when adb cannot be: an armed phone keeps adb off. The desktop program switches the phone into accessory mode, and Android hands the accessory to a screenless QuitLock activity. The first time, Android asks which app to open for the QuitLock CLI; choosing QuitLock and **Always** means it never asks again. Windows cannot make this switch while its own MTP driver holds the phone, so on Windows an armed phone needs a debugging window for now.

## Choosing a transport

The desktop programs use adb when the phone has it on, and the accessory otherwise (`--transport auto`, the CLI's default). They never switch a phone that adb can already reach, so its file transfer mode stays as it is. A phone with USB debugging on is never switched at all while adb runs on the computer, even before the adb server lists it. Just after the phone is plugged in, adb lists it a moment late, or offline at first, so the program waits up to 10 seconds for it. Switching it then would change its USB setup under the adb server, which can lose the phone until the server is restarted (`adb kill-server`). `--transport adb` and `--transport usb` force one.

A desktop program fails at once, and says what to do, when it cannot connect: no phone, adb not authorised on the phone, adb offline, no USB permission on this computer, or an armed phone with adb off and no accessory. It waits for only two things, a minute each, and says so: for the phone to be unlocked, and for Android's accessory chooser.

## The debugging window

An armed phone in a release build has adb off ([adb is off while armed](invariants.md#adb-is-off-while-armed)). For a computer that cannot use the accessory, the main screen has **Allow USB debugging**, which opens a window of at most 5 minutes:

1. The app runs the self-check, lifts the debugging restriction, turns adb on and starts a 5-minute timer. Installs from then on count as adb installs.
2. While the window is open, the app checks every second for what an adb shell could change against it: a proxy, an app installed over USB, a suspended app released, its own checks cancelled or restricted. On finding one it closes the window at once.
3. The window closes when the timer runs out, on **Turn off USB debugging** (on the screen or in the notification), or on tampering. Closing turns adb off, puts the restriction back and runs the full self-check.

Opening and closing are both in the event log (`debug_window_open`, and `debug_window_close` with the reason), so a partner can see how often a window was opened and whether one ended early. If the app's process dies with the window open, a one-off background job turns adb off when the limit passes, and the next start logs the window as closed. An inexact alarm, set a minute after the limit, does the same in case the job was cancelled from the window's own adb shell.

[Platform facts](../dev/platform-facts.md), item 16, lists what an adb shell can and cannot change. The [threat model](threat-model.md#connections-and-the-debugging-window) weighs what is left.

## What a connection exposes

Any computer the unlocked phone is plugged into can read the status, the config and the event log. It can send bundles, which the phone rejects unless they are signed by an enrolled key. That is no more than the phone's own screen shows to whoever holds it.

## File fallback

A bundle can also travel as a file. Every CLI command that sends something accepts `--to-file <path>` (or `--out`), which writes the signed bundle instead of sending it. The user copies the file to the phone over USB file transfer and taps **Import bundle from file** (the system file picker, so no storage permission is needed).

A bundle names the phone it is for, so these commands still connect to read its device ID, and most of them to read its state. When neither transport works on the computer, `enrol`, `exit request`, `config push` and `update` also take `--device-id <ID>`, with the ID QuitLock shows under **Leave or recover**. They then write the file without connecting at all, and the phone shows what it does with the bundle when it is imported.
