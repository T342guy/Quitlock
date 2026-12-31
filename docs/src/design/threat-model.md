---
title: "Threat model"
description: "Who QuitLock defends against, the user acting on impulse, what it protects, how each way around it is handled, and what it does not try to stop."
---

QuitLock is a commitment tool. This document says who it defends against, what it protects, how each way around it is handled, and what it does not try to stop. The rules it is built on are the [invariants](invariants.md). The platform facts it relies on, and how each was checked, are in [Platform facts](../dev/platform-facts.md).

## Who it defends against

**The user, acting on impulse.** They hold the phone and the computer, know every PIN and password they set, have the key file and its passphrase, and have read this document and the source. They are not a skilled attacker with time to spare; they want a quick way out *now*, and will take one if it is quick.

So the goal is not that QuitLock cannot be removed. It is that **every way out is slow, visible and deliberate**: slow enough for the impulse to pass, visible to the user and to a partner if there is one, and needing a decision rather than a reflex. The user can always get out ([Always a way out](invariants.md#always-a-way-out)). It takes hours, and it shows.

Also considered, more briefly:

- **A partner**, who can approve loosening changes but must never be able to trap the user. They cannot block an exit forever: re-pairing (with its 72-hour wait in partner mode) and a new key's signed exit always remain.
- **Someone else holding the phone** (a thief, a curious friend). QuitLock is not anti-theft. It does not lock the phone, and Android's own screen lock is what protects it. What matters here is that such a person cannot approve changes in the user's name. That needs a key file and its passphrase, or that person's phone PIN typed on QuitLock's own screen. If the owner lets [the phone's screen lock](authorisation.md#the-screen-lock) stand in for their PIN, anyone who can unlock the phone can approve as the owner too. That is off until the owner turns it on with their PIN, and the phone says so first.
- **Software on the phone or computer**: keyboard apps, accessibility services, other apps, malware on the computer. See "Secrets" below.

Out of scope: a state-level attacker, physical attacks on the phone's hardware, flashing the phone's firmware, and compromise of Android itself or of the DNS provider.

## What it protects

1. **The filter**: Private DNS set to a filtering resolver and locked; managed settings for Chrome and other supported browsers (no incognito, SafeSearch, the browser's own DNS-over-HTTPS off, site lists, and QuitLock's own list of search engines, web proxies and web archives); app rules that suspend browsers QuitLock cannot configure and apps from untrusted sources.
2. **The locks that keep the filter in place**: the user restrictions applied at arming (VPN, Private DNS, debugging, network reset, new users and profiles, date and time), the uninstall block on QuitLock, and device owner status itself.
3. **The delay**: any loosening change, an exit, a shorter delay or a key change waits out the delay tier on the phone, measured so that changing the clock or rebooting earns nothing.
4. **The record**: a hash-chained event log on the phone of every change to QuitLock, every debugging window and everything that ended one early.

QuitLock never records browsing or app use ([No monitoring](invariants.md#no-monitoring)). There is nothing of that kind to protect or leak.

## Ways out, and how each is handled

| Way out | How it is handled | What is left |
|---|---|---|
| Uninstall, disable, force-stop, clear data | Blocked by Android for a device owner with the uninstall block ([platform facts](../dev/platform-facts.md), item 16) | None found on the emulators |
| Remove device owner over adb | Refused for a release build: "Attempt to remove non-test admin" ([platform facts](../dev/platform-facts.md), item 16, release build on API 36) | None |
| Change Private DNS, add a VPN | Locked by user restrictions; checked by every self-check. Apps with a VPN are suspended unless allowlisted ([Enforcement](enforcement.md#app-rules)) | A VPN app that came with the phone, on Android 10 and 11 ([open items](../dev/open-items.md)) |
| Another browser | Browsers QuitLock cannot configure are suspended unless allowlisted, including ones there before arming; supported browsers are configured ([Browsers](../guide/browsers.md)) | An allowlisted unsupported browser is filtered by DNS only; one with its own VPN or proxy (Opera, Tor) not at all |
| An app that shows web pages without claiming to be a browser | Found if it offers Custom Tabs, contains Firefox's engine, or contains Tor and calls itself a browser | Otherwise not detected: a [known limit](../guide/limits.md) |
| An app with its own DNS over HTTPS, or a whole other system inside (a Linux desktop, a second Android) | The known ones are suspended by name ([the standard blocklist](../guide/app-lists.md#the-standard-blocklist)) | Others are not recognised ([Platform facts](../dev/platform-facts.md), item 46) |
| An app from outside the Play Store or F-Droid | Suspended under the default install policy | Up to about 15 minutes before suspension if QuitLock's process is not running ([platform facts](../dev/platform-facts.md), item 3) |
| A new user, a work profile, Private Space | Blocked by user restrictions | — |
| Safe mode | Not blocked, and not a way out ([Decisions](../dev/decisions.md#not-blocking-safe-mode-or-a-factory-reset-2026-12-15)). Safe mode turns off the apps the user installed until the next restart, but QuitLock's protections are not affected, and QuitLock keeps running normally (seen on a phone by the owner, 2026-12-18; [Manual checks](../dev/manual-checks.md#filtering)) | None found |
| **Factory reset, from Settings or from recovery mode** | **Not blocked.** It wipes the phone, which makes it slow and costly | Stated in [Known limits](../guide/limits.md) and [Leaving](../guide/leaving.md) |
| Change the clock to end a countdown | Within a boot only the monotonic clock counts; across a reboot the wall-clock difference, never less than zero; date and time settings are locked and automatic time forced on; a checkpoint is saved the moment the clock is set, so a jump from spoofed network time earns nothing even across a reboot ([Delays](delays.md#clock-changes)) | A jump made while the phone boots, before its first checkpoint; the clock receiver is not yet seen on a phone |
| Shorten the delay first | Shortening is itself loosening and waits out the old delay ([Loosening waits, tightening is immediate](invariants.md#loosening-waits-tightening-is-immediate)) | — |
| Send a crafted or replayed bundle | Ed25519 over the exact bytes received; device binding, sequence number and expiry ([Signatures cover the exact bytes received](invariants.md#signatures-cover-the-exact-bytes-received), [Bound to one phone, numbered, and expiring](invariants.md#bound-to-one-phone-numbered-and-expiring)); shared test vectors | — |
| Install a modified QuitLock | An update must be signed with the installed app's certificate and by the owner's key, and may not be older than the app on the phone ([One way in](invariants.md#one-way-in)). It applies at once, so only the release certificate keeps a modified QuitLock out | During a debugging window, `adb install -r` may put a newer genuine release in place without the owner's signature. Android still demands the same certificate, so it cannot be a modified one; the history records it as replaced outside QuitLock's own update ([Event log](../protocol/event-log.md)). Not yet tried on a phone |
| Lose or "lose" the key | Re-pairing replaces keys but cannot loosen anything; loosening still waits | — |
| Use a computer the phone is plugged into | Over the USB accessory, the computer gets only the connection protocol, and only while the phone is unlocked. With USB debugging, see the next section | With USB debugging, a window of at most 5 minutes |
| Kill QuitLock's process | A foreground service keeps it alive while it serves a computer or a debugging window is open; jobs, the boot receiver and app open run the self-check otherwise; a window whose process died is ended by a one-off job and, should the shell cancel that, by an alarm ([Connecting](connecting.md)) | Whether a shell can cancel the alarm is not yet checked on a phone |
| Doze, or restricting QuitLock's battery use | QuitLock asks to be left out of battery optimization before arming. Settings cannot restrict a device owner; only adb can, and that is tampering ([platform facts](../dev/platform-facts.md), item 16) | If the user declines the exemption, the self-check says so on every check |
| Another network that blocks DNS over TLS | Fails closed: no name resolution on that network | No internet there ([known limits](../guide/limits.md)) |
| Another device | Not covered | Known limit |

## Connections and the debugging window

An armed phone is reached over the USB accessory ([Connecting](connecting.md)). The computer then reaches only QuitLock's connection protocol: read-only requests and bundles, judged exactly as an imported file. It gets no shell, and adb stays off. Whatever USB host the unlocked phone is plugged into can read status, config, the event log and which apps are installed; that is no more than the phone's own screens show. The names and icons of apps are chosen by the apps themselves, so the computer treats them as untrusted: names are cut to one short line, pictures are limited in size, and the review before sending shows package IDs. A locked phone refuses.

**Allow USB debugging** gives the computer an adb shell for at most five minutes. It exists for computers that cannot use the accessory (Windows, for now). It is the main window an impulse could use, and one tap away, so it is limited by:

- **Who opens it.** Only a tap on the phone opens one, never the computer. While armed, adb is off at every other time ([adb is off while armed](invariants.md#adb-is-off-while-armed)), and the event log records every window.
- **What the shell can do.** Android refuses most of what matters to a shell facing a device owner: changing Private DNS or automatic time, force-stopping, clearing, disabling, suspending, hiding or uninstalling QuitLock, unsuspending what it suspended, new users ([platform facts](../dev/platform-facts.md), item 16, has the full table).
- **The tamper watch.** The shell can still change a few things: set a global proxy, cancel QuitLock's jobs, restrict it in the background, take it off the battery allowlist, install an app, release an app from suspension. The watch looks every second, and at once on any global setting change, install, unsuspension or restriction change. The first change it finds closes the window and turns adb off, and the change is logged. In the release build tested on the API 36 emulator, adb was gone 222 ms after a proxy was set. The closing self-check then undoes what it can.
- **What cannot be undone is reported.** A background restriction and a lost battery exemption cannot be reversed by QuitLock. The self-check reports them on the status screen until they are fixed, and the log shows when they happened.
- **Apps installed over adb** are never trusted and are suspended.
- **The log.** Every window is recorded with how long it was open and why it closed, so a partner can see how often one is opened and whether one ended early.

What is left: a few shell commands were not tried ([platform facts](../dev/platform-facts.md), item 16, "Not checked"), and manufacturer builds add their own. Commands chained in one line can all run before the watch reacts (it reacts in milliseconds, not instantly), so its job is to close the window and record what happened, not to prevent every command. `adb reboot recovery` reaches recovery mode, where a factory reset is possible (see above).

## Wi-Fi

With [Wi-Fi](connecting.md#wi-fi) on, more than the cable can reach the phone, but only while QuitLock is open on it or was in the last 3 minutes. The people to think of are strangers on the same network, someone with a computer that was set up, and the user on impulse.

- **It gives the user no way out.** A connection over Wi-Fi carries the same requests and bundles as a cable, judged the same way. It opens no shell, so on Windows it is a stricter way to reach an armed phone than the debugging window. Turning it on waits out the delay all the same, since it lets more reach the phone.
- **A stranger on the network gets no answers.** Without a certificate signed by an enrolled key they are told `not_linked` and cut off. They can find out that something listens on the port, and see the phone's Wi-Fi key, which tells that phone apart from others but says nothing else. Someone who knows the device ID, which is in every bundle, can also ask the network whether that phone is there with QuitLock open.
- **Someone posing as the phone** needs its Wi-Fi key, which never leaves it. The computer checks that before it sends its certificate or anything else.
- **Listening in or changing the traffic** does not work: it is encrypted with keys made for that connection (Noise XX), and a message that was changed ends it.
- **A computer that was set up can read the phone while QuitLock is open,** without its owner's PIN: the status, the config, the history and which apps are installed. A partner's computer can too. So can whoever copies `wifi.json` from it. That is what a cable gives, from further away. **Forget computers on Wi-Fi** ends it for all of them.
- **Keeping the phone busy.** At most three connections are served at once, a handshake has 10 seconds, and probes are answered at most 20 times a second. Someone on the network could still fill the three places and keep a computer out. A cable is not affected, and nothing the phone enforces depends on Wi-Fi.

## Secrets

| Secret | Where it lives | What protects it |
|---|---|---|
| Key (Ed25519 private key) | A file on the user's computer | Encrypted with a key derived from a password (at least 10 characters) or PIN (at least 8 digits) by Argon2id. A PIN is weak against someone who copies the file, and both desktop programs say so |
| Recovery phrase (24 words) | Wherever the user writes it | Nothing but where it is kept. It *is* the key. The guide says to keep it on paper or in a password manager |
| Phone PIN or password | The key's own PIN or password. Only an Argon2id hash on the phone, in the app's private storage, with the same settings as the key file, sent signed by that key | Set only from the key, never on the phone. Typed on the keyboard in use on the phone, which sees it: a keyboard app made to record typing could learn it, a partner's too. The panel is black in screenshots and recordings, with screen capture blocked phone-wide while it is open; it hides what is typed from accessibility services and autofill, and ignores touches while another app draws over it. Wrong guesses slow down, up to an hour per try, and never wipe. The hash is kept out of cloud backups and transfers to a new phone ([Platform facts](../dev/platform-facts.md), item 25) |
| Release signing key | GitHub Actions secrets of the project, and offline backups on encrypted drives | Kept off developer machines ([Releasing](../dev/releasing.md)). The key in use was made on the development computer, by the owner's choice, and moved off it ([Decisions](../dev/decisions.md#the-release-key-2026-12-17)) |

The phone stores public keys, and each phone secret only as an Argon2id hash. What leaves the computer is a bundle's signatures and, in a `phone_secret` bundle, that hash. No key, PIN, password or recovery phrase ever does.

The phone's screen lock is not QuitLock's secret: Android keeps it, and tells QuitLock only whether it was right. When it [stands in for the owner's phone PIN](authorisation.md#the-screen-lock), removing the screen lock ends that, so a new one set on an unlocked phone approves nothing.

Not covered: someone watching the screen while a phone PIN is typed; an accessibility service's own screenshot ([platform facts](../dev/platform-facts.md), item 18 is still open); malware on the computer that reads the key file while it is unlocked.

## Partners

- A partner approves loosening changes; they never shorten a delay on their own ([Partners need the owner](invariants.md#partners-need-the-owner)). The partners' rule can let the owner and a set number of partners apply a change at once: collusion of the owner with that many partners is by design, so the owner chooses the number. It is off by default, it always needs the owner, and weakening it waits out the delay.
- Partners cannot loosen anything without the owner, and cannot cancel a countdown from afar: only someone holding the phone can, so a partner cannot stop every exit.
- A remote partner cannot see the phone. Until they check it in person once, they cannot be sure the key enrolled as "partner" is theirs: the owner could have enrolled a second key of their own and read out its fingerprint. The [partner guide](../guide/partner.md) says so.
- A partner cannot trap the owner. Re-pairing replaces every key and clears both phone secrets after the longer of the delay tier and 72 hours, and the new key can then request an exit.
- A partner phone PIN is only as private as the moment it is typed.

## A group's own server

A phone whose holder joined [a group's own server](connecting.md#a-groups-own-server) reports to it. Whoever runs the server, or breaks into it, is treated as an attacker:

| What a dishonest server could try | What happens | What is left |
|---|---|---|
| Loosen protection, cancel a countdown, remove QuitLock | It has no key that a phone knows, and no message for any of these. A bundle is checked as if it had come over USB | None found |
| Send a change in a leader's name | The signature must be by that leader's key and verify, or the change is dropped before it is shown. Accepted or not, QuitLock decides who must approve it and how long it waits | It can send an unsigned suggestion. The holder sees what it would do, and it counts as nobody's approval |
| Pass off its own key as a leader's | The phone shows the key's fingerprint and says to check it with the leader, in person or on a call. After the first partner, a new one also needs the present partners, and on an armed phone the delay | A holder who does not check gets a partner they do not know. That partner cannot loosen anything alone, and re-pairing removes them ([Leaving](../guide/leaving.md#armed-and-the-key-is-lost)) |
| Swap an item while the holder types their PIN | Only the exact item that was shown can be accepted | — |
| Bring back an old approval or change | It is for one phone, numbered and expiring, like every bundle. A partner's signature counts only for the very change that is waiting | — |
| Hang, send too much or redirect the phone | Limits on time and size, and no redirect is followed. Protection never waits for it | A little battery and data |
| Keep quiet: hide reports from leaders, or approvals from the phone | The phone shows when it last synced. Everything still works over USB | The group may not notice at once |
| Read what the phone reports | It can: the settings with the sites and apps in them, the whole history with the apps QuitLock acted on, and the phone's model and condition. The phone lists all of it before joining | Someone who joins trusts whoever runs the server with this, not only the leaders. It also sees the phone's internet address |

Never in a report: a site that was visited, which apps are installed, or an app that QuitLock did not act on and the config does not list ([No monitoring](invariants.md#no-monitoring)), a key, a PIN or its hash.

- **On the way,** the messages are protected by HTTPS, with the certificate authorities Android comes with. A phone in a group signs each message with a key made for that group alone, which signs nothing else, so someone who copies a message cannot use it again, and nothing it signed can change a phone.
- **Leaders sign in their browsers,** on pages the server sends. A tampered server could therefore show a leader one change and have them sign another while they use it. The holder still sees what the change really does before accepting it. QuitLock Circle's own pages say how it guards against this, and that it cannot rule it out.
- **The holder could run the server themselves,** or ask a friend to, and be their own leader. That is the same as enrolling a second key of their own as a partner ([Partners](#partners)), and gains nothing on a phone that has partners already.
- **Leaving** a group removes no protection and no partner, so it is no way out.

## Supply chain

- **The app** is signed in CI with a key that exists only as CI secrets and offline backups, in a job that checks out no code and runs no build: Gradle and the build's dependencies never run beside the key. Before the release is drafted, the workflow checks the signed APK against the public certificate hash. The CLI and the desktop app carry that hash and refuse a release APK signed with anything else when setting up a phone.
- **Updates** must be signed like the installed app (Android enforces this) and by the user's own key, and apply at once (owner decision, 2026-12-19; phones running 1.0.0-rc1 or earlier make them wait out the delay). So whoever holds the release key can replace QuitLock at once on any phone whose owner signs the update, their own included: on that phone the delay does not hold against them. Before signing, the CLI and the desktop app check the APK against the phone: the same package, signed for release if the phone has a release build, and not older. `update --github` and the desktop app's download check it against `SHA256SUMS`, which only catches damage; the certificate check is what matters.
- **Anyone can check a release against the source**: `scripts/verify-release.sh` rebuilds the APK and compares every file in it, and rebuilds the Linux CLI and compares its hash. Each release also carries a build provenance attestation (`gh attestation verify`). See [Releasing](../dev/releasing.md).
- **Dependencies** are pinned: by `Cargo.lock`, with its checksums, for the desktop programs, and by exact versions in the Gradle build files for the app. The app's outside runtime libraries are Bouncy Castle (for Ed25519), Tracemark (logging, built by JitPack from its Git tag) and the Kotlin standard library. Gradle checks each against a SHA-256 in `android/gradle/verification-metadata.xml`, so one swapped after it was pinned fails the build ([Building](../dev/building.md#dependencies)). Build tools are trusted without checksums, and a library already malicious when pinned is not defended against.
- **Losing the release key** would leave installed phones unable to update. They would need an exit and a reinstall. The key is backed up offline ([Releasing](../dev/releasing.md)).

## Known limits

[Known limits](../guide/limits.md) is the plain-language list. In short: a factory reset; the debugging window; content inside apps that are not suspended; other devices; the accounts and profiles that setup requires removing; no internet on networks that block DNS over TLS; the remote partner's fingerprint check; phone PINs typed in view of others; recovery phrases kept carelessly.
