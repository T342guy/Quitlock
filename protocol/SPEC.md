# QuitLock protocol

This document is normative for the bundle format (sections 1 to 7) and the session format (section 8). Section 9 describes the CLI's key file. The Rust CLI creates bundles and the Kotlin app verifies them; both are tested against the shared vectors in `vectors/`.

The words MUST, MUST NOT, SHOULD and MAY are used as in RFC 2119.

Status: bundle format version 1, session protocol version 1. Nothing has been released yet, so both may still change without a version bump until the first signed release. Section 8 in particular will be revisited when sessions are built (milestone 3).

---

## 1. Overview

A **bundle** is one signed command for one phone. It has two layers:

- The **payload**: canonical JSON (section 3) saying what to do, for which device, with a sequence number and an expiry time.
- The **envelope**: a small binary frame holding the payload bytes and up to eight Ed25519 signatures over them. A bundle with no signature is a **draft**, which can only wait on the phone to be approved there (section 5.1).

The phone treats a bundle the same way whether it arrives over a session or from an imported file. All security comes from the checks in section 5, never from how the bundle arrived.

Byte order is big-endian throughout. Hex strings are lowercase.

---

## 2. Envelope

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | Magic: ASCII `QLB1` (`51 4c 42 31`) |
| 4 | 4 | `payload_len`, unsigned 32-bit. At most 1 048 576 (1 MiB). |
| 8 | `payload_len` | Payload bytes |
| 8 + `payload_len` | 1 | `sig_count`. At most 8; may be 0 (a draft). |
| then, `sig_count` times | 32 | Key ID |
| | 64 | Ed25519 signature |

- A **key ID** is the SHA-256 of the 32-byte Ed25519 public key.
- A signature covers the 19-byte prefix `QuitLock bundle v1` followed by one zero byte (`51 75 69 74 4c 6f 63 6b 20 62 75 6e 64 6c 65 20 76 31 00`), followed by the payload bytes exactly as they appear in the envelope.
- A receiver MUST verify signatures over the payload bytes it received. It MUST NOT parse and re-encode the payload to obtain the bytes to verify.
- A signature whose S value is not reduced (S ≥ L, the group order) MUST be rejected, as RFC 8032 requires. The vector `config_signature_s_not_reduced` checks this. The phone's verdict is the one that counts; signature results shown by the CLI are a preview.
- The suggested file extension is `.qlb`.

Nothing may follow the last signature, with one exception: an `update` bundle stored in a file is followed immediately by the APK (section 4.3).

---

## 3. Canonical JSON

The payload is JSON restricted so that every value has exactly one encoding. A receiver MUST reject a payload that is not in this form. This removes any chance that the CLI (which shows a human what a bundle does) and the phone (which acts on it) read the same signed bytes differently.

- Encoding is UTF-8 with no byte order mark.
- No whitespace anywhere outside strings.
- Value types are object, array, string, integer and boolean. There is no `null` and there are no fractional or exponent numbers.
- **Integers** are non-negative, at most 2^53 − 1 (9007199254740991), written in decimal with no sign and no leading zeros (`0` itself is allowed).
- **Strings** contain no character below U+0020. The only escapes are `\"` and `\\`, and both of those characters MUST be escaped. Every other character, including non-ASCII, appears literally. `\uXXXX`, `\n`, `\/` and the like are not allowed.
- **Object keys** match `[a-z0-9_]{1,64}`, appear in ascending byte order, and are unique.
- Objects and arrays nest at most 16 deep in total.

A receiver checks canonical form by parsing with a parser that accepts only this grammar. This check is separate from signature verification and does not change which bytes are verified.

---

## 4. Payload

The payload is an object with exactly these six keys:

| Key | Type | Meaning |
|---|---|---|
| `v` | integer | Format version. `1`. |
| `type` | string | One of `enrol`, `config`, `update`, `key_add`, `key_remove`, `partner_remove`, `phone_secret_allow`, `exit`. |
| `device_id` | string | 32 hex characters (16 bytes). The device this bundle is for. |
| `seq` | integer | Sequence number: the creation time in Unix milliseconds. |
| `expires` | integer | Expiry time in Unix milliseconds. MUST be greater than `seq`. |
| `body` | object | Depends on `type`; see below. |

