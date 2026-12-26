---
title: "Versions and compatibility"
description: "The versions of each QuitLock format, what phones running a release speak, how each format can grow without breaking them, and what counts as a breaking change."
---

Phones that run a release keep speaking the formats they shipped with until they are updated, and on those up to 1.0.0-rc1 an update waits out the delay like any loosening change. So every later desktop program must still be able to reach them ([Released phones stay reachable](../design/invariants.md#released-phones-stay-reachable)). This page says what they speak, and how each format can grow.

## Versions in use

| Format | Version | Where it is defined |
|---|---|---|
| Bundle | `v` = 1, envelope `QLB1` | [Bundles](bundles.md) |
| Connection protocol | `protocol` = 2 in the hello | [Connection protocol](sessions.md) |
| Config | `schema` = 1 | [Bundles](bundles.md#config), [Config](../design/config.md) |
| Event log | no version field; the kinds of [Event log](event-log.md) | [Event log](event-log.md) |
| Key file | `QLK1` | [Key files](files.md) |
| Partner invite | `quitlock_invite` = 1 | [Key files](files.md#partner-invite-and-reply-files) |
| Wi-Fi link | probe `QLP1`, prologue `QuitLock wifi 1`, certificate `QLL1` with `v` = 1 | [Wi-Fi link](wifi.md) |
| Group server (beta) | `v` = 1, envelope `QLC1` | [Group server](group-server.md) |

## Compatibility with released phones

The first release, 1.0.0-rc1, is the baseline. Phones running it speak connection protocol 2, bundle format 1 and config schema 1, with every bundle type, request, status key and event kind that these pages describe. Before it no phone ran QuitLock, so earlier formats were dropped rather than kept ([Decisions](../dev/decisions.md#made-for-the-first-release-2026-12-15)).

Every later desktop program must be able to:

- connect to such a phone and read its hello and status;
- send it an `update` bundle that brings it up to date;
- send it a re-pair `enrol` and an `exit`.

Phones running 1.0.0-rc1 count an `update` as loosening: while armed it waits out the delay, and in partner mode it needs the partners. Later versions apply it at once with the owner's approval ([Decisions](../dev/decisions.md#app-updates-apply-at-once-2026-12-19)). The desktop programs tell the two apart by the version in the phone's hello (`update_loosens` in `desktop/core/src/update.rs`) and say which applies before anything is signed.

Today the desktop programs speak only protocol 2 and refuse a hello with any other number (`PROTOCOL_VERSION` in `desktop/core/src/session.rs`). The first breaking protocol change must change that refusal, not only bump the number: for example by keeping protocol 2 for the hello, status, an update, a re-pair and an exit.

### A group's own server

What a phone and a [group's own server](group-server.md) say to each other is a beta, and not part of the promise above. It may change in ways that break it, so a group may have to update its server and its phones together. Two things hold even so: a phone and a server that no longer understand each other cost the group its view of the phone and nothing else, and leaving works at once. What the server carries, bundles, the status and the event log, keeps the promise everywhere.

## How each format can grow

These changes need no new version, because a released phone or an older desktop program already handles them:

- **A new key in the hello, the status or a result.** The desktop programs read the keys they know and ignore the rest. Each new key is optional, and the page that defines it says what its absence means, so a newer desktop program can still read an older phone.
- **A new `BYE` reason.** A reader treats a reason it does not know as a plain end of the connection.
- **A new value of an app's suspension `reason`**, in the status and the event log. A reader shows a reason it does not know as it is, and offers no **Allow** for it, as older desktop programs do with `standard_blocklist` and `vpn`.
- **A new `via` in the event log's `bundle` entries.** Desktop programs up to 1.0.0-rc4 show one they do not know, such as `group`, as "from a file".
- **A new event kind, or a new key in an entry's `data`.** The desktop programs show an entry of a kind they do not know as such, without failing, and the hash chain is checked the same way.
- **A new optional config key.** A released phone accepts a config with a key it does not know, but counts every change involving it as loosening ([When unsure, it loosens](../design/invariants.md#when-unsure-it-loosens)). So a new key should have a default that keeps old phones as they are, and writers leave it out while it has that default, as `chrome.safe_sites` and `connect.wifi` do. Where an old phone would get the key from the new defaults, the desktop programs leave it out for that phone by its version, as they do `dns.fallback_host` for 1.0.0-rc1 and rc2 (`Config::for_phone` in `desktop/core/src/config.rs`).
- **A stronger Argon2id setting in a key file.** The parameters are stored in each file, up to the limits a reader accepts ([Key files](files.md)).

These need care, because a released phone ends the connection or refuses the bundle:

- **A new request `op`.** A phone that does not know it ends the connection. A desktop program must send a new op only to a phone that says it has it, in a new hello key, as `apps` does for the requests that list the phone's apps ([The apps](sessions.md#the-apps)).
- **A new bundle type.** A released phone refuses it with `unsupported_type`. A desktop program must send one only to a phone known to understand it, for example by the app version in its hello.
- **A new key in a bundle body.** A body must hold exactly the keys listed for its type, so a released phone refuses it as `malformed`. The config object is the one exception, as above.

## What counts as breaking

A change is breaking, marked with `!` in its commit and a `BREAKING CHANGE:` line ([Commits](../dev/contributing.md#commits)), when a released phone or an older desktop program can no longer read what the other sends:

- a new frame type, a change to the frame layout, or a change to how an existing transport starts a connection (the sync record, the accessory's strings, the socket's name);
- a new connection protocol number;
- a new bundle format version (`v`), a change to the envelope, canonical JSON or what a signature covers;
- a new config `schema`, a key made required, or a change to a key's meaning or values;
- a change to an existing event log line, or to the hash chain;
- a new key file or invite format;
- a change to the Wi-Fi link's probe, reply, port, handshake pattern, prologue or link certificate.

A breaking change updates both sides and the shared vectors in the same change, and keeps a way to reach released phones as above ([Contributing](../dev/contributing.md#rules), rule 3).
