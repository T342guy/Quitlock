---
title: "Testing"
---

From the repository's root; each line can be pasted on its own or all together:

```
(cd desktop && cargo test --workspace)                        # library, CLI, desktop app and shared test vectors
(cd desktop && cargo test --workspace -- --include-ignored)   # also the two tests that use the network (GitHub, a DNS filter)
(cd desktop && cargo deny check)                              # advisories, licences, banned crates
(cd android && ./gradlew :core:test)                          # Kotlin logic; needs only a JDK
(cd android && ./gradlew :app:assembleDebug :app:assembleRelease)
scripts/check-invariants.sh                                   # permissions, no networking code, no dev code in release
scripts/check-docs.sh                                         # the book builds, its links resolve, every page is listed (after npm ci in docs/)
```

CI runs all of these, except the two network tests, on every push to `main` and `dev` and on pull requests; the desktop tests run on Linux and Windows.

## What is tested where

- **Kotlin unit tests** (`android/core`): bundle verification against the shared vectors, the tightening classifier, the delay engine with a fake clock, replay and expiry, waiting changes and phone secrets, the event log chain, the connection protocol (including the phone's `BYE`), the USB accessory link over in-memory pipes.
- **Rust unit tests** (`desktop`): key files, recovery phrases, bundle creation against the shared vectors, config validation and diff, preflight parsers against captured command output, prompts, the USB accessory sync.
- **Transport parity:** the same vectors give the same result over a connection and by file import.
- **Device tests** (`android/app/src/androidTest`, on an emulator): arming and the self-check, policy drift and re-apply, teardown leaving nothing behind, app rules, updates, connecting and the debugging window (adb off after every kind of close, the time limit, a non-shell peer refused), the tamper watch, the PIN screen, and several partners (a loosening change signed by the owner waits for any one of two partners, and partners alone never loosen without the owner).

## On an emulator

An AOSP image without Google services has no accounts, so the dev build can be made device owner directly. Boot one (the project uses AVDs named `quitlock-36` and `quitlock-29`), then:

```
ANDROID_HOME=~/Android/Sdk scripts/emulator-test.sh
```

The script refuses to run against anything that is not an emulator. Emulators have no Chrome and no USB accessory; what they cannot show is in [Manual checks](manual-checks.md).

## In CI

The **Device tests** workflow (`.github/workflows/device-tests.yml`) runs the same script on GitHub, on AOSP emulators at API 29 and 36, after each push to `dev` or `main` that touches `android/`, `protocol/` or the script, and by hand from the Actions tab (**Run workflow**). It allows an hour. It is not a required check yet: emulators on shared runners are slow and sometimes fail for reasons of their own, so read a failure's log before merging over it. Its first run (2026-12-16) found that the emulator gets no reply to `ping` there, so the tests that go offline check the network with a TCP connection to the DNS filter's Private DNS port instead, the connection arming itself needs.

The log names each test class as it starts and shows its output as it comes, so a class that hangs is easy to find; the script cuts one off after 15 minutes and goes on with the rest. If the emulator refuses to make the app device owner, the script lists the emulator's users and accounts, which Android refuses it for.

## Developer tools

A dev build has Settings, Developer tools: the app's state (enrolment, keys, the config in force, the pending action, the connection and debugging window's inner state), the event log with its chain checked and a filter by kind, and buttons to finish or shorten a countdown, drop the waiting change, end the partner-ready window, clear phone-secret lockouts, and run the self-check, the drift check, policy re-apply and upkeep. They change the dev build's own state directly, so they are for testing flows quickly, not for checking that the rules hold.

## The desktop app without a phone

A debug build of the desktop app can show a made-up phone, so the connected pages can be looked at and screenshotted with nothing plugged in:

```
(cd desktop && cargo run -p quitlock-gui -- --demo armed --page phone --theme light)
```

The states are `unarmed`, `armed`, `counting` (an exit counting down) and `partners` (three partners, a change waiting with one of their approvals). `--theme` is `light` or `dark`. While a made-up phone is on show the app never connects, and its connection's news is ignored. The phones are in `desktop/gui/src/demo.rs`, which the desktop app's tests also use. A release build has neither the option nor the phones.