Example (an `exit` bundle):

```
{"body":{},"device_id":"514c000102030405060708090a0b0c0d","expires":1800086400000,"seq":1799999940000,"type":"exit","v":1}
```

The CLI needs no saved state to produce a sequence number, so a restored key works from a fresh desktop. The CLI sets `expires` to 24 hours after creation by default.

A body MUST contain exactly the keys listed for its type. The one exception is the config object (4.2), where unknown keys are allowed and handled by the classifier.

### 4.1 `enrol`

| Key | Type | Meaning |
|---|---|---|
| `device_id` | string | MUST equal the payload `device_id`. |
| `owner_keys` | array of strings | One to eight owner public keys, each 64 hex characters. No duplicates. |
| `partner_key` | string | Optional. The partner public key. MUST NOT also be an owner key. Omitted in solo mode. |
| `config` | object | The initial config (4.2). |

The device ID is 16 random bytes chosen by the CLI. The phone adopts it on first enrolment.

### 4.2 `config`

| Key | Type | Meaning |
|---|---|---|
| `config` | object | The full replacement config. |
| `replaces` | object | Optional. The config this one replaces, exactly as the phone reported it. The phone accepts the bundle only while that is the config in force (step 7d). |

`replaces` makes a config bundle say what it changes, inside the signed bytes. A partner asked to approve a change can then be shown the difference from the current config without trusting anything the owner sends alongside, and an approval cannot be reused once the config has moved on. The CLI always includes it. *(Added 2026-11-15, milestone 8. Comparison is by value: the same JSON object, as canonical JSON compares.)*

The config object mirrors the TOML config file:

```
{"apps":{"allowlist":[],"blocklist":[],"browser_allowlist":[],"install_policy":"trusted_installers","trusted_installers":["com.android.vending","org.fdroid.fdroid"]},"chrome":{"disable_incognito":true,"force_safesearch":true,"url_allowlist":[],"url_blocklist":[]},"delay":{"tier":"long"},"dns":{"provider_host":"family-filter-dns.cleanbrowsing.org"},"schema":1}
```

Lists are sets: order and repetition carry no meaning. The CLI SHOULD write them sorted and without duplicates.

A config that has an unknown key anywhere is still valid, but the classifier treats the whole change as loosening. A config that is missing a known key, or has a known key with a value of the wrong type or an unknown enum value, is invalid.

Value rules, schema 1:

| Key | Rule |
|---|---|
| `schema` | The integer `1`. |
| `dns.provider_host` | A host name of at least two labels (letters, digits, inner hyphens; 253 characters at most). Not an IP address, no port. |
| `delay.tier` | `short`, `medium`, `long` or `very_long`. |
| `apps.install_policy` | `open`, `trusted_installers` or `approval_required`. |
| `apps.trusted_installers`, `apps.blocklist`, `apps.allowlist`, `apps.browser_allowlist` | Lists of package names: two or more dot-separated parts, each starting with a letter and continuing with letters, digits or underscores. |
| `chrome.force_safesearch`, `chrome.disable_incognito` | Booleans. |
| `chrome.url_blocklist`, `chrome.url_allowlist` | Lists of non-empty strings without whitespace. |

A list holds at most 1000 entries, each at most 2048 bytes. The four sections `dns`, `delay`, `apps` and `chrome` and every key above are required.

### 4.3 `update`

| Key | Type | Meaning |
|---|---|---|
| `apk_sha256` | string | SHA-256 of the APK, 64 hex characters. |
| `apk_size` | integer | Size of the APK in bytes. |

The APK is not inside the signed payload. In a file it follows the envelope directly: the remaining bytes of the file are the APK and their count MUST equal `apk_size`. In a session it is sent in `APK_DATA` frames (section 8). In both cases the phone MUST check the size and hash before using the APK (step 10a), and MUST also require that the APK is the same app, signed with the same certificates as the installed app, with a version code not lower than the installed one (step 10b).

