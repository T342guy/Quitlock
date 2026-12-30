---
title: "Group server"
description: "What a phone and a group's own server say to each other: signed messages from the phone, the server's replies, and the rules the phone keeps."
---

A group may run a [server of its own](../design/connecting.md#a-groups-own-server), QuitLock Circle, which the holder of a phone can join. This page is the format the two speak. The phone's half is `android/circle` and the server's is `desktop/core/src/circle`. [Shared vectors](vectors.md#group-server) keep the two from reading it differently.

> [!NOTE]
> This is a **beta**: the format may change, also in ways that break it, until the feature leaves beta ([Versions and compatibility](compatibility.md#a-groups-own-server)).

The phone always calls. The server never connects to a phone, and nothing here needs push messages. QuitLock's own [bundles](bundles.md) are carried unchanged, and the phone judges them by the same [rules](verification.md) as from anywhere else.

## Signed messages

A phone sends `POST https://<server>/phone` with one message as the body:

| Bytes | What |
|---|---|
| 4 | `QLC1` |
| 32 | The link key: an Ed25519 public key |
| 64 | The signature |
| rest | The payload, [canonical JSON](bundles.md#canonical-json) |

The signature is over `QuitLock circle v1`, a zero byte, and the payload exactly as sent. A message is at most 2 MiB; a request to join, 16 KiB.

**The link key** is made on the phone, a new one for each group it joins. It signs reports only. It is not a QuitLock key, and the prefix differs from the one for bundles, so nothing signed with it can ever change a phone. Its fingerprint is the **join code** that the holder reads to a leader.

The server answers `200` with canonical JSON, at most 2 MiB. The answer is not signed: HTTPS says who it is from, and it holds nothing the phone trusts without checking. Anything that is not a message gets `400`. The phone follows no redirect.

## Requests

```json
{"body":{},"device_id":"<32 hex>","op":"sync","seq":1800000000000,"server":"quitting.group.com","v":1}
```

- **`server`** is the name the phone was given. A message for one server is refused by any other (`wrong_server`).
- **`seq`** rises with every message. The phone uses its clock, or one more than the last number if that is higher, and stores it before sending. The server refuses a number that is not higher than the last one (`stale`), so a copied message is worth nothing.

| `op` | `body` | Answer |
|---|---|---|
| `join` | `alias`, `device` | `asked` |
| `sync` | `overview`, `history`, `waiting`, `answers`, `now` | `synced`, or `asked` until a leader accepts |
| `sign_in_code` | none | `sign_in_code` |
| `send_log` | `lines` | `done` |
| `leave` | none | `done` |

In `sync`:

- **`history`** has the [event log](event-log.md)'s lines from the first one the server lacks, exactly as stored, so the server can check their hash chain. A page at a time: the phone syncs again while there is more, for up to 12 messages or two minutes, and goes on at the next sync.
- **`waiting`** is the envelope of the change waiting for approval on the phone, as hex, or absent.
- **`answers`** say what the holder did with items: `{"code":"delayed","item":"<id>","step":"accepted"}`. `step` is `accepted`, `declined` or `failed`. `code` is the effect, or a [result code](verification.md#acceptance).
- **`now`** is the phone's clock. The server shows how far off it is.

Before a leader accepts, `join` gives the device's `maker`, `model` and `system` without `details`, and a sync only asks whether one has: its overview has the app's version and an empty `device` and `status`, and it has no history and no waiting change. The server keeps nothing of it but the time. Once accepted, the phone sends everything at once, in the same sync.

## The overview

| Field | What |
|---|---|
| `app_version`, `build` | QuitLock's version, and `release` or `dev` |
| `device` | `maker`, `model`, `system`, and `details`: a list of `name` and `value`, such as the security patch, free storage and battery. Never a serial number, an account, the name given to the phone or a list of apps |
| `status` | The [status response](sessions.md#status-response), unchanged |
| `config` | The whole [config](bundles.md#config) in force |
| `last_error` | Why the last sync failed, if it did |

With the history and the waiting change, this is all the server is told, and the app log when the holder sends it. The apps on the phone are never sent, though a computer over USB may [ask for them](sessions.md#the-apps): an app is named here only when QuitLock acted on it or the config lists it. Visited sites are never recorded at all ([No monitoring](../design/invariants.md#no-monitoring)).

## Replies

`{"reply":"<name>","v":1, …}`

| `reply` | Fields |
|---|---|
| `asked` | `group`. A leader has not answered yet |
| `synced` | `group`, `alias`, `leaders`, `items`, `signatures`, `history_from` |
| `sign_in_code` | `alias`, `code`, `expires`. Works once, for an hour, to set a password on the website |
| `done` | none |
| `refused` | `why`: `unknown_phone`, `alias_taken`, `alias_invalid`, `closed`, `too_many`, `stale` or `wrong_server` |

- **`leaders`:** each with `id`, `nickname`, `title`, `role` and `public_key`. The phone reads up to 100.
- **`items`:** what the group sent and the holder has not answered. `kind` is `add_leader` (a `key_add` bundle for that leader's own key, signed by it), `suggestion` (a `config` bundle that names the config it `replaces`, signed or not) or `log_request`. `from` is a leader's `id`, or absent when the holder made it on the website. The phone reads up to 50.
- **`signatures`:** the change waiting on the phone with partners' signatures it lacks, or absent.
- **`unknown_phone`** means declined or removed. The phone ends the link.

A field a version does not know is ignored, and so is an item of a `kind` it does not know: the phone leaves it out and does not answer it. A changed meaning gets a new `v`.

## Names and roles

A person is shown as **Dana · Youth pastor (Leader)**: nickname, title, and the role in brackets whenever the title says anything else. The roles are `admin`, `leader` and `member`.

- A nickname is at most 32 characters, a title or a group's name 40, a note 300. Names need a letter or a digit. The server refuses characters that are invisible or turn text around, and the phone leaves them out of whatever it is sent.
- No two people have nicknames that differ only in case, spaces or lookalike forms (Unicode NFKC).
- After a rename the phone shows "Danielle, formerly Dana".
- Names decide nothing. A phone checks keys, and shows the fingerprint beside the name.

## On the phone

`PhoneLink` keeps these rules, for the app and for the server project's simulated phone alike:

1. **What the server sends waits in an inbox.** It does not reach the acceptance path, and does not take the place of the one change that can wait there, until the holder accepts it with their phone PIN or password.
2. **It is checked before it is shown.** It must be for this phone, not expired, and what it says it is. Every signature on it must be from a leader's key and verify. Anything else is answered as `failed` and never shown. A leader who is a partner already, from an earlier time in the group, is answered as `accepted` without asking.
3. **Partners' signatures are the one exception to 1.** They are added without asking, but only to the change already waiting on the phone, compared byte for byte, and only when each is by a partner of this phone. The holder approved that change themself. At most one such offer is made in a sync.
4. **Accepting changes no rule.** QuitLock then judges the bundle as if it had come over USB: who must approve, and how long it waits.
5. **Leaving works at once,** whether or not the server can be reached, and even while a sync is running. The phone forgets the group first and tells the server afterwards. An answer that arrives late changes nothing. Partners stay partners, since removing one loosens protection.

A server that is wrong, slow or dishonest can therefore hide things from the group and waste a little of the phone's data, and no more ([Threat model](../design/threat-model.md#a-groups-own-server)).

## Becoming a partner

A [`key_add`](bundles.md) bundle must be signed by the key it adds. So a leader's click on **Accept** signs one for that phone in their browser, and the holder approves it on the phone.

- **The first partner** needs only the owner, and applies at once.
- **Each one after that** loosens protection. On an armed phone it needs the present partners and the full delay, one at a time. Before arming there is no delay, so a group should join first and arm second.
