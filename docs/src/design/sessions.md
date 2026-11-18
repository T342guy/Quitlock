# Sessions

A session is a short USB link between the CLI and the app, opened by hand on the phone. It is the normal way to reach an armed phone. The wire format is in [Session protocol](../protocol/sessions.md).

It has two transports:

- **The USB accessory** (Android Open Accessory). The CLI switches the phone into accessory mode and talks to the app directly over USB. No adb is involved, so an armed phone keeps adb off. This is the default on Linux.
- **adb**, for computers that cannot use the accessory: Windows, whose own MTP driver holds the phone and blocks the switch, and any phone where the accessory does not work.

## Opening

1. The user taps **Connect to PC**, or, on an armed phone, **Connect with USB debugging**. A session cannot be opened from the computer.
2. The app starts the session timer and offers both transports. It opens the CLI's accessory if one is attached (asking for permission the first time, unless the user chose QuitLock with "Always" when Android offered it), and listens on a local socket. Only Connect with USB debugging on an armed phone lifts the debugging restriction and turns adb on; unarmed and in dev builds adb is on anyway.
3. The CLI switches the phone to accessory mode and sends a sync record, or, over adb, forwards a local port to the socket and connects. The first connection serves the session; any other is refused.
4. Over adb the app accepts connections only from the adb shell user. Either way it then sends a hello: protocol version, app version, build type, device ID, state, mode and last accepted sequence number.

When the CLI needs a session and none is open, it prints one instruction ("On the phone, open QuitLock and tap Connect to PC") and waits. `--transport usb|adb` restricts it to one transport; the default tries the accessory (Linux only) and adb together.

## During

- The CLI sends bundles. The app verifies and applies or queues them exactly as for an imported file.
- Read-only requests (status, the config in force, the waiting change, the event log) need no signature.
- While armed, the app checks every second for what an adb shell could change against it: a proxy, an app installed over USB, a suspended app released, its own checks cancelled or restricted. On finding one it ends the session at once, and the self-check undoes it.

## Closing

A session ends when the CLI finishes, the cable is unplugged, the user taps Disconnect (on the screen or in the session notification), or its time limit runs out: **5 minutes for a session with USB debugging, 15 minutes over the USB accessory**. On close the app stops listening, turns adb off if it was on, re-applies the debugging restriction, runs the full self-check, and writes the session to the event log with whether adb was on. The accessory stays open, ignored, until the cable goes.

## What a session exposes

Over the USB accessory, only the session protocol: read-only requests, and bundles checked as for an imported file. Any USB host the phone is plugged into can use it while the session is open, so it can read the status, config and event log; it cannot change anything without a signature. This is why an accessory session may last longer than one with adb.

While a session opened with USB debugging is open, the user has an adb shell. This is a deliberate trade for computers that cannot use the accessory, and it is limited:

- Sessions are short and can only be opened by hand on the phone.
- Apps installed over adb are treated as untrusted.
- The self-check after every session reverts drift.
- Every session is in the event log, so a partner can see how often one was opened.

[Platform facts](../dev/platform-facts.md), item 16, lists what such a shell can and cannot change.

## File fallback

Every CLI command that sends something accepts `--to-file <path>` (or `--out`), which writes the signed bundle instead of sending it. The user copies it to the phone over USB file transfer and taps **Import bundle from file** (the system file picker, so no storage permission). This works when neither transport works on the computer.