A phone accepts APKs of at most 64 MiB. A session that sends more in `APK_DATA` frames is ended.

The phone keeps an accepted APK until it is installed or the pending update is cancelled, and checks its hash again while copying it into the installer. When an update's delay has passed, the pending action is cleared before the install starts, because a successful install restarts the app. If the install then fails, the update is dropped and the failure is shown on the phone; the owner sends it again.

### 4.4 `key_add` and `key_remove`

| Key | Type | Meaning |
|---|---|---|
| `public_key` | string | 64 hex characters. |
| `role` | string | `owner` or `partner`. |

A `key_add` with role `partner` MUST also carry a signature by the key it adds (step 7c). That proves the partner holds the key, and it is what lets the in-person join (section 6) work with the partner's signature alone.

`key_remove` removes owner keys only; with role `partner` it is `not_permitted`. The partner is removed with `partner_remove`. *(Amended 2026-11-15, milestone 9.)*

### 4.5 `exit`

The body is the empty object.

### 4.6 `partner_remove`

The body is the empty object. It removes the partner: the partner key and the partner phone secret. *(Added 2026-11-15, milestone 9.)*

### 4.7 `phone_secret_allow`

| Key | Type | Meaning |
|---|---|---|
| `role` | string | `owner` or `partner`. |

It clears that role's phone secret, if any, and for 10 minutes lets a new one be set on the phone without the old one. It needs that role's approval (section 6), which in practice is a signature by that role's key. *(Added 2026-11-15, milestone 9.)*

---

## 5. Acceptance

The phone runs these steps in order and stops at the first failure. Each failure has a result code. The order is normative, because the shared vectors expect one specific code per input.

The inputs are the received bytes and the device state: lifecycle state, device ID (if any), enrolled owner keys, enrolled partner key (if any), whether an owner phone secret and a partner phone secret are set, whether the phone is ready for a partner key (section 6), the last accepted sequence number, the active config, whether a loosening action is pending, the waiting change (section 5.1) if any, and the current time.

| Step | Check | Code on failure |
|---|---|---|
| 1 | The envelope decodes (section 2). | `malformed` |
| 2a | The payload is canonical JSON and its root is an object with an integer `v`. | `malformed` |
| 2b | `v` is 1. | `unsupported_version` |
| 2c | The root has exactly the six keys of section 4, with the right types; `device_id` is 32 hex characters; `expires` > `seq`. | `malformed` |
| 2d | `type` is a known type. | `unsupported_type` |
| 2e | The body has the shape given in section 4 for its type (config contents are checked later, in step 8). | `malformed` |
| 2f | No bytes follow the envelope, unless `type` is `update`. | `malformed` |
| 3a | An `enrol` has at least one signature. | `missing_signature` |
| 3b | No key ID appears twice. | `malformed` |
| 3c | Taking the signatures in order: the key ID belongs to a known key, then the signature verifies. **Every** signature must pass, not just enough of them. | `unknown_key`, `bad_signature` |
| 4 | `device_id` equals the device's ID. Skipped only for an `enrol` on a device that has no ID yet. | `wrong_device` |
| 5 | now < `expires`. | `expired` |
| 6a | `seq` > last accepted sequence number. Skipped when completing a waiting change (5.1). | `stale_sequence` |
| 6b | `seq` ≤ now + 24 hours. Skipped when completing a waiting change. | `sequence_in_future` |
| 7a | The type is allowed in the current lifecycle state (section 6). | `wrong_state` |
| 7b | The action exists in the current mode (section 6). For `enrol` on an ARMED device (a re-pair): its config equals the config in force or is tightening. | `not_permitted` |
| 7c | A `key_add` with role `partner` is signed by the key it adds; an `enrol` is signed by an owner key it lists. | `insufficient_signatures` |
| 7d | For `config` with `replaces`: `replaces` equals the config in force. | `config_changed` |
| 8 | For `enrol` and `config`: the config is valid. | `invalid_config` |
| 9a | If the approvals are complete and the action is delayed: no other loosening action is pending. | `pending_action_exists` |
| 9b | If the approvals present do not include every role the action requires (section 6), the bundle will wait (5.1): the waiting slot is free, or holds this same payload. | `approval_pending` |
| 10a | For `update`: the APK is present, is `apk_size` bytes long and has SHA-256 `apk_sha256`. A session must not also carry bytes after the envelope. When completing a waiting update, an APK may be left out; the one stored with the waiting change is used. | `apk_mismatch` (`malformed` for the second sentence) |
| 10b | For `update`: the APK may replace the installed app (section 4.3). | `apk_rejected` |

