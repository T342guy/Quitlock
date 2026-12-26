---
title: "Test vectors"
description: "The shared test vectors that the Rust and Kotlin code must both pass, byte for byte, and what each field means."
---

`vectors/bundles.json` holds the shared vectors. Each has:

| Field | Meaning |
|---|---|
| `name`, `description` | What the vector exercises. |
| `bundle_hex` | The bytes as received. |
| `device` | Device state before the bundle arrives; its fields are below. |
| `now_ms` | The device's clock. |
| `expect` | `{"result":"accept"}` or `{"result":"reject","code":"<code>"}`, with a code from [Acceptance](verification.md#acceptance). An accept may carry `"effect"`: `immediate`, `delayed` or `waiting`. It is present wherever the timing does not depend on the tightening classifier. |

The fields of `device`:

- `state`: `unarmed` or `armed`.
- `device_id`: or null.
- `owner_keys`, and `partner_keys` (a list, empty in solo mode).
- `rule`: optional; missing or null means the default, `{"at_once":0,"delayed":1,"tighten":0}`.
- `last_seq`, `pending_action`, and `config` (or null).
- `awaiting_re_enrolment`: true while waiting for a re-pair.
- Optional, each false or null when missing:
  - `owner_phone_secret` and `partner_phone_secret`: true when set;
  - `partner_ready`: true while ready for a partner key;
  - `waiting`: the waiting change, with `bundle_hex` and `phone_approvals` (a list of roles).

`vectors/classifier.json` holds cases for step 8 and for the tightening classifier: `changes` (a `current` and a `proposed` config, and `expect`: `tightening` or `loosening`) and `configs` (a `config` and whether it is `valid`).

`vectors/keys.json` lists the public keys and key IDs of the test keys. See `vectors/README.md` for how the vectors are generated and how to regenerate them.

Both test suites MUST run every vector and get the expected result. A vector is only ever changed together with this document.

## Wi-Fi link

`vectors/wifi.json` holds the [Wi-Fi link](wifi.md)'s vectors, generated with an implementation of Noise apart from the phone's:

- `probe`: a probe for `device_id` with its `nonce`, the reply naming `port`, and `other_probe_hex`, a probe for another phone that must get no reply.
- `handshake`: the fixed static and ephemeral private keys of both sides, the `prologue_hex`, the three handshake messages (`messages_hex`, without their length prefix), the certificate carried in message 3 (`payload_3_hex`), the `handshake_hash`, then `transport`: messages `from` the computer or the phone, each with its `plaintext_hex` and `message_hex`. The phone's side must produce message 2 and the phone's transport messages exactly, and decrypt the rest.
- `link`: the phone's `device_id`, `now_ms`, `forget_ms`, `owner_keys` and `partner_keys`, then `cases`, each a `cert_hex`, the `remote_static` key the handshake proved, and `expect`: `ok`, or the code of the first [check](wifi.md#link-certificate) that fails.
