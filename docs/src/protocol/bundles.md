---
title: "Bundles"
description: "The signed bundle format that carries every change to the phone: its fields, canonical JSON and signatures. Normative."
---

These pages are normative for the bundle format (this page, [Verification](verification.md) and [Test vectors](vectors.md)), the [connection protocol](sessions.md) with the [event log](event-log.md) it carries, and the [files the desktop programs write](files.md). The desktop programs (Rust) create bundles and the app (Kotlin) verifies them; both are tested against the shared vectors in `protocol/vectors/`.

The words MUST, MUST NOT, SHOULD and MAY are used as in RFC 2119.

Status: bundle format version 1 and [connection protocol](sessions.md) version 2, both released with 1.0.0-rc1. A change to either now follows [Versions and compatibility](compatibility.md).

## Overview

A **bundle** is one signed command for one phone. It has two layers:

- The **payload**: [canonical JSON](#canonical-json) saying what to do, for which device, with a sequence number and an expiry time.
- The **envelope**: a small binary frame holding the payload bytes and up to sixteen Ed25519 signatures over them. A bundle with no signature is a **draft**, which can only wait on the phone to be approved there ([Waiting changes](verification.md#waiting-changes)).

The phone treats a bundle the same way whether it arrives over a connection or from an imported file. All security comes from the checks in [Acceptance](verification.md#acceptance), never from how the bundle arrived.

Byte order is big-endian throughout. Hex strings are lowercase.

## Envelope

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | Magic: ASCII `QLB1` (`51 4c 42 31`) |
| 4 | 4 | `payload_len`, unsigned 32-bit. At most 1 048 576 (1 MiB). |
| 8 | `payload_len` | Payload bytes |
| 8 + `payload_len` | 1 | `sig_count`. At most 16; may be 0 (a draft). Sixteen is enough for an owner, ten partners and a key being added. |
| then, `sig_count` times | 32 | Key ID |
| | 64 | Ed25519 signature |

- A **key ID** is the SHA-256 of the 32-byte Ed25519 public key.
- A signature covers the 19-byte prefix `QuitLock bundle v1` followed by one zero byte (`51 75 69 74 4c 6f 63 6b 20 62 75 6e 64 6c 65 20 76 31 00`), followed by the payload bytes exactly as they appear in the envelope.
- A receiver MUST verify signatures over the payload bytes it received. It MUST NOT parse and re-encode the payload to obtain the bytes to verify.
- A signature whose S value is not reduced (S ≥ L, the group order) MUST be rejected, as RFC 8032 requires. The vector `config_signature_s_not_reduced` checks this. The phone's verdict is the one that counts; signature results shown by a desktop program are a preview.
- The suggested file extension is `.qlb`.

Nothing may follow the last signature, with one exception: an `update` bundle stored in a file is followed immediately by the APK ([`update`](#update)).


## Canonical JSON

The payload is JSON restricted so that every value has exactly one encoding. A receiver MUST reject a payload that is not in this form. This removes any chance that a desktop program (which shows a person what a bundle does) and the phone (which acts on it) read the same signed bytes differently.

- Encoding is UTF-8 with no byte order mark.
- No whitespace anywhere outside strings.
- Value types are object, array, string, integer and boolean. There is no `null` and there are no fractional or exponent numbers.
- **Integers** are non-negative, at most 2^53 − 1 (9007199254740991), written in decimal with no sign and no leading zeros (`0` itself is allowed).
- **Strings** contain no character below U+0020. The only escapes are `\"` and `\\`, and both of those characters MUST be escaped. Every other character, including non-ASCII, appears literally. `\uXXXX`, `\n`, `\/` and the like are not allowed.
- **Object keys** match `[a-z0-9_]{1,64}`, appear in ascending byte order, and are unique.
- Objects and arrays nest at most 16 deep in total.

A receiver checks canonical form by parsing with a parser that accepts only this grammar. This check is separate from signature verification and does not change which bytes are verified.


## Payload

The payload is an object with exactly these six keys:

| Key | Type | Meaning |
|---|---|---|
| `v` | integer | Format version. `1`. |
| `type` | string | One of `enrol`, `config`, `update`, `key_add`, `key_remove`, `partner_remove`, `phone_secret`, `rule`, `exit`. |
| `device_id` | string | 32 hex characters (16 bytes). The device this bundle is for. |
| `seq` | integer | Sequence number: the creation time in Unix milliseconds. |
| `expires` | integer | Expiry time in Unix milliseconds. MUST be greater than `seq`. |
| `body` | object | Depends on `type`; see below. |

Example (an `exit` bundle):

```
{"body":{},"device_id":"514c000102030405060708090a0b0c0d","expires":1800086400000,"seq":1799999940000,"type":"exit","v":1}
```

A desktop program needs no saved state to produce a sequence number, so a restored key works on a fresh computer. The desktop programs set `expires` to 24 hours after creation by default.

A body MUST contain exactly the keys listed for its type. The one exception is the config object ([`config`](#config)), where unknown keys are allowed and handled by the classifier.

### `enrol`

| Key | Type | Meaning |
|---|---|---|
| `device_id` | string | MUST equal the payload `device_id`. |
| `owner_keys` | array of strings | One to eight owner public keys, each 64 hex characters. No duplicates. |
| `partner_keys` | array of strings | Optional. One to ten partner public keys. No duplicates, and none of them an owner key. Omitted in solo mode. |
| `rule` | object | Optional, and only with `partner_keys`. The partners' rule ([`rule`](#rule)); it MUST fit the number of partner keys. Omitted, it is `{"at_once":0,"delayed":1,"tighten":0}`. |
| `config` | object | The initial config ([`config`](#config)). |

The device ID is 16 random bytes chosen by the desktop program at setup. The phone adopts it on first enrolment.

### `config`

| Key | Type | Meaning |
|---|---|---|
| `config` | object | The full replacement config. |
| `replaces` | object | Optional. The config this one replaces, exactly as the phone reported it. The phone accepts the bundle only while that is the config in force (step 7d). |

`replaces` makes a config bundle say what it changes, inside the signed bytes. A partner asked to approve a change can then be shown the difference from the current config without trusting anything the owner sends alongside, and an approval cannot be reused once the config has moved on. The desktop programs include it, except when the CLI writes the bundle with `--device-id` and never reads the phone's config. Comparison is by value: the same JSON object, as canonical JSON compares.

The config object mirrors the TOML config file:

```
{"apps":{"allowlist":[],"blocklist":[],"browser_allowlist":[],"install_policy":"trusted_installers","trusted_installers":["com.android.vending","org.fdroid.fdroid"]},"chrome":{"disable_incognito":true,"force_safesearch":true,"safe_sites":true,"url_allowlist":[],"url_blocklist":[]},"delay":{"tier":"long"},"dns":{"fallback_host":"adult-filter-dns.cleanbrowsing.org","provider_host":"family.cloudflare-dns.com"},"schema":1}
```

Lists are sets: order and repetition carry no meaning. A writer SHOULD write them sorted and without duplicates.

A config that has an unknown key anywhere is still valid, but the classifier treats the whole change as loosening. A config that is missing a known key, or has a known key with a value of the wrong type or an unknown enum value, is invalid.

Value rules, schema 1:

| Key | Rule |
|---|---|
| `schema` | The integer `1`. |
| `dns.provider_host` | A host name of at least two labels (letters, digits, inner hyphens; 253 characters at most). Not an IP address, no port. |
| `dns.fallback_host` | Optional, and absent means none. A host name by the same rule as `dns.provider_host`, whose registered domain differs from that of `dns.provider_host`: its last two labels, or its last three when the top-level label has two letters and the one before it is one of `ac`, `co`, `com`, `edu`, `go`, `gob`, `gov`, `ltd`, `mil`, `ne`, `net`, `nic`, `or`, `org` or `plc`, compared in lower case, with `one.one` counted as `cloudflare-dns.com`. A config that breaks this is invalid. Writers leave the key out when there is no fallback. |
| `delay.tier` | `short`, `medium`, `long` or `very_long`. |
| `apps.install_policy` | `open`, `trusted_installers` or `approval_required`. |
| `apps.trusted_installers`, `apps.blocklist`, `apps.allowlist`, `apps.browser_allowlist` | Lists of package names: two or more dot-separated parts, each starting with a letter and continuing with letters, digits or underscores. |
| `chrome.force_safesearch`, `chrome.disable_incognito` | Booleans. |
| `chrome.safe_sites` | A boolean, optional: absent means `false`. Writers leave it out when it is `false`, so an app from before it existed sees it only when it is turned on, and then reads it as an unknown key (valid, but every change counts as loosening). |
| `chrome.url_blocklist`, `chrome.url_allowlist` | Lists of non-empty strings without whitespace. |
| `connect` | An object, optional: absent means every key in it is absent. |
| `connect.wifi` | A boolean, optional: absent means `false`. A change of it moves the phone's own switch ([Connecting](../design/connecting.md#wi-fi)); until 1.0.0-rc5 it was the switch. Writers leave the whole `connect` section out when it is `false`, for the same reason as `chrome.safe_sites`. |

A list holds at most 1000 entries, each at most 2048 bytes. The four sections `dns`, `delay`, `apps` and `chrome` and every key above except `dns.fallback_host`, `chrome.safe_sites`, `connect` and `connect.wifi` are required. An app from before an optional key existed reads it as an unknown key.

### `update`

| Key | Type | Meaning |
|---|---|---|
| `apk_sha256` | string | SHA-256 of the APK, 64 hex characters. |
| `apk_size` | integer | Size of the APK in bytes. |

The APK is not inside the signed payload. In a file it follows the envelope directly: the remaining bytes of the file are the APK and their count MUST equal `apk_size`. Over a connection it is sent in `APK_DATA` frames ([Connection protocol](sessions.md)). In both cases the phone MUST check the size and hash before using the APK (step 10a), and MUST also require that the APK is the same app, signed with the same certificates as the installed app, with a version code not lower than the installed one (step 10b).

A phone accepts APKs of at most 64 MiB. A connection that sends more in `APK_DATA` frames is ended.

An accepted update is installed at once. A phone running 1.0.0-rc1 or earlier makes it count down first while armed ([Who may do what](verification.md#who-may-do-what)), and keeps the APK until then or until the pending update is cancelled. The phone checks the APK's hash again while copying it into the installer. When a counted-down update's delay has passed, the pending action is cleared before the install starts, because a successful install restarts the app. If the install then fails, the update is dropped and the failure is shown on the phone; the owner sends it again.

### `key_add` and `key_remove`

| Key | Type | Meaning |
|---|---|---|
| `public_key` | string | 64 hex characters. |
| `role` | string | `owner` or `partner`. |

A `key_add` with role `partner` MUST also carry a signature by the key it adds (step 7c). That proves the partner holds the key, and it is what lets the in-person join ([Who may do what](verification.md#who-may-do-what)) work with the partner's signature alone.

A phone has at most ten partner keys. A second or later partner key is a loosening action: it needs the owner and as many partners as the rule asks for loosening ([Who may do what](verification.md#who-may-do-what)). It is `not_permitted` while a partner phone secret is set, since a phone secret belongs to one partner and would no longer say whose it is.

`key_remove` removes owner keys only; with role `partner` it is `not_permitted`. Partners are removed with `partner_remove`.

### `exit`

The body is the empty object.

### `partner_remove`

The body is the empty object, or names one partner key:

| Key | Type | Meaning |
|---|---|---|
| `public_key` | string | Optional. The partner key to remove, 64 hex characters. Required when the phone has two or more partner keys. |

Removing the last partner returns the phone to solo mode: the partner phone secret and the rule go too. Removing one of several leaves the others; the rule is brought down to the partners left, if it asks for more ([The partners' rule](verification.md#the-partners-rule)).

### `rule`

| Key | Type | Meaning |
|---|---|---|
| `rule` | object | The new rule: exactly the keys `at_once`, `delayed` and `tighten`, each an integer from 0 to 10. |

- `delayed`: how many partners, with the owner, a loosening action needs. At least 1.
- `at_once`: how many partners, with the owner, make a loosening action apply at once instead of waiting out the delay. 0 means never; otherwise at least `delayed`.
- `tighten`: how many partners may approve a tightening config without the owner. 0 means none may.

A rule that breaks these is malformed. One that asks for more partners than the phone has is `not_permitted`. A phone in solo mode has no rule.

### `phone_secret`

| Key | Type | Meaning |
|---|---|---|
| `role` | string | `owner` or `partner`. |
| `kind` | string | `pin` or `password`. |
| `salt` | string | 16 random bytes, hex. |
| `hash` | string | 32 bytes, hex: Argon2id (version 0x13, parallelism 1) of the PIN or password's UTF-8 bytes with `salt`. |
| `memory_kib` | integer | Argon2id memory, 65536 to 262144 KiB. QuitLock uses 65536. |
| `iterations` | integer | Argon2id passes, 3 to 16. QuitLock uses 3. |

Exactly these keys. It makes that role's phone secret the PIN or password of the key that signs it, replacing any they had, and clears that role's wrong tries ([Phone secrets](../design/authorisation.md#phone-secrets)). It must be signed by a key of that role: it never waits for an approval on the phone. Parameters outside the ranges are malformed, since a weaker hash would make the phone the easier place to guess from. The shared vectors `phone_secret_*` use the password `correct horse 42`, so each side can check the other's hash.