**Known keys** in step 3c are the enrolled owner and partner keys, and for a `key_add` with role `partner`, the key it adds. For an `enrol` bundle they are instead the keys listed in its own body, since nothing is enrolled yet; an enrolment is trusted on first use, which is safe because it is only accepted when nothing is enforced, or after the user started a re-pair on the phone itself; and a re-pair while armed cannot loosen the config (step 7b), so the new keys gain nothing that skips the delay.

**Approvals** in step 9 are the roles of the signatures that verified, plus, for a waiting change, the roles approved on the phone. A signature by the key a `key_add` adds is not an approval by anyone: it only proves the key is held.

Step 6b exists because the sequence number is a timestamp. Without it, one bundle with a far-future `seq` would make the phone refuse every later bundle.

On acceptance with complete approvals, the phone stores the greater of `seq` and the last accepted sequence number, then applies the action at once or starts its countdown. The sequence number is consumed either way, including when the countdown is later cancelled. A rejected bundle changes nothing except the event log. A bundle that waits consumes nothing yet.

The time used in steps 5 and 6 is the phone's wall clock. While armed, the user cannot change it (the date and time restriction, with automatic time forced on).

### 5.1 Waiting changes

The phone keeps at most one **waiting change**: the envelope exactly as received (payload and the signatures that verified), the roles approved on the phone, and for an `update`, the APK. The result is `ok` with effect `waiting` (section 8.4).

- **More signatures.** A bundle whose payload bytes equal the waiting change's payload is checked by the steps above, with steps 6a and 6b skipped, and its verified signatures are added to the stored ones (at most 8 in all). If the approvals are then complete, the change is accepted; otherwise it stays waiting. Any other bundle that would wait while one is waiting is refused with `approval_pending`; a bundle that does not need to wait is handled as usual and leaves the waiting change alone.
- **Phone approvals.** A person who still has to approve types their phone secret on the phone. A right answer adds their role. If the approvals are then complete, the phone runs the steps again on the stored envelope, with 6a and 6b skipped, and accepts or drops it.
- **A tap.** One case accepts a tap in place of an owner approval: a `key_add` with role `partner` that arrived while the phone was ready for a partner, when no owner phone secret is set. It adds a partner and so tightens protection.
- **Dropped.** If a later check fails (for example `expired` or `config_changed`), the waiting change is dropped. `pending_action_exists` does not drop it; it stays waiting until the countdown is over or cancelled. It is also dropped when it expires, when it is cancelled on the phone, after an `enrol`, and at teardown.
- **Drafts.** A draft has no signatures; every approval is given on the phone. The phone also makes drafts itself, for actions started on the phone (Request exit): a payload with its own device ID, `seq` set to now, and `expires` set to 7 days later.

---

## 6. Who may do what

