---
title: "Overview"
description: "QuitLock's design in brief: the phone app and the desktop programs, no server, who it defends against, and what is out of scope."
---

QuitLock has two parts and no server.

| Part | Language | Role |
|---|---|---|
| Android app | Kotlin | Device owner. Applies and enforces policy. Shows status and countdowns. |
| Desktop programs: the desktop app (`quitlock-gui`) and the CLI (`quitlock`) | Rust | Set the phone up, keep the keys, and send signed changes to the phone. Both are built on one library, `quitlock-core` (`desktop/`). |

They meet in two places:

- The desktop programs **connect** to the app over USB for each command: over adb when the phone has it on, otherwise over the USB accessory. The phone answers while it is unlocked, with nothing to tap. See [Connecting](connecting.md).
- A **bundle** is one change: a config, an app update, a key, an exit. Every change is a bundle, whether it arrives over USB or as an imported file. It is signed on a computer, approved on the phone with a PIN or password, or both. See [Authorisation](authorisation.md) and, for the format, [Bundles](../protocol/bundles.md).

The user should never have to think about bundles: they plug the phone in, run a command, and the change is sent. Files are a fallback.

## No network

There is no server and no network protocol. Everything goes over the USB cable. The exceptions are on the computer: `quitlock update --github` (and `provision --github`, and the desktop app's setup) downloads a release APK from the project's GitHub releases, and a DNS filter host is checked to answer DNS over TLS before the phone is told to use it. The phone never contacts anything, and a downloaded APK goes through the same signed, delayed update path as any other.

The app holds Android's `INTERNET` permission for a single platform call, explained in [No third-party services](invariants.md#no-third-party-services).

## Who it defends against

The user themselves, acting on impulse, holding both the phone and the computer. QuitLock does not try to be unbreakable. It tries to make every way out slow, visible and deliberate. The [threat model](threat-model.md) goes through every way out.

## Keys and the history

- **Keys** are Ed25519 and live on the computer, in files encrypted with a key derived from a PIN or password (Argon2id, then XChaCha20-Poly1305). The plaintext key never touches disk. Each key also has a **recovery phrase**: its 32-byte seed as 24 BIP-39 words, which rebuild it on any computer. The phone stores public keys only. Format: [Key files](../protocol/files.md).
- The phone keeps an **event log** of every change to QuitLock itself, each entry carrying the hash of the one before. It records nothing about browsing or app use: an app appears only when QuitLock acts on it. The phone keeps the newest 5000 entries. Format: [Event log](../protocol/event-log.md).

## Out of scope for version 1

- On-device image or screen content detection
- A local filtering VPN, or system-wide custom domain lists
- Hardware key attestation of the installed build
- Browsers that do not read Android managed configuration (see [Browsers](../guide/browsers.md)); Chromium-based ones that do are managed
- iOS
- Any network feature, except the computer's release download and DNS filter check
