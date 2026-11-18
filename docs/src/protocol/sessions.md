# Session protocol

A session carries bundles and read-only requests between the CLI and the app over USB: through the USB accessory, or through adb. It adds convenience, not trust: the app treats everything it receives as untrusted input and runs [Acceptance](verification.md#acceptance) on every bundle. Both transports carry the same [frames](#frames); only how a connection starts differs.

## Transport

A session offers both transports while it is open. The first connection to reach it serves the session; any other is refused (adb: closed without a hello; USB: its sync gets no answer).

### USB accessory (Android Open Accessory)

- The CLI looks for a phone by its USB interfaces: MTP (`ff/ff/00` named `MTP`), PTP (`06/01/01`) or adb (`ff/42/01`). It never sends the requests below to any other device.
- It switches the phone into accessory mode with AOA requests 51 (get protocol, at least 1), 52 (strings) and 53 (start). The strings are manufacturer `QuitLock`, model `QuitLock CLI`, description `QuitLock command-line tool`, version `1`, and an empty URI and serial. The phone comes back as `18d1:2d00`, or `18d1:2d01` with adb.
- The app handles that accessory (`res/xml/accessory_filter.xml`). It opens it only while a session is open, and from then on keeps it open, reading on one thread, until the cable goes: a closed accessory cannot be opened again while a read on it is still blocked. Between sessions everything read is discarded.
- **Sync.** A session starts with a sync record from the CLI: 16 bytes `00 'QuitLock-sync' 00 01`, then a 16-byte random nonce. The app, once a session is open and takes the connection, sends the same 32 bytes back and then the hello. The app discards everything before the record; the CLI discards everything before the answer (at most 4 MiB). A record that reached the phone while no session listened gets no answer; the CLI sends it again after 1.5 seconds without one.
- **Packets.** Every write on either side ends in a short USB packet: a write whose length is a multiple of 64 is sent as two, the last byte apart. No side sends a zero-length packet. The app reads 16384 bytes at a time.
- The session ends when the sync's session ends, as below, or when the cable goes.

### adb

- The app listens on a Unix socket in the abstract namespace named `<application id>.session` (so `dev.t342.quitlock.session`, or `dev.t342.quitlock.dev.session` for a dev build). It listens only while a session is open.
- The CLI reaches it with `adb forward tcp:<port> localabstract:<name>` and removes the forward when done.
- The app checks the peer credentials of each connection and closes any whose UID is not the adb shell user (2000). A refused connection gets no hello and does not end the session. A dev build also accepts UID 0, because adbd runs as root on some emulator images.
- The session ends when the accepted connection ends, for any reason.
- One connection at a time.
- On an armed phone in a release build adb is on only if the user opened the session with "Connect with USB debugging" ([Sessions](../design/sessions.md)).

## Frames

Each frame is a 1-byte type, a 4-byte length, then that many bytes of body. The length is at most 1 MiB. JSON bodies are [canonical JSON](bundles.md#canonical-json).

| Type | Name | Direction | Body |
|---|---|---|---|
| `0x01` | `HELLO` | app → CLI | JSON, see 8.3. Sent once, first. |
| `0x02` | `REQUEST` | CLI → app | JSON `{"op":"status"}`, `{"op":"config"}`, `{"op":"waiting"}` ([Waiting change](#waiting-change)) or `{"op":"log","from":<n>}` ([the event log](event-log.md)). Read-only; no signature. |
| `0x03` | `RESPONSE` | app → CLI | JSON answer to a `REQUEST`. |
| `0x04` | `BUNDLE` | CLI → app | One [envelope](bundles.md#envelope), with nothing after it. |
| `0x05` | `APK_DATA` | CLI → app | A chunk of the APK for the preceding `update` bundle. At most 64 KiB per frame. |
| `0x06` | `APK_END` | CLI → app | Empty. All APK bytes have been sent. |
| `0x07` | `RESULT` | app → CLI | JSON, see 8.4. One per `BUNDLE`; for an `update`, sent after `APK_END`. |
| `0x08` | `BYE` | either | Empty. The sender is closing the session. |

An unknown frame type, an oversized frame or a frame out of order ends the session.

## Hello

```
{"app_version":"0.1.0","build":"release","device_id":"514c…0d","last_seq":1799913600000,"mode":"solo","pairing":false,"protocol":1,"state":"armed"}
```

| Key | Values |
|---|---|
| `protocol` | Session protocol version. `1`. |
| `app_version` | The app's version name. |
| `build` | `release` or `dev`. |
| `device_id` | 32 hex characters, or the empty string before enrolment. |
| `state` | `not_owner` (installed, not yet device owner), `unarmed` or `armed`. |
| `mode` | `none` (no keys), `solo` or `partner`. |
| `last_seq` | Last accepted sequence number; `0` if none. |
| `pairing` | `true` while the phone waits for a re-pair enrolment. Added 2026-11-15; a CLI treats a missing key as `false`. |
| `partner_ready` | `true` while the phone is ready for a partner key ([Who may do what](verification.md#who-may-do-what)). Added 2026-11-15, milestone 9; missing means `false`. |

A phone that reports `pairing` accepts one enrolment, which must carry the device ID the phone already has. While armed, its config must be the one in force or tighter, so the CLI sends the config it reads with `{"op":"config"}`.

The hello is not signed and proves nothing. The CLI uses it for display and to pick the device ID for new bundles.

## Status response

The answer to `{"op":"status"}`:

| Key | Meaning |
|---|---|
| `state`, `mode` | As in the hello. |
| `owner_keys` | The enrolled owner public keys, 64 hex characters each; empty before enrolment. Added 2026-11-15. |
| `partner_key` | The enrolled partner public key; present only in partner mode. Added 2026-11-15. |
| `dns_host`, `delay_tier` | From the config in force. |
| `self_check` | A list of strings, one per problem the self-check found just now; empty if every policy was in place. |
| `pending` | Present only while an action is counting down: `kind` (`config`, `key_add`, `key_remove`, `partner_remove`, `exit`, `key_replacement` or `update`), `remaining_ms`, and `deadline` (Unix milliseconds, an estimate). |
| `phone_secrets` | `owner` and `partner`, each present only when set: `pin`, `password` or (owner only) `screen_lock`. Added 2026-11-15, milestone 9. |
| `waiting` | Present only while a change waits ([Waiting changes](verification.md#waiting-changes)): `type`, `approved` and `needs` (lists of roles), `expires` (Unix milliseconds). Added 2026-11-15, milestone 9. |

## Waiting change

The answer to `{"op":"waiting"}` is `{}` when nothing waits, otherwise `{"bundle":"<hex>","approved":[...],"needs":[...]}`: the stored envelope (payload and its signatures, without any APK), and the roles. The CLI shows it with the same summary as `inspect`; a partner who approves adds their signature and sends the envelope back as a `BUNDLE`, which completes it ([Waiting changes](verification.md#waiting-changes)). The hex proves nothing by itself: the partner's CLI checks the signatures it can and the phone checks them all again.

## Result

```
{"code":"ok","effect":"delayed","deadline":1800086400000}
```

`code` is `ok` or a failure code from [Acceptance](verification.md#acceptance). On `ok`, `effect` is `immediate`, `delayed` or `waiting` ([Waiting changes](verification.md#waiting-changes); `needs` then lists the roles still to approve), and `deadline` (Unix milliseconds, an estimate for display) is present when delayed.
