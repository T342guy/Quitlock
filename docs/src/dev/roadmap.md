---
title: "Roadmap"
description: "What is planned for QuitLock, what is still being decided, and what is not planned, each with a link to the detail."
---

What may come next. The [Changelog](changelog.md) tells what has been done, and [Open items](open-items.md) what is built but not yet checked.

Nothing here is a promise. Plans change, and an item still being decided may not happen at all. Every item keeps the [invariants](../design/invariants.md): one that would need an invariant changed waits for the project owner's decision first. Ideas are welcome through the [feature form](https://github.com/T342guy/Quitlock/issues/new/choose).

## Planned

- **Groups in the desktop app.** A roster for a group whose members each have the same partners, for example two leaders as partners for every member, with change files for the whole group and **Join a group** in setup. The phone side, up to ten partners and the partners' rule, is done ([Made for groups](decisions.md#made-for-groups-2026-12-03)).
- **A group's own server, out of beta.** Before the **Beta** tag goes, it has to work on a real phone, over the internet, with a certificate Android trusts, and while the phone sleeps ([Manual checks](manual-checks.md#a-groups-own-server-added-2026-12-24)). Then its format is fixed, and later versions keep it working like the others ([Versions and compatibility](../protocol/compatibility.md#a-groups-own-server)).
- **Portable keys.** Keys kept on a USB stick in a folder beside the desktop program, so that a partner can approve from any computer. Such a key would be locked by a password, never a PIN, since a stick is easily copied.
- **More browsers verified.** Chromium-based browsers that read Android's managed configuration are candidates until a phone test shows that they follow it ([Browsers](../guide/browsers.md)).
- **More tested phones.** Reports from people who use QuitLock show which phones it works on ([Tested devices](../guide/tested-devices.md), [Compatibility reports wanted](../advisories/compatibility-reports.md)).
- **1.0.0.** The release preview ends, and the first release that is not a candidate comes, once QuitLock has run on enough phones ([Release preview](../advisories/release-preview.md)).

## Being decided

- **A connection for Windows without adb.** On Windows an armed phone needs a debugging window today, since Windows' own driver blocks the USB accessory ([Connecting](../design/connecting.md#transports)). The choices are the USB accessory with a driver that every user would install, or a connection over the local network between the phone and the computer. [No third-party services](../design/invariants.md#no-third-party-services) allows the second, as long as it identifies the computer before it answers. Which one, if either, is the owner's decision.
- **Approving a change made on the phone from far away.** A partner far away can approve a change proposed on the phone itself only through a [group's own server](../design/connecting.md#a-groups-own-server). Whether to make it possible by file too is open ([Decisions](decisions.md#a-partner-far-away-and-a-change-made-on-the-phone-2026-12-17)).
- **Android's backup on a QuitLock phone.** Android turns its backup service off when QuitLock becomes device owner. Whether QuitLock should turn it back on is still open ([Decisions](decisions.md#android-backup-on-a-quitlock-phone-2026-12-18)).
- **The phone's messages in other languages.** The self-check's problems reach the event log as English text. Translating them needs stable codes in the log format, which is a protocol change ([Open items](open-items.md#known-gaps), [Versions and compatibility](../protocol/compatibility.md)).
- **Post-quantum TLS on the computer.** Moving the desktop programs' two connections from ring to aws-lc-rs, after 1.0.0 ([Decisions](decisions.md#ring-or-aws-lc-rs-for-the-desktops-tls-2026-12-07)).

## Not planned

- On-device image or screen content detection.
- A local filtering VPN, or system-wide custom domain lists.
- Hardware key attestation of the installed build.
- Browsers that do not read Android's managed configuration.
- iOS.
- Anything that needs a third-party service: a server, an account, a sync service or a relay. A group's own server is not one, and nothing may need it ([No third-party services](../design/invariants.md#no-third-party-services)).
- Blocking safe mode, which leaves QuitLock's protections in force anyway, or a factory reset ([Decisions](decisions.md#not-blocking-safe-mode-or-a-factory-reset-2026-12-15)).
