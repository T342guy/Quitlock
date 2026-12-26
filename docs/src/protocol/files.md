---
title: "Key files and partner files"
description: "The files the desktop programs write: the encrypted key file, the partner invite and reply files, and the Wi-Fi links."
---

## Key file

The desktop programs share this format and the folder it is kept in. It never leaves the computer it is on, except as a backup made with `quitlock key export`. The phone never sees it; the phone stores public keys only.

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
- A key file may be rebuilt from its **recovery phrase**: the 32-byte seed as 24 words of the BIP-39 English word list, with BIP-39's 8-bit checksum. The words encode the seed itself; BIP-39's own seed derivation is not used.

## Partner invite and reply files

These carry a remote partner's key to the owner ([Becoming a partner](../design/authorisation.md#becoming-a-partner)). Neither holds a secret, and neither is trusted: the phone checks the bundle in full, and the two people compare fingerprints.

**Invite.** Written by **Write an invite…** in the desktop app, or `quitlock partner invite`; the default name is `quitlock-invite-<time>.json`. One canonical JSON object ([Canonical JSON](bundles.md#canonical-json)) followed by a newline:

| Key | Type | Meaning |
|---|---|---|
| `quitlock_invite` | integer | Format version, `1`. A reader refuses any other. |
| `device_id` | string | The phone's device ID, 32 hex characters. |
| `owner_keys` | array of strings | The owner public keys enrolled when the invite was made, 64 hex characters each, 1 to 8 of them, so the partner can read out their fingerprints. |
| `created` | integer | Unix milliseconds. |
| `expires` | integer | Unix milliseconds; 7 days after `created`. A partner's desktop program refuses an expired invite. |

**Reply.** Written by **Join from an invite…**, or `quitlock partner join <invite>`; the default name is `quitlock-partner-reply-<time>.qlb`. It is an ordinary bundle ([Envelope](bundles.md#envelope)): a `key_add` with role `partner` for the invite's device, signed by the key it adds and by nothing else. It expires at the invite's expiry or 7 days after it was made, whichever is first. **Open my partner's reply…** (or `quitlock partner accept`) checks that it is exactly that, then adds an owner signature and sends it; the phone applies it at once ([Who may do what](verification.md#who-may-do-what)).

**Fingerprint.** The form people compare, here and on the phone: the first 8 bytes of the key ID in upper-case hex, in groups of four, for example `A1B2 C3D4 E5F6 0718`.

## Wi-Fi links

`wifi.json`, in the folder of the key files and written so that only the user can read it, holds the phones this computer is set up to reach over the [Wi-Fi link](wifi.md). It never leaves the computer. It is [canonical JSON](bundles.md#canonical-json): `v` (`1`) and `phones`, an array of objects:

| Field | Type | Meaning |
|---|---|---|
| `device_id` | string | The phone's device ID, 32 hex characters. |
| `phone_key` | string | The phone's static key, 64 hex characters, as its hello gave it over a cable. The computer talks to no other. |
| `link_key` | string | This computer's private link key for this phone, 64 hex characters. Each phone gets one of its own, so two phones cannot tell that the same computer uses both. |
| `cert` | string | The [link certificate](wifi.md#link-certificate), in hex. |
| `last` | string | Optional: the address and port where the phone was last reached. |
| `refused` | boolean | `true` after the phone answered `not_linked`: it is not tried again until it is set up again, or a person gives its address. |

Whoever has this file can read what the phone shows a computer while QuitLock is open on it, but change nothing ([Threat model](../design/threat-model.md#wi-fi)). A file that cannot be read is reported, and setting a phone up starts a new one.
