---
title: "Testing"
description: "How QuitLock is tested: what is tested where, on an emulator, in CI, reading a failed run, and the desktop app without a phone."
---

From the repository's root; each line can be pasted on its own or all together:

```
(cd desktop && cargo test --workspace)                        # library, CLI, desktop app and shared test vectors
(cd desktop && cargo test --workspace -- --include-ignored)   # also the two tests that use the network (GitHub, a DNS filter)
(cd desktop && cargo deny check)                              # advisories, licences, banned crates
(cd android && ./gradlew :core:test)                          # Kotlin logic; needs only JDK 27
(cd android && ./gradlew :app:assembleDebug :app:assembleRelease)
scripts/check-invariants.sh                                   # permissions, no networking code, no dev code in release
scripts/check-docs.sh                                         # the book builds, its links resolve, every page is listed (after npm ci in docs/)
```

CI runs all of these, except the two network tests, on every push to `main` and `dev` and on pull requests; the desktop tests run on Linux and Windows. On Linux they run a second time with a release certificate hash compiled in, as the release workflow builds and tests the programs: a test that only holds in a development build would otherwise fail first at a release tag. To do the same locally, set `QUITLOCK_RELEASE_CERT_SHA256` to any 64 hex digits.

## What is tested where

- **Kotlin unit tests** (`android/core`): bundle verification against the shared vectors, the tightening classifier, the delay engine with a fake clock, replay and expiry, waiting changes and phone secrets, the event log chain, the connection protocol (including the phone's `BYE`), the USB accessory link over in-memory pipes.
- **The group link's unit tests** (`android/circle`): what a phone does with a dishonest, slow or absent server, leaving in the middle of a sync, the stored state, names, addresses and the messages, those also against the [shared vectors](../protocol/vectors.md#group-server) the server's half makes. The [simulated phone](building.md#the-simulated-phone) (`android/simphone`) runs the same link with QuitLock's real rules under it, and QuitLock Circle's tests drive it against the real server.
- **Rust unit tests** (`desktop`): key files, recovery phrases, bundle creation against the shared vectors, config validation and diff, preflight parsers against captured command output, prompts, the USB accessory sync.
- **Transport parity:** the same vectors give the same result over a connection and by file import.
- **Device tests** (`android/app/src/androidTest`, on an emulator): arming and the self-check, policy drift and re-apply, teardown leaving nothing behind, app rules, updates, connecting and the debugging window (adb off after every kind of close, the time limit, a non-shell peer refused), the tamper watch, the PIN screen, and several partners (a loosening change signed by the owner waits for any one of two partners, and partners alone never loosen without the owner), and a group's own server, with one on the device that misbehaves as each test needs (nothing sent in no group, a server that hangs, drips, redirects or sends too much, nothing changed before the PIN, leaving and removing QuitLock at once).

## On an emulator

An AOSP image without Google services has no accounts, so the dev build can be made device owner directly. Boot one (the project uses AVDs named `quitlock-36` and `quitlock-29`), then:

```
ANDROID_HOME=~/Android/Sdk scripts/emulator-test.sh
```

The script refuses to run against anything that is not an emulator. Emulators have no Chrome and no USB accessory; what they cannot show is in [Manual checks](manual-checks.md). It works as in CI, below: a failed class runs once more, and each try's output, with the logcat, device policy state and a screenshot of a failed one, is kept in `android/build/device-tests/`.

## In CI

The **Device tests** workflow (`.github/workflows/device-tests.yml`) runs the same script on GitHub, on AOSP emulators at API 29 and 36, after each push to `dev` or `main` that touches `android/`, `protocol/` or the scripts it uses, and by hand from the Actions tab (**Run workflow**). It usually takes five to six minutes, and is stopped after 35. It is not a required check yet: emulators on shared runners are slow and sometimes fail for reasons of their own, so read a failure's log before merging over it. Its first run (2026-12-16) found that the emulator gets no reply to `ping` there, so the tests that go offline check the network with a TCP connection to the DNS filter's Private DNS port instead, the connection arming itself needs.

The emulator gets three of the runner's four cores and 4 GB of memory, with the spell checker off. The script waits until it has finished starting, and restarts Android's app processes if they came up with too little memory, which an API 29 emulator does now and then ([Platform facts](platform-facts.md), item 37). Then it makes the app device owner, up to three tries: Android once refused for accounts that were gone on the next run, and the script lists the emulator's users and accounts after a refusal. Then `NetworkReadyTest`: if the emulator cannot reach the DNS filter, the script stops there with one message, rather than failing every network test in turn.

**Everything has a limit:** a test 100 seconds, one try of a class 150, the whole suite 9 minutes. The step around it has 14, so the job itself never runs out of time, which would lose what shows why. After each failed try the script checks that the emulator still answers and still reaches the DNS filter, from the emulator and then from the computer it runs on. If not, it stops at once and says which of the two is at fault.

**An emulator that fails is replaced once** ([Decisions](decisions.md#device-tests-after-an-emulator-fails-2026-12-22)). When the first one does not boot, stops answering, loses the DNS filter or runs out of time, the workflow starts the suite again on a new one, and that result counts. A run that got through every class is a verdict and is not repeated, whatever it says.

**A class that fails runs once more** ([Decisions](decisions.md#made-for-ci-2026-12-16)): passing then counts as a pass, with a **Flaky** warning naming the first failure, and failing twice fails the run. The removal tests are not tried twice, since a second try would start from wherever the first left the phone. Read a flaky warning all the same: an intermittent failure can be a real race in the app.

### Reading a failed run

- **Annotations,** at the top of the run's page, readable by anyone: one for each failed or flaky class, with each failing test and the first line of its error, and one when the emulator stopped answering or would not take device owner. GitHub's API gives them without signing in too (`/repos/<owner>/<repo>/check-runs/<job id>/annotations`), unlike the job log.
- **The job summary:** every class, its result and how long it took.
- **The log:** each class in a group of its own, its output as it came.
- **The artifact** `device-tests-api-<level>`, on a failed job or one with a flaky class, kept 14 days, with a folder for each emulator used (`emulator-1`, `emulator-2`): each failed try's output, logcat, `dumpsys device_policy` and a screenshot (black where a window is marked secure).

### Downloads

Steps that download fail now and then on shared runners, for reasons that have nothing to do with the commit. Gradle keeps a cache for `dev` as well as `main` (the action keeps one only for the default branch unless told otherwise). The first Gradle step of each job, and the advisory database fetch, go through `scripts/retry-on-network-error.sh`: at most three tries, and only when the output names a network problem, so a compile error or a failing test fails at once. Each retry, and a failure, is an annotation with what went wrong (Gradle's own "What went wrong" text, or the output's last lines). cargo-deny comes from its release binary, its checksum pinned in `scripts/install-cargo-deny.sh`. The preview of the next release's notes never fails a run.

## Developer tools

A dev build has Settings, Developer tools: the app's state (enrolment, keys, the config in force, the pending action, the connection and debugging window's inner state), the event log with its chain checked and a filter by kind, and buttons to finish or shorten a countdown, drop the waiting change, end the partner-ready window, clear phone-secret lockouts, and run the self-check, the drift check, policy re-apply and upkeep. They change the dev build's own state directly, so they are for testing flows quickly, not for checking that the rules hold.

## The desktop app without a phone

A debug build of the desktop app can show a made-up phone, so the connected pages can be looked at and screenshotted with nothing plugged in:

```
(cd desktop && cargo run -p quitlock-gui -- --demo armed --page phone --theme light)
```

The states are `unarmed`, `armed`, `counting` (an exit counting down), `partners` (three partners, a change waiting with one of their approvals) and `wifi` (connected over Wi-Fi). `--theme` is `light` or `dark`. While a made-up phone is on show the app never connects, and its connection's news is ignored. The phones are in `desktop/gui/src/demo.rs`, which the desktop app's tests also use. A release build has neither the option nor the phones.