**Lifecycle states.** `enrol` is accepted only when the device is UNARMED with no keys enrolled, or while it waits for a re-pair (the user tapped "Pair a new key"; in partner mode, after that action's delay). An accepted enrolment replaces every key, clears both phone secrets and any waiting change, and ends the wait. Every other type requires keys to be enrolled.

**Modes.** Solo mode has no partner. Partner mode has a partner: a partner key, a partner phone secret, or both.

"Owner" below means a valid signature from any one enrolled owner key, or the owner phone secret typed on the phone for a waiting change. "Partner" means a valid signature from the partner key, or the partner phone secret typed on the phone.

| Action | Solo | Partner mode | Timing while ARMED |
|---|---|---|---|
| `config`, tightening | Owner | Owner | Immediate |
| `config`, loosening | Owner | Owner and partner | Delayed |
| `update` | Owner | Owner and partner | Delayed |
| `key_add`, role `owner` | Owner | Owner and partner | Delayed |
| `key_add`, role `partner` | Owner (a tap, while ready for a partner; 5.1) | Partner, if the partner has no key yet; otherwise `not_permitted` | Immediate |
| `key_remove` (owner keys) | Owner | Owner and partner | Delayed |
| `partner_remove` | `not_permitted` | Owner and partner | Delayed |
| `phone_secret_allow`, role `owner` | Owner | Owner | Immediate |
| `phone_secret_allow`, role `partner` | `not_permitted` | Partner | Immediate |
| `exit` | Owner | Owner and partner | Delayed |

Further rules:

- `key_add` is `not_permitted` if the key is already enrolled in either role. `key_remove` is `not_permitted` if the role is `partner`, if the key is not an enrolled owner key, or if it is the last owner key.
- "Delayed" means the action waits out the config delay tier in force when its approvals become complete. Whether a `config` bundle is tightening or loosening is decided by the classifier in the main specification; when in doubt it is loosening.
- While UNARMED nothing is enforced, so every accepted bundle applies immediately once its approvals are complete.
- **Ready for a partner.** On the phone, Add a partner, then Use a computer, makes the phone ready for a partner key for 10 minutes, or until the user stops it. It is offered only while there is no partner. A `key_add` with role `partner` that arrives then, signed only by the key it adds, waits for the owner to confirm on the phone (5.1).
- The actions started on the phone (pair a new key, cancel a pending action, cancel a waiting change, open a session, add a partner with a phone secret, set or change a phone secret) involve no bundle. Pairing a new key is immediate in solo mode; in partner mode it is a pending action (`key_replacement`) that waits the longer of the tier and 72 hours.
- A re-pair `enrol` on an ARMED device must carry the config in force or a tightening of it; otherwise `not_permitted` (step 7b). Before arming nothing is enforced, so any valid config is accepted.

*(Amended 2026-11-15: `exit` was `not_permitted` in solo mode, and the phone had a keyless exit and a keyless key replacement instead of re-pairing. See the main specification, invariant 2. Amended again 2026-11-15, milestone 9: phone secrets, waiting changes, `partner_remove` and `phone_secret_allow`.)*

---

## 7. Test vectors

`vectors/bundles.json` holds the shared vectors. Each has:

| Field | Meaning |
|---|---|
| `name`, `description` | What the vector exercises. |
| `bundle_hex` | The bytes as received. |
| `device` | Device state before the bundle arrives: `state` (`unarmed` or `armed`), `device_id` (or null), `owner_keys`, `partner_key` (or null), `last_seq`, `pending_action`, `config` (or null), `awaiting_re_enrolment` (true while waiting for a re-pair). Optional, each false or null when missing: `owner_phone_secret` and `partner_phone_secret` (true when set), `partner_ready` (true while ready for a partner key), `waiting` (the waiting change: `bundle_hex` and `phone_approvals`, a list of roles). |
| `now_ms` | The device's clock. |
| `expect` | `{"result":"accept"}` or `{"result":"reject","code":"<code from section 5>"}`. An accept may carry `"effect"`: `immediate`, `delayed` or `waiting`. It is present wherever the timing does not depend on the tightening classifier. |

`vectors/classifier.json` holds cases for step 8 and for the tightening classifier: `changes` (a `current` and a `proposed` config, and `expect`: `tightening` or `loosening`) and `configs` (a `config` and whether it is `valid`).

`vectors/keys.json` lists the public keys and key IDs of the test keys. See `vectors/README.md` for how the vectors are generated and how to regenerate them.

Both test suites MUST run every vector and get the expected result. A vector is only ever changed together with this document.

---

## 8. Session

A session carries bundles and read-only requests between the CLI and the app over USB: through the USB accessory, or through adb. It adds convenience, not trust: the app treats everything it receives as untrusted input and runs section 5 on every bundle. Both transports carry the same frames (8.2); only how a connection starts differs.

### 8.1 Transport

A session offers both transports while it is open. The first connection to reach it serves the session; any other is refused (adb: closed without a hello; USB: its sync gets no answer). *(USB accessory added 2026-11-17, milestone 12.)*

#### USB accessory (Android Open Accessory)

- The CLI looks for a phone by its USB interfaces: MTP (`ff/ff/00` named `MTP`), PTP (`06/01/01`) or adb (`ff/42/01`). It never sends the requests below to any other device.
- It switches the phone into accessory mode with AOA requests 51 (get protocol, at least 1), 52 (strings) and 53 (start). The strings are manufacturer `QuitLock`, model `QuitLock CLI`, description `QuitLock command-line tool`, version `1`, and an empty URI and serial. The phone comes back as `18d1:2d00`, or `18d1:2d01` with adb.
- The app handles that accessory (`res/xml/accessory_filter.xml`). It opens it only while a session is open, and from then on keeps it open, reading on one thread, until the cable goes: a closed accessory cannot be opened again while a read on it is still blocked. Between sessions everything read is discarded.
- **Sync.** A session starts with a sync record from the CLI: 16 bytes `00 'QuitLock-sync' 00 01`, then a 16-byte random nonce. The app, once a session is open and takes the connection, sends the same 32 bytes back and then the hello. The app discards everything before the record; the CLI discards everything before the answer (at most 4 MiB). A record that reached the phone while no session listened gets no answer; the CLI sends it again after 1.5 seconds without one.
- **Packets.** Every write on either side ends in a short USB packet: a write whose length is a multiple of 64 is sent as two, the last byte apart. No side sends a zero-length packet. The app reads 16384 bytes at a time.
- The session ends when the sync's session ends, as below, or when the cable goes.

#### adb

- The app listens on a Unix socket in the abstract namespace named `<application id>.session` (so `org.quitlock.app.session`, or `org.quitlock.app.dev.session` for a dev build). It listens only while a session is open.
- The CLI reaches it with `adb forward tcp:<port> localabstract:<name>` and removes the forward when done.
- The app checks the peer credentials of each connection and closes any whose UID is not the adb shell user (2000). A refused connection gets no hello and does not end the session. A dev build also accepts UID 0, because adbd runs as root on some emulator images.
- The session ends when the accepted connection ends, for any reason.
- One connection at a time.
- On an armed phone in a release build adb is on only if the user opened the session with "Connect with USB debugging" (QUITLOCK_SPEC.md section 9).

### 8.2 Frames

Each frame is a 1-byte type, a 4-byte length, then that many bytes of body. The length is at most 1 MiB. JSON bodies are canonical JSON (section 3).

| Type | Name | Direction | Body |
|---|---|---|---|
| `0x01` | `HELLO` | app → CLI | JSON, see 8.3. Sent once, first. |
| `0x02` | `REQUEST` | CLI → app | JSON `{"op":"status"}`, `{"op":"config"}`, `{"op":"waiting"}` (section 8.3.2) or `{"op":"log","from":<n>}` (section 8.5). Read-only; no signature. |
| `0x03` | `RESPONSE` | app → CLI | JSON answer to a `REQUEST`. |
| `0x04` | `BUNDLE` | CLI → app | One envelope (section 2), with nothing after it. |
| `0x05` | `APK_DATA` | CLI → app | A chunk of the APK for the preceding `update` bundle. At most 64 KiB per frame. |
| `0x06` | `APK_END` | CLI → app | Empty. All APK bytes have been sent. |
| `0x07` | `RESULT` | app → CLI | JSON, see 8.4. One per `BUNDLE`; for an `update`, sent after `APK_END`. |
| `0x08` | `BYE` | either | Empty. The sender is closing the session. |

An unknown frame type, an oversized frame or a frame out of order ends the session.

### 8.3 Hello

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
| `partner_ready` | `true` while the phone is ready for a partner key (section 6). Added 2026-11-15, milestone 9; missing means `false`. |

A phone that reports `pairing` accepts one enrolment, which must carry the device ID the phone already has. While armed, its config must be the one in force or tighter, so the CLI sends the config it reads with `{"op":"config"}`.

The hello is not signed and proves nothing. The CLI uses it for display and to pick the device ID for new bundles.

### 8.3.1 Status response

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
| `waiting` | Present only while a change waits (5.1): `type`, `approved` and `needs` (lists of roles), `expires` (Unix milliseconds). Added 2026-11-15, milestone 9. |

### 8.3.2 Waiting change

The answer to `{"op":"waiting"}` is `{}` when nothing waits, otherwise `{"bundle":"<hex>","approved":[...],"needs":[...]}`: the stored envelope (payload and its signatures, without any APK), and the roles. The CLI shows it with the same summary as `inspect`; a partner who approves adds their signature and sends the envelope back as a `BUNDLE`, which completes it (5.1). The hex proves nothing by itself: the partner's CLI checks the signatures it can and the phone checks them all again.

### 8.4 Result

```
{"code":"ok","effect":"delayed","deadline":1800086400000}
```

`code` is `ok` or a failure code from section 5. On `ok`, `effect` is `immediate`, `delayed` or `waiting` (5.1; `needs` then lists the roles still to approve), and `deadline` (Unix milliseconds, an estimate for display) is present when delayed.

### 8.5 Event log

The answer to `{"op":"log","from":<n>}` is `{"entries":[<line>,...],"next":<n>}`: entries whose `i` is at least `from`, oldest first, each the exact stored line as a JSON string. `next` is present when there is more; ask again with `from` set to it. A missing `from` means 0. A page is at most about 256 KiB.

Each line is canonical JSON (section 3):

```
{"data":{"code":"ok","effect":"delayed","type":"config","via":"session"},"i":41,"kind":"bundle","prev":"9f2c…","t":1800000000000}
```

| Key | Meaning |
|---|---|
| `i` | Entry number, from 0, never reused. The phone keeps the newest 5000 entries, so the first line received may not be entry 0. |
| `t` | The phone's wall clock, Unix milliseconds. |
| `kind` | What happened; see below. |
| `prev` | SHA-256, as 64 hex characters, of the previous entry's line exactly as stored; 64 zeros for entry 0. |
| `data` | An object, by kind. |

A reader checks that each line's `prev` is the SHA-256 of the line before it and that `i` goes up by one; for entry 0, that `prev` is all zeros. It hashes the received string, never a re-encoding. The chain makes later edits, removals and reordering visible; it is not signed, and is read over an unsigned session.

| `kind` | `data` |
|---|---|
| `arm` | `dns_host`, `delay_tier` |
| `disarm` | `how`: `exit` or `dev_removal` |
| `teardown` | (empty) |
| `session_open` | `limit_ms` |
| `session_close` | `reason` (`time_limit`, `computer_finished`, `connection_lost`, `disconnected`, `tamper`, `app_stopped`), `open_ms`. `app_stopped`: the app's process ended during the session and this entry was written when it next started. |
| `tamper` | `what`: a list of codes, one for each change against policy found while a session was open; `package` for `adb_install`. Codes: `proxy`, `private_dns`, `restrictions`, `auto_time`, `uninstall_block`, `wireless_debugging`, `background_restricted`, `battery_optimized`, `job_cancelled`, `app_unsuspended`, `adb_install`. Always followed by a `session_close` with reason `tamper`. A reader shows a code it does not know as it is. |
| `bundle` | `type` (as the bundle claims, or `unreadable`), `via` (`session` or `file`), `code` (section 5), `effect` when `ok` |
| `pending_start` | `kind` (as in 8.3.1), `delay_ms` |
| `pending_cancel`, `pending_done` | `kind` |
| `config` | `config`: the whole config now in force |
| `keys` | `reason` (`enrolment`, `re_pair`, `key_add`, `key_remove`, `partner_remove`), `owner_key_ids`, `partner_key_id` if any |
| `waiting` | `step` (`started`, `approved`, `completed`, `cancelled`, `expired`, `dropped`), `type`; `role` and `via` (`phone`, `tap` or `signature`) for `approved`; `code` for `dropped` |
| `phone_secret` | `role`, `step` (`set`, `changed`, `removed`, `allowed`, `cleared`), `kind` (`pin`, `password`, `screen_lock`) for `set` and `changed`. Never the secret. |
| `phone_secret_wrong` | `role`, `failures` (the count so far), `wait_ms` before the next try |
| `partner_ready` | `step` (`ready`, `stopped`, `expired`) |
| `re_pair` | `step`: `ready` or `cancelled` |
| `self_check` | `problems`: a list of strings, empty when problems found earlier have cleared. Written only when the list changes. |
| `app` | `package`, `step` (`suspended`, `resuspended`, `released`), `reason` (`blocklist`, `browser`, `untrusted_source`, `needs_approval`) unless released |
| `update` | `step` (`installing`, `installed`, `failed`), `version`, `error` when failed |

Entries that follow from a bundle (`pending_start`, `config`, `keys`) come after its `bundle` entry. A reader shows kinds it does not know rather than rejecting the log.

---

## 9. CLI key file

This format never leaves the computer it is on, except as a backup made with `quitlock key export`. The phone never sees it; the phone stores public keys only.

A key file is exactly 136 bytes:

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | Magic: ASCII `QLK1` |
| 4 | 4 | Argon2id memory cost in KiB |
| 8 | 4 | Argon2id iterations |
| 12 | 4 | Argon2id parallelism |
| 16 | 16 | Salt |
| 32 | 24 | XChaCha20-Poly1305 nonce |
| 56 | 32 | Ed25519 public key |
| 88 | 48 | Ciphertext: the 32-byte Ed25519 seed, encrypted, with its 16-byte tag |

- The encryption key is 32 bytes from Argon2id (version 0x13) over the passphrase and salt, with the parameters in the header.
- The first 88 bytes (the whole header) are the associated data, so changing any header field makes decryption fail.
- New files use 64 MiB, 3 iterations, parallelism 1. Because the parameters are stored per file, they can be raised later without a format change. A reader refuses parameters above 4 GiB, 64 iterations or parallelism 16.
- The public key is readable without the passphrase, so `quitlock key list` can show key IDs.
- The default file extension is `.qlkey`.
- A key file may be rebuilt from its **recovery phrase**: the 32-byte seed as 24 words of the BIP-39 English word list, with BIP-39's 8-bit checksum. The words encode the seed itself; BIP-39's own seed derivation is not used. *(Added 2026-11-15, milestone 9.)*

---

## 10. Partner invite and reply files

These carry a remote partner's key to the owner (main specification, section 6, "Becoming a partner"). Neither holds a secret, and neither is trusted: the phone checks the bundle in full, and the two people compare fingerprints.

**Invite.** Written by `quitlock partner invite`; the default name is `quitlock-invite-<time>.json`. One canonical JSON object (section 3) followed by a newline:

| Key | Type | Meaning |
|---|---|---|
| `quitlock_invite` | integer | Format version, `1`. A reader refuses any other. |
| `device_id` | string | The phone's device ID, 32 hex characters. |
| `owner_keys` | array of strings | The owner public keys enrolled when the invite was made, 64 hex characters each, 1 to 8 of them, so the partner can read out their fingerprints. |
| `created` | integer | Unix milliseconds. |
| `expires` | integer | Unix milliseconds; 7 days after `created`. A partner's CLI refuses an expired invite. |

**Reply.** Written by `quitlock partner join <invite>`; the default name is `quitlock-partner-reply-<time>.qlb`. It is an ordinary bundle (section 2): a `key_add` with role `partner` for the invite's device, signed by the key it adds and by nothing else. It expires at the invite's expiry or 7 days after it was made, whichever is first. `quitlock partner accept` checks that it is exactly that, then adds an owner signature and sends it; the phone applies it at once (section 6).

**Fingerprint.** The form people compare, here and on the phone: the first 8 bytes of the key ID in upper-case hex, in groups of four, for example `A1B2 C3D4 E5F6 0718`.

*(Added 2026-11-15, milestone 9.)*
