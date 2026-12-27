---
title: "Connecting"
description: "How the desktop programs reach the phone, over a USB cable or Wi-Fi, what every transport must guarantee, and why a connection adds convenience, not trust."
---

A desktop program reaches the app over a USB cable, or over Wi-Fi if the owner turned that on, does its work and disconnects. With a cable there is nothing to open on the phone first: the app answers any computer while the phone is **unlocked**, and refuses while it is locked. Over Wi-Fi it answers only a computer that was set up for it, while QuitLock is open. The wire format is in [Connection protocol](../protocol/sessions.md).

A connection adds convenience, not trust ([One way in](invariants.md#one-way-in)). Every change is a signed bundle, checked exactly as an imported file is ([Acceptance](../protocol/verification.md#acceptance)). The rest is read-only: the status, the config, the waiting change, the event log and the apps on the phone.

## Transports

A transport carries connections between a desktop program and the app. Each transport, today's and any added later, must:

- **carry only the connection protocol.** Everything that arrives goes to the same acceptance path as an imported file;
- **be treated as untrusted.** No transport makes a bundle more trusted, and none replaces a signature;
- **be served only while the phone is unlocked**, so a phone left on a desk tells nothing to whatever it is plugged into;
- **keep a shell to a debugging window.** A transport that also gives a shell on the phone, as adb does, is open on an armed phone only during a debugging window opened on the phone ([adb is off while armed](invariants.md#adb-is-off-while-armed));
- **identify the device at the other end before it answers anything, if more than the device in hand can reach it.** Over USB the cable decides who can read the status, the config and the event log. On a network, any device there could ask. A transport like that is allowed only between the devices of the owner and partners, with no server or relay between them, except a group's own server that the holder of the phone joined ([No third-party services](invariants.md#no-third-party-services)). There are two of this kind: [Wi-Fi](#wi-fi), and [a group's own server](#a-groups-own-server), which works the other way round: the phone calls it, and answers no call.

A desktop program has three transports:

- **adb.** Used when the phone has USB debugging on: not armed, a dev build, or an armed phone during a [debugging window](#the-debugging-window). The desktop program wakes the app with a broadcast (`am broadcast -a org.quitlock.LISTEN`) and connects to its socket through `adb forward`. Only the adb shell user can send the broadcast (the receiver requires `android.permission.DUMP`) or connect to the socket. The app listens for 30 seconds after the last connection ends.
- **The USB accessory** (Android Open Accessory, Linux only). Used when adb cannot be: an armed phone keeps adb off. The desktop program switches the phone into accessory mode, and Android hands the accessory to a screenless QuitLock activity. The first time, Android asks which app to open for the QuitLock CLI; choosing QuitLock and **Always** means it never asks again. Windows cannot make this switch while its own MTP driver holds the phone, so on Windows an armed phone needs a debugging window or Wi-Fi.
- **[Wi-Fi](#wi-fi).** Used when no cable works, on a computer that was set up for it.

## Choosing a transport

The desktop programs use adb when the phone has it on, the accessory otherwise, and Wi-Fi when neither reaches a phone and this computer is set up for one (`--transport auto`, the CLI's default). They never switch a phone that adb can already reach, so its file transfer mode stays as it is. A phone with USB debugging on is never switched at all while adb runs on the computer, even before the adb server lists it. Just after the phone is plugged in, adb lists it a moment late, or offline at first, so the program waits up to 10 seconds for it. Switching it then would change its USB setup under the adb server, which can lose the phone until the server is restarted (`adb kill-server`). `--transport adb`, `--transport usb` and `--transport wifi` force one, and `--address` goes to one address over Wi-Fi.

A desktop program fails at once, and says what to do, when it cannot connect: no phone, adb not authorised on the phone, adb offline, no USB permission on this computer, or an armed phone with adb off and no accessory. When Wi-Fi was tried too, it says what came of both. It waits for only two things, a minute each, and says so: for the phone to be unlocked, and for Android's accessory chooser.

## Wi-Fi

A computer on the same network can reach the phone without a cable. It is a peer connection: the two talk directly, with no server or relay ([No third-party services](invariants.md#no-third-party-services)). It is **off** until someone holding the phone turns it on, in QuitLock's Settings, under **Extras**; on and off apply at once. The messages are in [Wi-Fi link](../protocol/wifi.md).

**Setting a computer up** takes a cable and a key, once for each computer. The computer makes a link key of its own for that phone, and the person's owner or partner key signs a **link certificate** for it, good for a year. Nothing is sent to the phone for this. The computer also keeps the phone's own Wi-Fi key, which it read over the cable. From then on:

- **The phone listens only while QuitLock is open on it,** and for 3 minutes after it is left. Away from its screens no port is open. While it listens after being left, the connection notice shows.
- **The phone announces nothing.** The computer asks on the network for that phone's device ID, and only that phone answers.
- **Each proves itself before anything is said.** The phone shows its key first, and the computer hangs up on any other. Then the computer shows its certificate, and the phone answers `not_linked`, and nothing more, unless a key enrolled on it signed it. Everything is encrypted.
- **The link opens the door and does no more.** A computer that is set up can read what any computer can read with a cable. Every change still needs its own signature, made with a key that has to be unlocked each time ([One way in](invariants.md#one-way-in)).

**Why the switch waits for nothing.** It lowers no protection: a stranger on the network gets no answer, a computer that was set up can only read, and every change still needs its signature and its delay. So it asks for no key, PIN or partner. The phone reports it in its status and writes each change of it to the history.

**The config can still move it.** `connect.wifi` ([Config](config.md)) is how setup turns Wi-Fi on with the first settings, and how 1.0.0-rc5 kept it. When a config changes that value, the switch follows; when it does not, the switch stays where it was put (`WifiStore.on`). So a phone updated from 1.0.0-rc5 keeps Wi-Fi as it was, and a desktop program of that version can still turn it on and off. Such a change is classified as before: on loosens, off tightens.

**Taking it away:** **Forget computers on Wi-Fi**, under that switch, shuts out every computer set up before then, at once and with no approval, and cuts off one that is connected. Removing a key shuts out the computers it signed for. The phone checks the certificate again before every answer. Removing QuitLock wipes the phone's side with everything else ([Teardown](enforcement.md#teardown)).

**It is never needed.** Without Wi-Fi, a cable and a file work as before. On Android 17 and later the phone also needs the user's permission to use the local network. QuitLock asks for it with Android's own dialog when it is turned on, or the first time QuitLock is open with it on, and does not grant it to itself, though a device owner could ([No stealth](invariants.md#no-stealth)). If it is refused, the main screen says so and offers to ask again.

On the phone only `WifiListener.kt` may use a network socket, and it can only accept connections, on one local address at a time. `scripts/check-invariants.sh` holds it to that. On the computer, the links are in `wifi.json`, beside the keys and readable only by their owner ([Key files](../protocol/files.md)).

## The debugging window

An armed phone in a release build has adb off ([adb is off while armed](invariants.md#adb-is-off-while-armed)). For a computer that cannot use the accessory, the main screen has **Allow USB debugging**, which opens a window of at most 5 minutes:

1. The app runs the self-check, lifts the debugging restriction, turns adb on and starts a 5-minute timer. Installs from then on count as adb installs.
2. While the window is open, the app checks every second for what an adb shell could change against it: a proxy, an app installed over USB, a suspended app released, its own checks cancelled or restricted. On finding one it closes the window at once.
3. The window closes when the timer runs out, on **Turn off USB debugging** (on the screen or in the notification), or on tampering. Closing turns adb off, puts the restriction back and runs the full self-check.

Opening and closing are both in the event log (`debug_window_open`, and `debug_window_close` with the reason), so a partner can see how often a window was opened and whether one ended early. If the app's process dies with the window open, a one-off background job turns adb off when the limit passes, and the next start logs the window as closed. An inexact alarm, set a minute after the limit, does the same in case the job was cancelled from the window's own adb shell.

[Platform facts](../dev/platform-facts.md), item 16, lists what an adb shell can and cannot change. The [threat model](threat-model.md#connections-and-the-debugging-window) weighs what is left.

## What a connection exposes

Any computer the unlocked phone is plugged into can read the status, the config, the event log and [which apps are installed](../protocol/sessions.md#the-apps), with nothing to tap on the phone. A partner's computer is no different. It can send bundles, which the phone rejects unless they are signed by an enrolled key. That is no more than the phone's own screens show to whoever holds it. Over [Wi-Fi](#wi-fi) the same goes for a computer that was set up, and any other learns nothing but that something answers.

The list of apps is there so that apps can be chosen by name on the computer. The desktop app asks for it only when **Choose apps** is opened, and neither side keeps it or logs it.

## A group's own server

A group may run a server for itself, [QuitLock Circle](https://github.com/T342guy/Quitlock-circle), so that its leaders can help with each other's phones from far away. The holder joins it from the phone, or not at all. QuitLock works fully without one ([No third-party services](invariants.md#no-third-party-services)). It is a beta feature: the messages may still change ([Versions and compatibility](../protocol/compatibility.md#a-groups-own-server)).

**The phone calls, and never answers a call.** It sends one signed message over HTTPS to the address the holder typed, reads the answer and closes the connection. That happens:

- when QuitLock or its group screen is opened, or **Sync now** is tapped;
- a moment after something changed: a bundle, a waiting change, a countdown, arming;
- after the periodic upkeep, about every 15 minutes. Upkeep does its own work first, so a server cannot delay it.

A phone in no group sends nothing. One that has asked to join says which phone is asking, and only once a leader has accepted it does it report what is on the group screen under **What the group will see**: the status, the config, the waiting change and the event log, as a connected computer can read them, and the phone's model, Android version and condition. It never reports which apps are installed. The app log goes only when the holder sends it.

**What the server sends waits in an inbox,** apart from the one change that can wait for approval, so it cannot block the holder's own. There are three kinds: a leader who wants to be a partner, a suggested config change, and a request for the app log. Each is checked before it is shown, and does nothing until the holder accepts it with their phone PIN or password, or the [screen lock](authorisation.md#the-screen-lock) in its place. Then it goes to the same acceptance path as an imported file, which decides who else must approve and how long it waits. One thing is added without asking: a partner's signature on the exact change already waiting on the phone, which the holder has approved.

**A server cannot hold the phone up.** Connecting may take 10 seconds, a pause in the answer 20, and a whole exchange a minute. An answer may be 2 MiB, and a redirect is not followed. No lock that protection needs is held meanwhile.

**Leaving is instant.** The phone forgets the group first and tells the server afterwards, whether or not it answers. Removing QuitLock does the same, and never waits for it ([Teardown](enforcement.md#teardown)).

The messages are in [A group's own server](../protocol/group-server.md), and what a dishonest server could do is in the [threat model](threat-model.md#a-groups-own-server). Only a server with a public address and a certificate that Android trusts will do: one with its own self-made certificate is refused, and on Android 17 one that is only on the home network should be too, unless the user has allowed QuitLock the local network for [Wi-Fi](#wi-fi).

## File fallback

A bundle can also travel as a file. Every CLI command that sends something accepts `--to-file <path>` (or `--out`), which writes the signed bundle instead of sending it. The user copies the file to the phone over USB file transfer and taps **Import bundle from file** (the system file picker, so no storage permission is needed).

A bundle names the phone it is for, so these commands still connect to read its device ID, and most of them to read its state. When no transport works on the computer, `enrol`, `exit request`, `config push` and `update` also take `--device-id <ID>`, with the ID QuitLock shows under **Leave or recover**. They then write the file without connecting at all, and the phone shows what it does with the bundle when it is imported.
