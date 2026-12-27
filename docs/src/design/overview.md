---
title: "Overview"
description: "QuitLock's design in brief: the phone app and the desktop programs, no third-party services, who it defends against, and the terms these pages use."
---

QuitLock has two parts and no server.

| Part | Language | Role |
|---|---|---|
| Android app | Kotlin | Device owner. Applies and enforces policy. Shows status and countdowns. |
| Desktop programs: the desktop app (`quitlock-gui`) and the CLI (`quitlock`) | Rust | Set the phone up, keep the keys, and send signed changes to the phone. Both are built on one library, `quitlock-core` (`desktop/`). |

They meet in two places (a group may add [a server of its own](connecting.md#a-groups-own-server), which carries bundles between its leaders and a phone that joined it):

- The desktop programs **connect** to the app for each command: over a USB cable, through adb when the phone has it on and the USB accessory otherwise, or over Wi-Fi, if the owner turned that on. The phone answers while it is unlocked, with nothing to tap. See [Connecting](connecting.md).
- A **bundle** is one change: a config, an app update, a key, an exit. Every change is a bundle, whether it arrives over a connection or as an imported file. It is signed on a computer, approved on the phone with a phone secret, or both. See [Authorisation](authorisation.md) and, for the format, [Bundles](../protocol/bundles.md).

The user should never have to think about bundles: they plug the phone in, choose a change, and it is sent. Files are a fallback.

## No third-party services

QuitLock has no server, no account and no cloud service, and relies on no one else's ([No third-party services](invariants.md#no-third-party-services)). Its parts talk to each other directly: over a USB cable, over Wi-Fi within the local network if the owner turned that on ([Wi-Fi](connecting.md#wi-fi)), or by a file. A group can run a server for itself, and the holder of a phone can choose to join it. That is the one exception, and nothing else needs it.

What touches a network today:

- **Wi-Fi between the phone and a computer,** off by default. The phone listens on the local network while QuitLock is open, and answers only a computer that was set up with one of its keys.
- **A group's own server,** only on a phone whose holder joined one. The phone reports to it and collects what the group sent ([Connecting](connecting.md#a-groups-own-server)).
- **The DNS filter.** Android's resolver sends every name lookup on the phone to it. QuitLock only sets the filter and locks it.
- **The release download, on the computer.** The desktop app's setup, `quitlock provision --github`, `quitlock update --github` and the desktop app's **Update from GitHub…** download a release APK from the project's GitHub releases. It then goes through the same signed update path as any other APK.
- **The DNS filter check, on the computer.** A DNS filter host is checked to answer DNS over TLS before the phone is told to use it.

On a phone in no group, the app's own code opens no network connection. It also needs Android's `INTERNET` permission for one platform call, and reads whether its network works, both explained in [No third-party services](invariants.md#no-third-party-services).

## Who it defends against

The user themselves, acting on impulse, holding both the phone and the computer. QuitLock does not try to be unbreakable. It tries to make every way out slow, visible and deliberate. The [threat model](threat-model.md) goes through every way out.

## Keys and the history

- **Keys** are Ed25519 and live on the computer, in files encrypted with a key derived from a PIN or password (Argon2id, then XChaCha20-Poly1305). The plaintext key never touches disk. Each key also has a **recovery phrase**: its 32-byte seed as 24 BIP-39 words, which rebuild it on any computer. The phone stores public keys only. Format: [Key files](../protocol/files.md).
- The phone keeps an **event log** of every change to QuitLock itself, each entry carrying the hash of the one before. It records nothing about browsing or app use: an app appears only when QuitLock acts on it. The phone keeps the newest 5000 entries. Format: [Event log](../protocol/event-log.md).

## Terms

The technical pages use these words with one meaning each. The guide's [Words explained](../guide/glossary.md) gives the plain-language versions.

- **The phone, the app:** the Android phone, and QuitLock on it as device owner.
- **The desktop programs:** the CLI and the desktop app together. "The CLI" or "the desktop app" means just that one.
- **Owner and partner:** the two roles. The owner is the person whose phone it is. A partner is someone they trust, whose approval loosening changes also need. A phone has up to ten partners.
- **Key:** an Ed25519 key in an encrypted file on a computer, with the role of owner or partner. The phone knows only its public half.
- **Phone secret:** the PIN or password of a person's key, stored on the phone as a slow hash so that they can approve on the phone itself. The guide calls it the phone PIN or password. It is separate from the phone's own screen lock, which the owner can let [stand in for it](authorisation.md#the-screen-lock).
- **Solo mode and partner mode:** partner mode while the phone has at least one partner, by key or by phone secret; solo mode otherwise.
- **Lifecycle:** NOT_OWNER (installed), UNARMED (device owner, nothing enforced) and ARMED (enforcing). See [Lifecycle](lifecycle.md).
- **Enrolment:** the `enrol` bundle that gives a phone its device ID, keys and first config.
- **Bundle:** one signed change for one phone. A **draft** is a bundle with no signature, which can only wait on the phone to be approved there.
- **Tightening and loosening:** a change that only makes protection stronger is tightening, and applies at once. Every other change is loosening, and waits out the delay ([What counts as tightening](authorisation.md#what-counts-as-tightening)).
- **Delay:** how long a loosening change waits: the config's delay tier, from 3 to 72 hours ([Delays](delays.md)).
- **Waiting change:** a bundle the phone holds because it still lacks an approval. Its countdown has not started. A phone holds at most one.
- **Countdown:** an approved loosening change waiting out the delay; `pending` on the wire. A phone runs at most one.
- **Exit, teardown and removal:** an exit is the approved request to remove QuitLock. When its countdown ends, teardown undoes every policy and then gives up device owner. Removal is the whole process, which is instant before arming.
- **Re-pair:** **Pair a new key** on the phone. Afterwards the phone accepts one new enrolment, which replaces every key. In partner mode it first waits, as a countdown of its own (`key_replacement`).
- **Event log:** the phone's hash-chained record of changes to QuitLock. The phone's screens call it History.
- **Self-check:** the phone's regular check that every policy is in place, putting back what drifted.
- **Connection and transport:** a connection is one exchange between a desktop program and the app. The transport carries it: the USB accessory or adb ([Connecting](connecting.md)).
- **Debugging window:** up to 5 minutes with adb on, opened on an armed phone with **Allow USB debugging** ([The debugging window](connecting.md#the-debugging-window)).

## What comes next

What is planned, what is still being decided and what is not planned are in the [Roadmap](../dev/roadmap.md).
