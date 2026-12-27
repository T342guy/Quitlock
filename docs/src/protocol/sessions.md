---
title: "Connection protocol"
description: "The connection protocol between the desktop programs and the phone, over USB or Wi-Fi: transports, frames, requests and how a connection ends."
---

A connection carries bundles and read-only requests between a desktop program, called **the computer** on this page, and the app: over USB, through the USB accessory or through adb, or over the local network, through the [Wi-Fi link](wifi.md). It adds convenience, not trust: the app treats everything it receives as untrusted input and runs [Acceptance](verification.md#acceptance) on every bundle. Every transport carries the same [frames](#frames); only how a connection starts differs. Why it works this way is in [Connecting](../design/connecting.md), and how the protocol may change without leaving released phones behind is in [Versions and compatibility](compatibility.md).

The app serves a connection only while the phone is unlocked. While it is locked it answers with a `BYE` whose reason is `locked`, in place of the hello or of the next answer ([Ending](#ending)).

## Transport

### USB accessory (Android Open Accessory)

- The computer looks for a phone by its USB interfaces: MTP (`ff/ff/00` named `MTP`), PTP (`06/01/01`) or adb (`ff/42/01`). It never sends the requests below to any other device. With `--transport auto` it does this only when no phone is reachable over adb.
- It switches the phone into accessory mode with AOA requests 51 (get protocol, at least 1), 52 (strings) and 53 (start). The strings are manufacturer `QuitLock`, model `QuitLock CLI`, description `QuitLock command-line tool`, version `1`, and an empty URI and serial. The phone comes back as `18d1:2d00`, or `18d1:2d01` with adb.
- Android starts the app's `AccessoryActivity` for that accessory (`res/xml/accessory_filter.xml`), which has no screen; it opens the accessory and finishes. The app keeps it open, reading on one thread, until the cable goes: a closed accessory cannot be opened again while a read on it is still blocked.
- **Sync.** Each connection starts with a sync record from the computer: 16 bytes `00 'QuitLock-sync' 00 01`, then a 16-byte random nonce. The app sends the same 32 bytes back and then the hello. The app discards everything before the record; the computer discards everything before the answer (at most 4 MiB). A record that reached the phone while the app was not listening gets no answer; the computer sends it again after 1.5 seconds without one. A different record arriving during a connection means a new computer took the cable: the app ends the old connection and answers the next copy.
- **Packets.** Every write on either side ends in a short USB packet: a write whose length is a multiple of 64 is sent as two, the last byte apart. No side sends a zero-length packet. The app reads 16384 bytes at a time.
- A connection ends with a `BYE`, a protocol error, or the cable going. After one ends the app listens for the next sync.

### adb

- The computer first wakes the app: `adb shell am broadcast --include-stopped-packages -a org.quitlock.LISTEN -p <application id>`. The receiver requires `android.permission.DUMP`, which the shell has and no app can get.
- The app then listens on a Unix socket in the abstract namespace named `<application id>.session` (so `org.quitlock.session`, or `org.quitlock.dev.session` for a dev build), until 30 seconds pass with no connection open. The computer sends the broadcast again if it needs to.
- The computer reaches it with `adb forward tcp:<port> localabstract:<name>` and removes the forward when done.
- The app checks the peer credentials of each connection and closes any whose UID is not the adb shell user (2000), without a hello. A dev build also accepts UID 0, because adbd runs as root on some emulator images.
- Up to three connections at a time; a fourth gets a `BYE` with reason `busy`.
- On an armed phone in a release build adb is on only during a debugging window ([Connecting](../design/connecting.md#the-debugging-window)).

### Wi-Fi link

Over the local network, with a probe to find the phone, a Noise handshake and a link certificate that identifies the computer before the phone answers anything. It has a page of its own: [Wi-Fi link](wifi.md).

## Frames

Each frame is a 1-byte type, a 4-byte length, then that many bytes of body. The length is at most 1 MiB. JSON bodies are [canonical JSON](bundles.md#canonical-json).

| Type | Name | Direction | Body |
|---|---|---|---|
| `0x01` | `HELLO` | app → computer | JSON, see [Hello](#hello). Sent once, first. |
| `0x02` | `REQUEST` | computer → app | JSON `{"op":"status"}`, `{"op":"config"}`, `{"op":"waiting"}` ([Waiting change](#waiting-change)), `{"op":"log","from":<n>}` ([the event log](event-log.md)), or `{"op":"apps"}` and `{"op":"app_icons","packages":[…]}` ([The apps](#the-apps)). Read-only; no signature. The app ends the connection on an `op` it does not know. |
| `0x03` | `RESPONSE` | app → computer | JSON answer to a `REQUEST`. |
| `0x04` | `BUNDLE` | computer → app | One [envelope](bundles.md#envelope), with nothing after it. |
| `0x05` | `APK_DATA` | computer → app | A chunk of the APK for the preceding `update` bundle. At most 64 KiB per frame. |
| `0x06` | `APK_END` | computer → app | Empty. All APK bytes have been sent. |
| `0x07` | `RESULT` | app → computer | JSON, see [Result](#result). One per `BUNDLE`; for an `update`, sent after `APK_END`. |
| `0x08` | `BYE` | either | From the computer: empty, the connection is done. From the app: JSON `{"reason":...}`, see [Ending](#ending). |

An unknown frame type, an oversized frame or a frame out of order ends the connection.

## Ending

The computer ends a connection with an empty `BYE`, which the app does not answer. The app ends one itself with a `BYE` carrying a reason, sent in place of the hello or of the next `RESPONSE` or `RESULT`:

| Reason | Meaning |
|---|---|
| `locked` | The phone is locked. The computer asks the user to unlock it and tries again for up to a minute. |
| `busy` | Too many connections are open. |
| `error` | The app failed while answering. |
| `not_linked` | Over the [Wi-Fi link](wifi.md#link-certificate) only, in place of the hello: the computer's link certificate does not admit it. The computer says to set up Wi-Fi on it again. |

A reader treats any other reason as a plain end of the connection.

## Hello

```
{"app_version":"1.0.0","apps":true,"build":"release","device_id":"514c…0d","last_seq":1799913600000,"mode":"solo","pairing":false,"protocol":2,"state":"armed"}
```

| Key | Values |
|---|---|
| `protocol` | Connection protocol version: `2`. The desktop programs refuse any other ([Versions and compatibility](compatibility.md)). |
| `app_version` | The app's version name. |
| `build` | `release` or `dev` (tester mode included) |
| `device_id` | 32 hex characters, or the empty string before enrolment. |
| `state` | `not_owner` (installed, not yet device owner), `unarmed` or `armed`. |
| `mode` | `none` (no keys), `solo` or `partner`. |
| `last_seq` | Last accepted sequence number; `0` if none. |
| `pairing` | `true` while the phone waits for a re-pair enrolment; missing means `false`. |
| `partner_ready` | `true` while the phone is ready for a partner key ([Who may do what](verification.md#who-may-do-what)). Missing means `false`. The status response says it too, and stays current on a long connection. |
| `apps` | `true` when the app answers `apps` and `app_icons` ([The apps](#the-apps)). Missing means `false`, as from every version up to 1.0.0-rc4, and the computer then sends neither. |
| `wifi_key` | The phone's Noise static public key for the [Wi-Fi link](wifi.md#handshake), 64 hex characters. A computer remembers it for the device ID, and offers the Wi-Fi setting only to a phone that sends it. Missing means the phone has no Wi-Fi link. |

A phone that reports `pairing` accepts one enrolment, which must carry the device ID the phone already has. While armed, its config must be the one in force or tighter, so the computer sends the config it reads with `{"op":"config"}`.

The hello is not signed and proves nothing. The computer uses it for display and to pick the device ID for new bundles.

## Status response

The answer to `{"op":"status"}`:

| Key | Meaning |
|---|---|
| `state`, `mode` | As in the hello. |
| `owner_keys` | The enrolled owner public keys, 64 hex characters each; empty before enrolment. |
| `partner_keys` | The enrolled partner public keys, 64 hex characters each; present only when there are any. |
| `rule` | The partners' rule in force ([The partners' rule](verification.md#the-partners-rule)); present only in partner mode. |
| `dns_host`, `delay_tier` | From the enrolled config. Absent until a config has been enrolled; never defaults. |
| `dns_fallback`, `dns_fallback_in_use` | The config's fallback DNS filter, and `true` while Private DNS is set to it ([Enforcement](../design/enforcement.md#the-fallback-filter)). Both absent when the config has no fallback, and from 1.0.0-rc1 and rc2, which have none. |
| `wifi` | A boolean: whether the phone's own switch for [Wi-Fi](wifi.md) is on. Absent until a config has been enrolled, and from every version up to 1.0.0-rc5: there the config's `connect.wifi` says. |
| `self_check` | A list of strings, one per problem the last self-check found while armed; empty if every policy was in place. Reading status runs no check. |
| `pending` | Present only while an action is counting down: `kind` (`config`, `key_add`, `key_remove`, `partner_remove`, `rule`, `exit`, `key_replacement` or `update`), `remaining_ms`, and `deadline` (Unix milliseconds, an estimate). |
| `phone_secrets` | `owner` and `partner`, each present only when set: `pin` or `password`. |
| `waiting` | Present only while a change waits ([Waiting changes](verification.md#waiting-changes)): `type`, `approved` and `needs` (lists of roles), `expires` (Unix milliseconds), `approved_partners` (the partner public keys that signed it) and `partners_needed` (how many more partners must). |
| `partner_ready` | As in the hello, but read with each status, so a computer that stays connected sees the owner tap **Add a partner**. When it is missing, a reader uses the hello's. |
| `suspended` | Present only while armed: the apps QuitLock keeps suspended, sorted by package, each `{"package":…,"reason":…}` with the reason as in the [event log](event-log.md)'s `app` entries (`blocklist`, `standard_blocklist`, `browser`, `vpn`, `untrusted_source`, `needs_approval`). Each may also have a `label`, the app's name for itself; it is missing for an app that has none, and from every version up to 1.0.0-rc4. The history already names these apps; this is the list as it stands. A reader treats a missing key as no list. |

## Waiting change

The answer to `{"op":"waiting"}` is `{}` when nothing waits, otherwise `{"bundle":"<hex>","approved":[...],"needs":[...],"approved_partners":[...],"partners_needed":n}`: the stored envelope (payload and its signatures, without any APK), and the roles. The computer shows it with the same summary as `inspect`; a partner who approves adds their signature and sends the envelope back as a `BUNDLE`, which completes it ([Waiting changes](verification.md#waiting-changes)). The hex proves nothing by itself: the partner's computer checks the signatures it can and the phone checks them all again.

## The apps

What the desktop app's **Choose apps** lists ([The desktop app](../guide/desktop-app.md#choosing-apps)). The phone looks its apps up when asked, and neither side keeps or logs them ([No monitoring](../design/invariants.md#no-monitoring)). Both requests are only for a phone whose hello has `apps`.

`{"op":"apps"}` is answered with `{"apps":[…]}`, sorted by package. It lists the apps that can be opened, and those that are suspended or on one of the config's lists, without QuitLock itself:

| Key | Meaning |
|---|---|
| `package` | The package ID. |
| `title` | The app's name for itself, at most 60 characters; missing if it has none. An app can call itself anything, so it identifies nothing. |
| `source` | Where the app came from, in words, such as `Play Store`. |
| `browser` | Whether QuitLock counts it as a browser. |
| `why` | What keeps it from running, a reason as in `suspended` above; missing if it runs. Before arming, what would keep it from running. |
| `needs` | The lists that must name it for it to run, `allowlist` and `browser_allowlist`; missing if none. A blocked app must also come off the blocklist. |
| `blockable` | `false` for an app the phone needs, which QuitLock never suspends ([The phone stays usable](../design/invariants.md#the-phone-stays-usable)). |

At most 1300 apps are sent, which fit in a frame with the longest names. On a phone with more, the ones that run are left out first.

`{"op":"app_icons","packages":[…]}`, with at most 12 packages, is answered with `{"icons":[{"package":…,"png":"<hex>"}]}`: each icon as a PNG of 96 by 96 pixels, at most 40 KiB. An app without a usable icon is left out. The computer treats the pictures as untrusted: it limits their size before decoding them, and shows a letter when one is missing or damaged.

## Result

```
{"code":"ok","effect":"delayed","deadline":1800086400000}
```

`code` is `ok` or a failure code from [Acceptance](verification.md#acceptance). On `ok`, `effect` is `immediate`, `delayed` or `waiting` ([Waiting changes](verification.md#waiting-changes); `needs` then lists the roles still to approve, and `partners_needed` how many partners), and `deadline` (Unix milliseconds, an estimate for display) is present when delayed.
