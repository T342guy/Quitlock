---
title: "Invariants"
description: "The rules QuitLock keeps in every release build, such as no monitoring and a way out for the holder of the phone, each with its reason and what enforces it."
---

These rules hold in every mode and in every release build. Only a dev build, made for testing, can be removed at once ([No instant removal in release builds](#no-instant-removal-in-release-builds)). Breaking or weakening an invariant is never a workaround. It is a decision for the project owner, recorded with its date in [Decisions](../dev/decisions.md).

Invariants are cited by name, never by number. The numbers below only give the order on this page, and they change when an invariant is added. In code, cite one as `docs/src/design/invariants.md, "<name>"`, which `scripts/check-docs.sh` checks.

| # | Invariant | In one line |
|---|---|---|
| 1 | [Nothing is enforced until it is armed](#nothing-is-enforced-until-it-is-armed) | Before the holder arms it on the phone, removal is instant |
| 2 | [Always a way out](#always-a-way-out) | Pair a new key, then a signed exit, in every mode |
| 3 | [Cancel always works](#cancel-always-works) | Anyone holding the phone cancels a countdown at once |
| 4 | [The phone stays usable](#the-phone-stays-usable) | What the phone needs to unlock and call is never suspended |
| 5 | [Teardown is complete](#teardown-is-complete) | Everything is undone before device owner is given up |
| 6 | [Released phones stay reachable](#released-phones-stay-reachable) | Later desktop programs can still update and free a released phone |
| 7 | [Loosening waits, tightening is immediate](#loosening-waits-tightening-is-immediate) | Weaker protection waits out the delay |
| 8 | [When unsure, it loosens](#when-unsure-it-loosens) | Only a change known to tighten skips the delay |
| 9 | [Partners need the owner](#partners-need-the-owner) | Partners never loosen alone and never trap the owner |
| 10 | [One way in](#one-way-in) | Every change is a signed bundle, judged the same way however it arrives |
| 11 | [Signatures cover the exact bytes received](#signatures-cover-the-exact-bytes-received) | Nothing is re-encoded before it is verified |
| 12 | [Bound to one phone, numbered, and expiring](#bound-to-one-phone-numbered-and-expiring) | No replay, no reuse on another phone |
| 13 | [No stealth](#no-stealth) | Always visible, always says whether it is armed |
| 14 | [No monitoring](#no-monitoring) | Nothing about browsing or app use is recorded or sent |
| 15 | [No third-party services](#no-third-party-services) | No server, account or relay but one a group runs for itself; peers may connect directly |
| 16 | [No instant removal in release builds](#no-instant-removal-in-release-builds) | That code and the developer tools are dev-build only |
| 17 | [adb is off while armed](#adb-is-off-while-armed) | Except during a debugging window opened on the phone |

## Getting out

The holder of the phone is never trapped: not by QuitLock, not by a partner, not by a bug.

### Nothing is enforced until it is armed

**Before the holder arms it on the phone, QuitLock enforces nothing, and removing it is instant.** Arming is a button on the phone, confirmed by typing `ARM` or with the owner's phone secret, or [the screen lock](authorisation.md#the-screen-lock) in its place. No bundle and no computer can arm a phone.

- **Why:** setting up must be safe to try, and safe to abandon.
- **Enforced by:** `Lifecycle` (NOT_OWNER, UNARMED, ARMED) and the Arm button. No bundle type arms a phone.
- **See:** [Lifecycle](lifecycle.md).

### Always a way out

**The holder of the phone can always get out.** **Pair a new key** exists in every mode, partner mode included, and needs no key and no secret. A key paired that way can always send a signed exit, which waits out the delay. In partner mode, re-pairing, and nothing else, first waits the longer of the delay and 72 hours. Nothing may remove either step.

- **Why:** a tool that can trap its user is a tool nobody should install. Losing a key must cost time, never the phone.
- **Enforced by:** `BundleProcessor.requestRePair`, which asks for no key and no secret (in partner mode it only waits). The re-pair tests in `SessionAndProcessorTest` and `StoredEnrolmentTest`. The Recovery screen offers it even when the main screen cannot open.
- **See:** [Authorisation](authorisation.md#lost-keys-and-forgotten-secrets), [Enforcement](enforcement.md#when-the-app-fails).

### Cancel always works

**Anyone holding the phone can cancel a countdown or a waiting change at once, with no key, no secret and no wait.** It takes one confirmation tap.

- **Why:** a countdown started on impulse must be as easy to stop as it was to start, so that one tap undoes it once the impulse has passed. Cancelling only ever keeps protection as it is, so it needs no proof of who is asking.
- **Enforced by:** `BundleProcessor.cancelPending` and `cancelWaiting`, which take no key or secret. `SessionAndProcessorTest` (`onlyOnePendingActionAndCancelIsInstant`, `aWaitingChangeExpiresAndCanBeCancelled`), and `PendingTest.cancelDropsTheActionAtOnce` on the emulator.
- **See:** [Delays](delays.md).

### The phone stays usable

**Whatever the config says, QuitLock never suspends what the phone needs in order to be unlocked, to make calls and to reach QuitLock.** That covers the core system apps (Settings, the system UI, the phone, telecom and emergency apps, the permission controller and the package installer). It also covers the keyboard, home screen, dialer and SMS app when they are system apps or were installed before arming. If every app in one of those roles would be suspended, the one in use is kept.

- **Why:** a suspended keyboard on a phone with a password lock could never be unlocked again. Undoing that needs QuitLock, which needs the unlocked phone, so only a wipe would end it. The filter may fail closed; the phone itself must not.
- **Enforced by:** `AppRules.kept`, worked out on the phone each time the rules are applied rather than from a fixed list. `AppRulesTest` in `android/core`, and `AppRulesTest.whatThePhoneNeedsIsNeverSuspended` on the emulator.
- **See:** [Enforcement](enforcement.md#app-rules).

### Teardown is complete

**A removal undoes everything QuitLock set before it gives up device owner, and nothing can hold a removal up for good.** Every step is tried, whatever happened to the steps before it. A removal left half-done is finished at the next boot, periodic check or app start. Teardown is safe to run again.

- **Why:** a half-removed QuitLock would leave a locked-down phone with nothing to unlock it.
- **Enforced by:** `Enforcer.teardown`, in a fixed order. `RemovalTest`, `ExitTest` and `InterruptedRemovalTest` on the emulator, and `AppPagesTest` for apps uninstalled since.
- **See:** [Enforcement](enforcement.md#teardown).

### Released phones stay reachable

**Every later version of the desktop programs can connect to a phone running any released version of QuitLock, read its state, and send it an update, a re-pair enrolment and an exit.** A released phone keeps the protocol and formats it shipped with until it is updated, and an update waits out the delay. The first release, 1.0.0-rc1, is the baseline.

- **Why:** [Always a way out](#always-a-way-out) must not depend on keeping an old program. If a newer desktop program could not speak to an older phone, its holder would have no way out but to find the old program.
- **Enforced by:** rule 3 in [Contributing](../dev/contributing.md#rules) and [Compatibility with released phones](../protocol/compatibility.md#compatibility-with-released-phones). Not yet checked mechanically: every released phone so far speaks connection protocol 2, the only one the desktop programs speak (`PROTOCOL_VERSION` in `desktop/core/src/session.rs`). No test keeps a released phone's formats ([Open items](../dev/open-items.md#known-gaps)).
- **See:** [Compatibility with released phones](../protocol/compatibility.md#compatibility-with-released-phones).

## Slow to loosen

### Loosening waits, tightening is immediate

**A change that weakens protection waits out the delay on the phone. A change that only strengthens it applies at once.** The delay starts when the phone accepts the change with every approval it needs, not when the change was made. Each of these counts as loosening:

- a shorter delay, which waits out the old delay;
- adding or removing a key, and removing a partner;
- a partners' rule that asks less of them;
- an exit.

**An app update is not loosening** (owner decision, 2026-12-19, [Decisions](../dev/decisions.md#app-updates-apply-at-once-2026-12-19)): it applies at once with the owner's approval and needs no partner. Only a genuine later release gets in: the phone installs only its own app, signed with the same certificate, at a version no lower than its own ([One way in](#one-way-in)). Phones running 1.0.0-rc1 or earlier still count an update as loosening.

**The move off the old default DNS filter** (owner decision, 2026-12-20, [Decisions](../dev/decisions.md#moving-phones-to-the-new-filters-2026-12-20)): the first start of a version after 1.0.0-rc2 moves a config that uses CleanBrowsing's Family filter to Cloudflare's filter for families, with CleanBrowsing's adult filter as the fallback, at once and without a bundle. It happens once, with an update the owner approved, and touches nothing else.

There is one exception: the [partners' rule](../protocol/verification.md#the-partners-rule) can let a loosening change apply at once when the owner and a set number of partners have all signed it. It is off unless the owner turns it on, it always needs the owner, and changing the rule to ask less of the partners always waits out the delay.

- **Why:** the delay is the whole product. An impulse passes, and a countdown it cannot skip outlasts it. A shorter delay counts as loosening so that the delay cannot be shortened first and everything else loosened quickly after. An update does not wait, so that fixes reach phones while QuitLock is new; the cost is that whoever holds the release key could replace QuitLock at once on their own phone ([Threat model](threat-model.md#supply-chain)).
- **Enforced by:** the tightening classifier (`Config.isTightening`) and the delay engine (`Delay`) in `android/core`; `Verifier` and `Rule` for the partners' rule; the shared vectors in `protocol/vectors/classifier.json` and `protocol/vectors/bundles.json` (`group_*`, `rule_*`).
- **See:** [Delays](delays.md), [Who may do what](../protocol/verification.md#who-may-do-what).

### When unsure, it loosens

**A change counts as tightening only when every difference it makes is on the list of tightening changes. Anything else counts as loosening, including what the phone does not recognise.** A config with a key the phone does not know makes the whole change loosening. Stored state that cannot be read is replaced by the strictest value: a partner is assumed, and the partners' rule asks for all of them.

- **Why:** a change wrongly called tightening would apply at once, which is a way around the delay. A change wrongly called loosening only costs a wait.
- **Enforced by:** `Config.isTightening`, whose branches fall through to loosening, and `protocol/vectors/classifier.json`. For damaged state, `StoredEnrolment` and `StoredEnrolmentTest`.
- **See:** [What counts as tightening](authorisation.md#what-counts-as-tightening), [Damaged state on the phone](authorisation.md#damaged-state-on-the-phone).

### Partners need the owner

**Partners approve changes. They never loosen anything without the owner, and they can never trap the owner.** Partners alone can at most tighten, and only when the owner's rule allows it. A countdown can be cancelled only on the phone itself: a partner who could cancel from afar could stop every exit. Re-pairing always remains, and after its wait a new key replaces every key, partners' keys included.

- **Why:** a partner is there to slow a loosening change down, never to hold the owner in place or loosen protection behind their back.
- **Enforced by:** `Verifier` and `Rule`, which require the owner for every loosening action. The shared vectors `group_*` and `rule_*`, and `SessionAndProcessorTest.partnerRePairWaitsThenKeepsTheKeysUntilTheEnrolment`. No bundle type cancels.
- **See:** [Authorisation](authorisation.md), [The partners' rule](../protocol/verification.md#the-partners-rule).

## Signed changes only

### One way in

**Every change is a signed bundle, judged by one acceptance path however it arrives.** The USB accessory, adb, an imported file and any later transport all feed the same checks. The connection is untrusted and adds no trust. The app never replaces itself except through an accepted `update` bundle: there is no automatic or silent self-update. The one exception is a single move, made once: [the move off the old default DNS filter](#loosening-waits-tightening-is-immediate).

- **Why:** security that depended on the transport would be only as strong as the weakest one. An update path outside bundles would skip the owner's signature and the checks on the APK.
- **Enforced by:** `BundleProcessor.process`, which connections and file import both feed; `SessionAndProcessorTest.fileImportAndSessionAgreeOnEveryVector`. `Updater` is the only code that installs an APK, and only after an accepted update: the same app, signed with the same certificate, at a version no lower than the installed one.
- **See:** [Connecting](connecting.md), [Acceptance](../protocol/verification.md#acceptance).

### Signatures cover the exact bytes received

**A payload is verified as the bytes that arrived. It is never parsed and re-encoded first.** Payloads are canonical JSON, with one encoding for each value, and anything else is rejected.

- **Why:** two encoders that disagree on one byte would make a signature mean something else, so that a bundle could show one thing and do another.
- **Enforced by:** the verifier works on the envelope's payload bytes; the canonical JSON parser; the shared vectors.
- **See:** [Envelope](../protocol/bundles.md#envelope), [Canonical JSON](../protocol/bundles.md#canonical-json).

### Bound to one phone, numbered, and expiring

**Every signed bundle names one device, carries a sequence number and expires.** A bundle for another phone, a replay and an expired bundle are all rejected.

- **Why:** an approval given for one change on one phone must not count again, whether on another phone, a second time, or weeks later when things have changed.
- **Enforced by:** [Acceptance](../protocol/verification.md#acceptance), steps 4 to 6; the shared vectors.
- **See:** [Payload](../protocol/bundles.md#payload).

## Private and visible

### No stealth

**The app is always visible in the launcher, always shows whether it is armed, and always shows a countdown or waiting change.**

- **Why:** QuitLock is a commitment the user makes to themselves, not something done to them. A hidden QuitLock would also suit watching someone else's phone, which it is not for.
- **Enforced by:** the launcher entries and the main screen, which has no way to hide the status or the countdown. The app icon is one of two to choose from, each an entry of its own: exactly one is on, which QuitLock checks and repairs at every start (`AppIcon.kt`), and `scripts/check-invariants.sh` checks the manifest.
- **See:** [Lifecycle](lifecycle.md).

### No monitoring

**QuitLock never monitors the person who uses the phone: not for a computer, not for a partner, not for any other device.**

**Monitoring** is recording, keeping or sending what someone does with their phone: the sites they visit or look up, what they search for or see, which apps they open, when and for how long, their messages and their location.

These are not monitoring:

- **What QuitLock itself did:** its history, and its logs and dumps ([Debugging](../dev/debugging.md)). An app appears in the event log, and in the status a computer reads, only when QuitLock acts on it, for example by suspending it. Logs and dumps never name the user's sites or apps either.
- **How QuitLock is set,** with the sites and apps its holder put on its lists.
- **Which apps are installed.** The phone lists them, by name, to a computer that asks while the phone is unlocked, so that apps can be chosen by name there ([Connecting](connecting.md#what-a-connection-exposes)). It says which apps there are, never which are used. The list is not kept, is in no log, and never goes to a group's server.
- **The phone itself:** its model, its Android version and its condition, such as the battery and free storage. Only [a group's own server](connecting.md#a-groups-own-server) is told those, and only once the holder has joined it.

- **Why:** a tool for something private must not become a record of it.
- **Enforced by:** the app holds no permission for usage statistics or accessibility (the exact permission list in `scripts/check-invariants.sh`); the event log's entry kinds ([Event log](../protocol/event-log.md)).
- **See:** [Event log](../protocol/event-log.md), [Debugging](../dev/debugging.md).

### No third-party services

**QuitLock relies on no server, account, relay or cloud service, its own or anyone else's.** Its parts talk only to each other, directly: the phone, and the computers and other devices of its owner and partners. That is over USB, over a local network, or by a file. A transport that more than the device in hand can reach must identify the device at the other end before it answers anything ([Connecting](connecting.md)).

The exceptions, each for one job:

- **The DNS filter the user chooses**, and the fallback filter if they set one (Cloudflare's filter for families, with CleanBrowsing's adult filter as the fallback, unless they choose otherwise). It is the filter itself. Android's resolver talks to it, not QuitLock's code.
- **The desktop programs' download of a release** from the project's GitHub releases. What arrives goes through the signed update path like any other APK.
- **The desktop programs' check that a DNS filter answers** DNS over TLS, before the phone is told to use it.
- **A dev build's live log stream** to a developer's own computer, which is a peer. Release builds do not contain it.
- **A group's own server**, which the holder of the phone may join from the phone. It is off by default, and QuitLock works fully without it. The server passes on signed changes and shows the group what the phone reports: what a connected computer can read, except which apps are installed; the phone's model, Android version and condition, such as its battery and free storage, and the app log when the holder sends it. It cannot apply, loosen or cancel anything, and the holder can leave at any time, at once ([Connecting](connecting.md#a-groups-own-server)).

A new exception is an owner decision.

The app opens a network connection only to the server of a group the holder joined, from one file, `CircleTransport.kt`. A phone in no group opens none. It accepts connections from the local network in one other file, `WifiListener.kt`, only with [Wi-Fi](connecting.md#wi-fi) turned on and QuitLock open, or left less than 3 minutes ago, and answers only a computer that shows a certificate signed by an enrolled key. On Android 17 and later that needs `ACCESS_LOCAL_NETWORK`, which the user is asked for. It also holds `INTERNET` because the Private DNS call tests the resolver from inside the calling app ([Platform facts](../dev/platform-facts.md), item 12). It holds `ACCESS_NETWORK_STATE` to read whether its network works, which tells it when to use the fallback filter ([Enforcement](enforcement.md#the-fallback-filter)); that opens no connection, and only one file may use it. `scripts/check-invariants.sh` fails on any networking code in the app other than those two files, that reading and the dev-only log stream.

- **Why:** a third party could log what QuitLock does, or go away and take QuitLock with it. A device the user or a partner owns can do neither. With no server there is no account to make, nothing to keep running and nothing to leak. A group's own server is run by people the holder already trusts with their phone's changes, and only for someone who chose it.
- **Enforced by:** `scripts/check-invariants.sh`. It checks the exact permission list, rejects networking code in the app outside `CircleTransport.kt`, which only `Circle.kt` may use, and `WifiListener.kt`, which only `Links.kt` may use and which may accept connections but open none. It also keeps `tracemark-otlp` in the debug build only, and allows cleartext traffic only in the debug manifest. On the computer, `desktop/deny.toml` bans a second HTTP client, a second TLS stack and async runtimes, so the desktop's use of the internet stays in `github.rs` and `dnscheck.rs`. Its use of the local network is in `desktop/core/src/wifi/`, which refuses an address outside one.
- **See:** [Overview](overview.md#no-third-party-services), [Connecting](connecting.md).

## Builds and debugging

### No instant removal in release builds

**Release builds contain no instant-removal code and no developer tools.** That code lives only in the dev build's source set (`src/debug`), and the release build gets stubs with null hooks. A dev build's tester mode only makes it stricter, and a release build never reads it.

- **Why:** a release build that could be removed at once would undo [Loosening waits, tightening is immediate](#loosening-waits-tightening-is-immediate).
- **Enforced by:** `scripts/check-invariants.sh`. The stubs must contain no functions. The dev-only classes, the live log stream among them, must not appear in the main source set or the release APK's dex. The old tester build's code file is never tracked by git, and the developer tools screen is declared in the debug manifest only.
- **See:** [Building](../dev/building.md).

### adb is off while armed

**While armed, adb is on only during a debugging window that the user opened on the phone.** Connecting over the USB accessory leaves adb off. **Allow USB debugging** on the phone opens a window with a hard 5-minute limit. The window is watched for tampering, ended by a self-check and logged. A computer cannot open one.

- **Why:** an adb shell can change things a device owner cannot fully lock ([Platform facts](../dev/platform-facts.md), item 16). A connection over the accessory carries only the connection protocol, where every change still needs a signature.
- **Enforced by:** `DebugWindow` and `Enforcer.keepsAdbOff`. The self-check turns adb off whenever no window is open. `AdbLockTest` and `LinksTest` on the emulator.
- **See:** [The debugging window](connecting.md#the-debugging-window).
