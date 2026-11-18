# Progress

One entry per milestone (see `QUITLOCK_SPEC.md` section 15), newest last.

## Milestone 0: scaffold, protocol spec, first vectors

Done:

- Repository layout from section 3: `android/` (Gradle, modules `core` and `app`), `cli/` (Cargo), `protocol/`, `docs/`, CI workflow.
- `protocol/SPEC.md`: bundle envelope, canonical JSON payload, acceptance steps with result codes, authorisation table, session framing.
- `cli`: canonical JSON encoder and strict parser, bundle envelope encode/decode/sign. No commands yet.
- `protocol/vectors/`: 22 vectors covering `enrol`, `config` and `exit`, valid and invalid (bad signature, unknown key, wrong device, stale sequence, expired, and others).
- `android/core`: result codes, and a test that reads the shared vectors.
- `scripts/check-invariants.sh`: fails if any manifest requests INTERNET, if key material is tracked, or if removal code appears outside the debug source set.

Tests:

- `cargo test`, `cargo clippy -D warnings`, `cargo fmt --check`: pass (12 tests).
- `./gradlew :core:test`: passes (2 tests).
- The vectors were also checked once against an independent throwaway verifier (Python, `cryptography` library) written from `protocol/SPEC.md` section 5; all 22 gave the expected result. That script is not in the repository.

Not verified:

- `:app` has not been compiled. This machine has no Android SDK. Gradle resolves the plugins and configures the project, but the first real build will be in CI or after an SDK is installed.
- The CI workflow has not run; nothing has been pushed.

Decisions made in this milestone that the spec did not fix. Each is a default to confirm:

1. **Canonical JSON payloads.** The payload is a restricted JSON with exactly one encoding per value, and the phone rejects anything else. Reason: `inspect` and `partner sign` show a human what a bundle does, and the phone acts on it; two JSON parsers that disagree (duplicate keys, for example) would let a bundle show one thing and do another. Signatures are still verified over the received bytes (invariant 8).
2. **Binary envelope** (`QLB1`, length-prefixed payload, then key ID and signature pairs) rather than a text format.
3. **Every signature must be valid and from a known key.** A bundle with one good and one bad signature is rejected.
4. **`sequence_in_future`:** a bundle whose sequence number is more than 24 hours ahead of the phone's clock is rejected. Since the sequence number is a timestamp, one far-future bundle would otherwise block all later ones.
5. **Enrolment is self-signed:** an `enrol` bundle must be signed by an owner key it lists.
6. **Bundles accepted while UNARMED apply immediately,** following invariant 6.
7. **`key_remove` for an owner key** is not in the section 6 table. It is treated like other loosening actions (owner signature, plus partner in partner mode, delayed), and the last owner key cannot be removed.
8. **A second partner cannot be added** while one is enrolled; remove the first one first.
9. **Default bundle lifetime** is 24 hours from creation.
10. **`android/core` module.** Logic with no Android dependency (verification, classifier, countdown) goes in a plain Kotlin module so it can be tested without an SDK or emulator. The section 3 layout shows only `app/`.
11. **Test keys** are derived from public labels instead of being stored, so no private key file is committed. They are still public; see `protocol/vectors/README.md`.

Open decisions from section 18: all defaults used as stated. The base package ID is the placeholder `org.quitlock.app`.

## Milestone 1: device owner, lifecycle states, DNS lock, dev removal

Done:

- `QuitLockAdminReceiver`, and the three lifecycle states (`NOT_OWNER`, `UNARMED`, `ARMED`) resolved from device owner status plus a persisted armed flag.
- Arming applies the DNS lock: Private DNS set to the filtering host, and `DISALLOW_CONFIG_PRIVATE_DNS`. Arm shows a summary and needs the word ARM typed.
- Self-check on app open: verifies the DNS setting and the lock, re-applies either if it drifted, and shows the result.
- Teardown (the milestone 1 subset of section 5.6): lift the lock, return Private DNS to automatic, clear device owner, then open the system uninstall prompt. Refused while armed. Safe to re-run.
- Dev build: package ID suffix `.dev`, `testOnly`, a visible banner, and instant removal while armed. That code is only in `app/src/debug/`; the release APK contains an interface and a null stub, and `scripts/check-invariants.sh` now inspects a built release APK for it.
- Status screen that refreshes every second, so it follows changes made from the computer.
- `scripts/emulator-test.sh`: installs the dev build on a running emulator, makes it device owner and runs the instrumented tests.

Tests:

- `./gradlew :core:test`: passes (6 tests: lifecycle, host name validation, shared vectors).
- Instrumented, by `scripts/emulator-test.sh`: 8 tests pass on AOSP emulators at API 36 and API 29 (arm, state survives restart of the enforcer, double arm refused, teardown refused while armed, self-check repairs a lifted lock and a changed DNS mode, dev removal leaves nothing behind and teardown re-runs cleanly).
- The same 8 tests also pass with an unaffiliated extra user present (API 36), and with a build that is not `testOnly` (API 36 and API 29).
- By hand on the API 36 emulator: the full screen flow (not owner, unarmed, arm dialog, armed with self-check, remove, uninstall prompt), and that a blocked-category domain stops resolving while an ordinary one still resolves.
- `:app:assembleRelease` builds (unsigned). `scripts/check-invariants.sh` passes against the built APKs.

Not verified:

- Nothing has run on a real phone.
- The CI workflow still has not run. CI does not run the instrumented tests; they need an emulator job, which is not set up.
- The API 37 emulator image could not be used (it does not boot; see `docs/VERIFIED.md`), so the newest tested level is 36 although the app targets 37.

**Spec conflict found, needs a decision.** Section 5.1 says to set Private DNS with `setGlobalPrivateDnsModeSpecifiedHost` and check the result code. That call tests the resolver from inside the app's process, which needs the INTERNET permission that invariant 4 forbids, so it fails every time. The invariant was kept. The app writes the two Private DNS settings through `DevicePolicyManager.setGlobalSetting` and reads them back instead. The cost is that the phone no longer checks that the host really serves DNS over TLS; a wrong host leaves the phone with no name resolution. Planned mitigation: the CLI tests the host from the computer before sending a config (milestone 4). Details in `docs/VERIFIED.md`, item 12. Section 5.1 of the spec should be updated to match once this is agreed.

Other decisions made in this milestone:

1. **Arming in a release build is not possible yet.** The Arm button needs an owner key and a config (section 4), and enrolment arrives in milestone 3. Until then only a dev build can arm, using the default DNS host. This is deliberate: a release build armed with no keys would have no way out before the keyless exit exists (milestone 5).
2. **`REQUEST_DELETE_PACKAGES` permission added.** Without it the system refuses to show the uninstall prompt that section 5.6 asks for. It only lets the app ask; the user confirms.
3. **No UI toolkit dependency.** The screen is built from plain platform views, so the app has no runtime dependencies beyond `:core`. This keeps the APK small and easier to reproduce and audit.
4. **The typed confirmation is case-sensitive** (`ARM`); the field asks the keyboard for capitals.
5. **Chrome is not checked at arm time yet.** That belongs with the Chrome configuration in milestone 4. Note for then: the AOSP emulator images have no Chrome, so device tests will need a way to supply it.

Development machine notes (not part of the product): the emulator must be started with `-gpu host` here, because its software renderer crashes on this machine; and device tests use the `quitlock-36` and `quitlock-29` AVDs.

## Milestone 2: CLI keys and bundles, Kotlin verifier

Done:

- `quitlock key new | list | export | import`. Keys are Ed25519; the private key is stored only in encrypted form (XChaCha20-Poly1305, key from Argon2id, parameters in the file header). `export` and `import` copy the encrypted file. Key files are created owner-only (`0600`) and are never overwritten. Format: `protocol/SPEC.md` section 9.
- `quitlock inspect <bundle>`: says in plain words what a bundle does, who it is for, when it expires and whether each signature checks out. It reads the payload with the same strict rules as the phone and refuses anything the phone would call malformed.
- CLI library: strict payload parsing (acceptance steps 2a to 2e) and signature checking, next to the bundle creation and signing from milestone 0.
- `android/core`: canonical JSON parser, envelope decoder, payload parser, Ed25519 verification (Bouncy Castle), and `Verifier`, the single acceptance path of `protocol/SPEC.md` section 5.
- Shared vectors extended from 22 to 44. Every bundle type now has valid and invalid vectors; new cases cover update, key add and remove, enrolment with a partner, a pending action, partner-mode signature requirements, check ordering, and a malleable signature.

Tests:

- `cargo test`: 32 pass. `cargo clippy -D warnings` and `cargo fmt --check` clean.
- `./gradlew :core:test`: 10 pass, including all 44 vectors through `Verifier`.
- The 44 vectors were again checked against the throwaway Python verifier: all agree. So three independent implementations give the same result for every vector.
- Sanity check that the vector test has teeth: weakening one comparison in `Verifier` (expiry) made it fail; the change was reverted.
- By hand: `key new`, a refused overwrite, `export`, `import`, `list`, and `inspect` on three sample bundles and on a file that is not a bundle.
- `:app:assembleDebug` and `:app:assembleRelease` still build; invariant checks pass.

Not verified:

- Nothing on the phone uses the verifier yet (milestone 3), so it has only run on the JVM.
- The CLI has not been built or run on Windows. CI is set up to do that but has not run.
- The interactive passphrase prompt was not exercised; tests and the manual run used the `QUITLOCK_PASSPHRASE` environment variable.

Left for later milestones, on purpose:

- **The tightening classifier and config validation** (milestone 4). Until then `Verifier` uses a stand-in that calls every config valid and every config change loosening. No vector yet asserts that a tightening change is immediate; that is added with the classifier.
- **Commands that create bundles** (`provision`, `config push`, `update`, `key add`, `exit request`, `partner sign`, `send`) arrive with their milestones. The library code they need exists.
- `inspect` summarises a config but does not yet diff it against the phone's current one or point out unknown settings (milestone 4).

Decisions made in this milestone:

1. **`QUITLOCK_PASSPHRASE`** environment variable replaces the passphrase prompt, for scripts and tests.
2. **Key location:** `QUITLOCK_KEY_DIR` or `--key-dir`; otherwise `~/.config/quitlock/keys` (or `$XDG_CONFIG_HOME`), and `%APPDATA%\quitlock\keys` on Windows.
3. **Key names** are 1 to 32 characters from `a-z 0-9 _ -`.
4. **A partner shares their public key** by reading it from `quitlock key list`. There is no separate export-public command.
5. **Argon2id defaults:** 64 MiB, 3 iterations, 1 lane (about 2 seconds here in a debug build).
6. **Protocol text change:** the requirement to reject small-order keys was dropped from `protocol/SPEC.md` section 2; rejecting unreduced S stays and has a vector. Reason: the two libraries do not promise identical behaviour on small-order points, and such a key can only be enrolled by the person it would fool.

## Milestone 3: sessions and file import

Done:

- **Phone:** Connect to PC opens a session: the app listens on a local socket, shows the time left and a Disconnect button, and closes the session when the CLI finishes, the connection drops, Disconnect is tapped or five minutes pass. Only a connection from the adb shell user is served.
- **adb control:** in a build that manages adb (release), arming turns adb off and applies `DISALLOW_DEBUGGING_FEATURES`; a session turns adb on for its duration only; closing reverses that and runs the self-check. The self-check also turns adb off if it finds it on with no session open, which covers the app being killed mid-session. A dev build leaves adb on, as section 13 says.
- **One acceptance path** (`BundleProcessor` in `android/core`): a session and Import bundle from file both hand it the bytes they received. Enrolment is applied and stored (device ID, owner keys, optional partner key, config, sequence number). Once enrolled, a release build can be armed.
- **CLI:** `quitlock status`, `quitlock send <bundle>`, and `quitlock enrol --key <name> [--partner <hex>] [--to-file <path>]`. When no session is open the CLI prints one instruction and waits. adb is found on `PATH` or given with `--adb`.
- Teardown now also lifts the debugging restriction and forgets the enrolment.

Tests:

- `cargo test`: 38 pass (adds the adb output parser, the session client against a canned phone, and the default config matching the shared vectors). clippy and fmt clean.
- `./gradlew :core:test`: 15 pass. New: every shared vector gives the same result code through a session as through file import (transport parity); enrolment is stored once and cannot be replayed; the session server ends on unknown frames, oversized or truncated frames, unknown or non-canonical requests.
- Instrumented, on API 36 and API 29 emulators (`scripts/emulator-test.sh`, 13 tests): the earlier arm and removal tests; a session opens, closes, reopens; the time limit ends it; a peer that is not adb gets no hello and does not end the session; nothing listens once it is closed; and `AdbLockTest`, which checks adb is off once armed, on during a session, off after the time limit and after Disconnect, and that the self-check turns adb off when it was left on.
- By hand on the API 36 emulator, with the real CLI over adb: `status`; `enrol` started before Connect was tapped (it waited, then went through); a second `enrol` refused; an enrolment for another device ID refused with `wrong_device`; `enrol --to-file`, the file pushed to Downloads and imported through the system file picker.

Not verified:

- No real phone. In particular: whether a PC's adb authorisation survives adb being switched off and on (assumption 14; the emulator has no adb authorisation), and whether developer options need enabling once.
- The CLI against the API 29 emulator (the session socket and peer check were tested there, the CLI end to end was not).
- A release build has not been installed anywhere: it is unsigned. The adb on/off behaviour was tested by running the same code in the dev build with adb management forced on.
- Windows, and CI, as before.

Known gaps, by design of the milestone order:

1. **Only `enrol` is applied.** Config, update, key and exit bundles pass verification and are then refused with `not_implemented`, without consuming their sequence number. They are applied in milestones 4, 5, 8 and 9.
2. **Sessions are not logged yet** and there is no tamper watch during a session (proxy changes, package installs). Both are milestone 9. Invariant 13 is therefore only partly met so far: the time limit and closing self-check exist, the log does not.
3. **The self-check runs on app open and at session end only.** Boot and periodic runs come with the hardening in milestone 9. Until then, if the app is killed mid-session in an armed release build, adb stays on until the app is next opened.
4. **The app is not kept alive during a session** by a foreground service. If Android kills it, the session ends and gap 3 applies.

Decisions made in this milestone:

1. **`quitlock enrol` is its own command.** The spec lists enrolment only as a step of `provision` (milestone 7), which will call the same code. It uses the default config; choosing a config file comes with `quitlock config` in milestone 4.
2. **The hello reports `not_owner`** as a third state, so the CLI can talk to an app that is installed but not yet device owner. The spec lists two states.
3. **A session ends when its one connection ends,** so each CLI command needs its own tap on Connect to PC. Keeping a session open across several commands would be more convenient and is easy to change; it also keeps adb on longer.
4. **A dev build accepts a root peer** as well as the shell user, for emulator images whose adbd runs as root.
5. **Teardown leaves adb switched as it found it** and only lifts the restriction.
6. **`not_implemented` result code** during development; see `protocol/SPEC.md` section 8.4.

## Decision after milestone 3: DNS lock and the INTERNET permission (2026-11-14)

The conflict reported under milestone 1 was put to the project owner, who chose to allow the INTERNET permission for the one platform call that needs it. Changes made:

- `QUITLOCK_SPEC.md`: invariant 4, the matching line in section 0, and section 5.1 were amended. The amendment is marked with its date.
- The app declares `INTERNET` and arms through `setGlobalPrivateDnsModeSpecifiedHost`, checking the result code, as section 5.1 says. Arming now needs the phone to be online and refuses a host that does not work.
- The direct settings write from milestone 1 is kept only as a fallback: for the self-check, so a drifted setting is restored even offline, and for teardown, so extra users cannot block removal.
- `scripts/check-invariants.sh` no longer fails on `INTERNET`. In its place: the permissions in every manifest, source and merged, must be exactly `INTERNET` and `REQUEST_DELETE_PACKAGES`; and no networking code may appear in `android/app` or `android/core` (the session's `LocalSocket` is the only socket). Both checks were tried against a planted violation and failed as they should.
- Two device tests added: arming is refused offline and leaves nothing applied; the self-check restores the filter offline.

Tests after the change: 15 instrumented tests pass on the API 36 and API 29 emulators; `./gradlew :core:test` (15) and `cargo test` (38) pass; invariant checks pass against built debug and release APKs.

What this costs, stated plainly: "no monitoring" used to be visible in the manifest alone. It now rests on the source containing no networking code, which the build checks by pattern and a reader can confirm, but which is a weaker guarantee than the absence of the permission.

## Milestone 4: config, restrictions, Chrome configuration, teardown

Done:

- **Config rules** in `android/core`: the config model, validation, and the tightening classifier (`Config.isTightening`), now used by the verifier in place of the stand-in. The CLI has its own copy for previews.
- **Arming applies the whole of section 5.2**: the listed user restrictions, the uninstall block on QuitLock, and automatic time. `DISALLOW_INSTALL_UNKNOWN_SOURCES` and `DISALLOW_USB_FILE_TRANSFER` are not set, as specified.
- **Chrome** (section 5.3): managed configuration for incognito, SafeSearch, Chrome's own DNS-over-HTTPS (always off) and the two URL lists. A release build refuses to arm without Chrome.
- **Config bundles are applied** when the phone is not armed, or when armed and every change tightens. Chrome's configuration follows at once. If a new config cannot be enforced, the old one is put back.
- **Self-check** (section 5.5) now covers every policy above, re-applies whatever drifted, clears a global HTTP proxy, and reports each problem.
- **Teardown** follows section 5.6: Chrome's configuration, Private DNS, every restriction, the uninstall block, then device owner.
- **CLI:** `quitlock config init | validate | pull | push`. `push` fetches the phone's config, lists each difference marked as tightening or loosening, says whether the change is immediate or delayed and for how long, then signs and sends. `inspect` warns about an invalid config or unknown settings.
- The status screen shows mode, delay tier and DNS host; the Arm dialog lists what will be enforced and the delay.

Tests:

- **Classifier:** 43 change cases and 41 validity cases in `protocol/vectors/classifier.json`, each with a hand-stated answer. The Kotlin classifier and the CLI's copy, written separately, both agree with all of them. Kotlin also checks that every tightening case reversed is loosening, and that an unreadable config on either side is never tightening.
- Bundle vectors: 48. New: a tightening config is immediate; an invalid config is refused (`invalid_config`), also inside an enrolment; an unknown setting makes a change delayed.
- `./gradlew :core:test`: 22 pass. `cargo test`: 45 pass; clippy and fmt clean.
- Instrumented, API 36 and API 29 emulators: 23 pass. New in `PolicyTest`: nothing is applied before arming; arming applies every restriction, the uninstall block, automatic time and the Chrome values; the enrolled config is the one used; the self-check restores each restriction one by one, the uninstall block, Chrome's configuration and clears a proxy; a config change while armed reaches Chrome; removal leaves no restriction behind.
- By hand on the API 36 emulator with the real CLI: enrol, `config pull`, a tightening push while unarmed, an identical push (nothing sent), arm, a tightening push while armed (applied), a loosening push while armed (correctly described as delayed by 72 hours, then refused with `not_implemented`).

Not verified:

- **Chrome obeying its configuration.** No Chrome on the test images. Only the stored values were checked.
- **`DISALLOW_CONFIG_VPN` against a real VPN app**, including the API 29/30 case of a VPN already connected when arming (see `docs/VERIFIED.md`, item 7).
- Real phones, Windows, CI, a signed release build: as before.
- The throwaway Python verifier does not model config validity or the classifier, so the four new bundle vectors that depend on them are checked by the Kotlin verifier only.

Known gaps, by milestone order:

1. **Loosening changes while armed are refused with `not_implemented`.** They need the delay engine (milestone 5). Until then an armed phone can only be tightened.
2. **App rules** (install policy, lists, browser detection) are stored and classified but not enforced until milestone 6.
3. **A DNS host change** can only arrive as a delayed change, so applying one is also milestone 5.

Decisions made in this milestone:

1. **A dev build arms without Chrome.** The test images have none. It still stores Chrome's configuration. A release build refuses, as section 18 says.
2. **An unknown key in a config file is an error** in the CLI (most likely a typo), although on the wire it is valid and merely loosening.
3. **Value rules for config fields** (host names, package names, list sizes) are written into `protocol/SPEC.md` section 4.2. The spec did not give them.
4. **`ForceYouTubeRestrict` is not set.** Section 16 mentions it, section 5.3 and the config do not.
5. **`config push` signs with your only key by default**; with several, `--key` is required.
6. **No resolver test in the CLI.** Planned earlier as a stand-in for the phone's check; unnecessary now that arming uses the documented call.
7. **Teardown leaves automatic time and adb as they are** and lifts only the locks on them.

Correction to an earlier commit: the rewrite of item 12 in `docs/VERIFIED.md` (commit 64a5e8d) accidentally deleted the findings for items 7, 9 and 10. They were restored unchanged in this milestone's docs commit.

## Milestone 5: delay engine, pending actions, keyless exit and key replacement

Done:

- **Delay engine** (`android/core`, `DelayEngine`): one pending loosening action at a time, with a countdown that follows the clock rules of section 7. Within one boot only the monotonic clock earns progress; across a reboot the wall-clock difference is credited, never less than zero. A pending action keeps the delay it started with when the tier later changes.
- **Loosening bundles while armed** now start a countdown instead of being refused: config changes, adding an owner key, removing a key, and the signed exit. When the delay has passed the action is applied.
- **Keyless exit and keyless key replacement**, started on the phone, in every mode. Delay: the config tier in solo mode, the longer of the tier and 72 hours in partner mode. After a completed key replacement the phone keeps enforcing, forgets all keys and accepts one enrolment.
- **Cancel** on the phone, instant, no key.
- **Phone screen:** the pending action with a live countdown and a cancel button; Request exit; Request key replacement. Both keyless buttons are disabled while something is pending.
- **After a reboot** a receiver credits the time spent off, applies anything that came due and runs the self-check, before the first unlock.
- Key bundles (`key_add`, `key_remove`) are applied. A delayed DNS host change is applied when it completes, even offline (it is then set without the resolver test, which fails closed).
- **CLI:** `status` shows the pending action and when it takes effect; `enrol` works on a phone waiting for re-enrolment after a key replacement.

Tests:

- `./gradlew :core:test`: 42 pass. New in `DelayTest` (fake clock): counting down within a boot; a wall-clock jump forward earns nothing, also not after a following reboot; a jump back loses and gains nothing; time powered off is credited; a wall clock that went backwards across a reboot credits zero; a restarted monotonic clock is treated as a reboot even with an unchanged boot counter; time before the last checkpoint is not lost; one action at a time; a due action stays until completed. New processor tests: a loosening config waits exactly its delay, then applies; cancel; the signed exit; keyless delays per tier and mode; key replacement then exactly one enrolment; key bundles; a tier change does not move a running deadline; every shared vector's immediate/delayed expectation.
- `cargo test`: 45 pass; clippy and fmt clean.
- Instrumented, API 36 and API 29 emulators: 30 pass. New: a pending action survives a restart of the app's core; cancel; key replacement keeps protection on; a delayed DNS change moves Private DNS when it completes, also offline; and `ExitTest`, the keyless exit from a phone with no keys at all, which removes nothing one millisecond early and everything on time.
- By hand on the API 36 emulator with the real CLI: a loosening push (shortening the delay) was accepted as delayed by 24 hours and shown on the phone; `status` reported it; a second loosening push was refused with `pending_action_exists`; **the emulator was rebooted with the countdown running** and came back armed, self-check clean, countdown intact; cancel and Request exit through the screen.

Not verified:

- A countdown running to its end in real time (the shortest tier is 3 hours). Completion was tested only with a test clock.
- The reboot test covered a short reboot; that hours spent powered off are credited was tested with the fake clock only.
- Real phones, Windows, CI, a signed release build: as before.

Known gaps:

1. **The countdown is only brought up to date when something looks:** while the screen is showing, at boot, and when a session ends. There is no periodic background job yet (milestone 9), so an action that comes due while the app is closed is applied the next time the app is opened or the phone boots.
2. **`update` bundles** are still refused with `not_implemented` (milestone 9).
3. **Partner-mode commands** (`exit request`, `partner sign`, `key add`, `key remove`) are milestone 8. The phone side of those bundles works and is tested with the shared vectors.
4. Nothing of this is in an event log yet (milestone 9).

Decisions made in this milestone:

1. **The wall-clock credit across a reboot counts from the last checkpoint.** A checkpoint is saved whenever the countdown is looked at. So a wall-clock jump is only ever credited if the phone loses power after the jump and before anything looks at the countdown, and changing the clock is itself locked while armed.
2. **The enrolment that follows a key replacement replaces the config as well** and takes effect at once, since an enrolment carries a config. The keyless delay has been waited by then. Worth a second look: it means key replacement can also loosen the config.
3. **Cancel asks for confirmation** (one extra tap), although the spec calls it instant. It needs no key and no delay.
4. **A tightening change is still accepted while something is pending;** only a second loosening action is refused.
5. **A delayed action that cannot be fully enforced when it completes** (for example a new DNS host that cannot be tested) is applied anyway in the fail-closed way, and the self-check reports whatever is wrong.
6. **`RECEIVE_BOOT_COMPLETED` permission added,** for the boot receiver. The permission allowlist in `scripts/check-invariants.sh` was extended to match.

## Between milestones 5 and 6: build script and app updates (2026-11-15)

Asked for by the project owner after milestone 5 was merged: a build script, and a way for the CLI to update the app from GitHub. Updates were milestone 9 work; the update path is now done, the rest of milestone 9 is not.

Done:

- `scripts/build.sh [cli|apk|all] [--release] [--version-code N] [--version-name X] [--target TRIPLE]` builds into `dist/` with a `SHA256SUMS`. A `--release` APK is left unsigned, since the release key exists only in CI. The APK version can now be set with the Gradle properties `quitlock.versionCode` and `quitlock.versionName`.
- The phone applies `update` bundles (protocol section 4.3, new acceptance step 10): checks the APK's size and hash, then that it is the same app with the same signer and not an older version; keeps it through the delay; installs it silently as device owner when the delay ends (at once when not armed). The install waits for the session to close so the CLI gets its result first. A cancelled update's APK is deleted. A failed install is shown on the status screen.
- New result codes `apk_mismatch` and `apk_rejected`. The development-only `not_implemented` is gone: every bundle type is now applied.
- `quitlock update <apk>` and `quitlock update --github [--tag T] [--repo owner/name]`. The CLI shows the APK's size, hash and signer certificate (read from the APK Signing Block, `cli/src/apk.rs`, checked against `apksigner` output on two fixtures), and compares the signer with the release certificate when the CLI was built with one (`QUITLOCK_RELEASE_CERT_SHA256` at build time).
- `--github` uses the GitHub API (`cli/src/github.rs`, `ureq` with rustls). It expects a release with exactly one `quitlock-<version>.apk` and a `SHA256SUMS`, checks the download against `SHA256SUMS`, then continues as for a file. A token in `GH_TOKEN` or `GITHUB_TOKEN` is used if set (needed while the repository is private) and is sent only to api.github.com, not to the download host GitHub redirects to.
- `QUITLOCK_SPEC.md` sections 1, 11 and 17 amended for the download; it is the only network code in the project, it is in the CLI, and the phone stays offline.

Tests: 52 Rust tests (plus one that talks to GitHub, run with `--ignored`), 46 Kotlin unit tests (four new for updates), device tests now 33 per image with `UpdateTest`, all passing on API 36 and API 29. By hand on both images, see `docs/VERIFIED.md` item 6.

Decisions to review:

1. **The GitHub download trusts nothing it fetches.** `SHA256SUMS` comes from the same release, so it only catches a damaged download. What protects the phone is the signer check (in the CLI against the compiled-in release certificate, and on the phone against the installed app), the owner's signature on the bundle, and the delay. Someone who controls the GitHub release but not the release key cannot get an APK installed.
2. **The default repository is compiled in** (`T342guy/Quitlock`, overridable with `QUITLOCK_GITHUB_REPO` at build time or `--repo`).
3. **A failed install drops the update.** The pending action is cleared before installing, because a successful install restarts the app and must not repeat. The owner sends the update again.
4. **`update` still needs a session to learn the device ID**, as `config push` does, even with `--to-file`.
5. **Partner mode:** an update while armed needs the partner's signature, and that flow is milestone 8. Until then the CLI refuses an armed partner-mode update.

Not done: the release workflow that publishes `quitlock-<version>.apk` and `SHA256SUMS` (milestone 10), so `--github` has nothing to fetch yet and was tested only against parsed sample responses, not against GitHub.

## Milestone 6: app rules (2026-11-15)

Done:

- **App rules** (spec section 5.4). The decisions are a pure function in `android/core` (`AppRules`); the device side is `AppGuard` in the app.
  - Apps installed at arm are the baseline and are affected only by the blocklist.
  - An app that appears later is looked at once, when first seen, and what was found is kept: its installer, whether it may have come through adb, and whether it is a browser. Whether it is suspended is worked out from those facts and the config in force, so a config change takes effect on apps already installed, in both directions, and an update to an app is not re-checked.
  - Order: `blocklist`; then browsers (exempt only Chrome and `browser_allowlist`), whatever the install policy; then `allowlist`; then the install policy (`open`, `trusted_installers`, `approval_required`).
  - Apps installed through adb are never trusted: on API 30 and later the system records the shell as the initiating package; on API 29, where adb can claim any installer, any app first installed while a session was open counts as installed through adb.
- **Enforcement:** suspended with `setPackagesSuspended`. An app that was unsuspended behind QuitLock's back is suspended again and reported by the self-check. Packages the system refuses to suspend are reported by the self-check (and so in `status`). The status screen lists suspended apps with the reason, so the owner knows what to put in the config.
- **When it runs:** at arm, on every config change, in every self-check, and on new installs, through a runtime receiver for package broadcasts and a periodic background job every 15 minutes. The job also brings countdowns up to date, so milestone 5's known gap 1 is closed: an action that comes due while the app is closed is applied within about 15 minutes.
- **Teardown** unsuspends everything QuitLock suspended, first.
- Three code-free test apps (`android/testapps`): a browser, a plain app with a launcher icon, and one with no icon.

Tests:

- `./gradlew :core:test`: 54 pass. New `AppRulesTest`: baseline apps touched only by the blocklist; the blocklist beats every exemption; QuitLock never suspended; each install policy; anything that may have come through adb never trusted; browsers need `browser_allowlist` under every policy (`allowlist` is not enough); session windows with slack and with a still-open session; a tightening change never suspends fewer apps.
- `cargo test`: 52 pass (plus one `--ignored` network test); unchanged in this milestone.
- Instrumented, API 36 and API 29 emulators: 42 pass. New `AppRulesTest` (9): every installed app is visible and adb installs are reported as from the shell; baseline apps left alone, new ones judged; config changes both ways; an unsuspended app is suspended again; a reinstalled baseline app is new; an app disabled at arm is judged when enabled; a new install is caught by the watcher alone within 15 seconds; an install during a session with a faked Play Store installer is not trusted; teardown unsuspends. `RemovalTest` now also checks that removal unsuspends.
- Platform findings: `docs/VERIFIED.md` items 3, 4 and 5.

Not verified:

- Play Store and F-Droid installs (the test images have neither), F-Droid's privileged extension and other stores. Their package names come from documentation.
- Chrome as the exempt browser (no Chrome on the test images; the exemption is by package name and covered by unit tests).
- How late the periodic job runs under Doze on a real phone.
- Real phones, as before.

Known gaps:

1. **Approving an app means a config push**, with the delay, since adding to `allowlist` is loosening. There is no command that lists the phone's suspended apps from the CLI yet; they are shown on the phone's status screen.
2. Nothing of this is in an event log yet (milestone 9). Refused suspensions are shown in the self-check but not logged.

Decisions to review:

1. **`QUERY_ALL_PACKAGES` added.** Without it the app cannot see newly installed apps on API 30 and later, device owner or not (`docs/VERIFIED.md` item 4). The permission allowlist in `scripts/check-invariants.sh` was extended. It would matter only for a Play listing, which QuitLock does not have.
2. **`allowlist` does not exempt a browser;** only `browser_allowlist` does. The spec lists them separately and says browser detection runs regardless of install policy; `allowlist` is read as approval for the install policy.
3. **Browsers installed before arming are left alone**, following the spec's "any newly installed app". The README tells the user to uninstall or blocklist them before arming.
4. **Apps disabled at arm are "dormant":** enabling one later makes it count as newly installed, so a preinstalled but disabled browser cannot simply be switched back on.
5. **Facts are kept, the verdict is recomputed.** Removing a browser from `browser_allowlist` later suspends it again; adding an app to `allowlist` releases it.
6. **The session window rule** applies on all API levels, not only 29: any app first installed during a session, plus two seconds either side, is untrusted. A legitimate Play install that happens to finish during a five-minute session is suspended; adding it to `allowlist` fixes that.
7. **An app installed while QuitLock's process is dead may run for up to about 15 minutes**, the shortest period of a periodic job. The process is normally alive (the runtime receiver lives as long as it does), but Android may kill it.

## Between milestones 6 and 7: the owner's requests (2026-11-15)

Asked for by the project owner after milestone 6: drop the keyless exit in favour of pairing a new key with no wait, keep the signed exit from the CLI, make a Play install during a session not count as untrusted, add a history of changes the CLI can fetch, and make the app and the CLI look better.

Done:

- **"Pair a new key" replaces the keyless exit and keyless key replacement** (invariant 2 and spec section 6 amended, dated 2026-11-15, at the owner's request).
  - Solo mode: tapping it on the phone takes effect at once. The phone stays armed, keeps its config, and the old keys stay valid until the new enrolment arrives (so tapping it by mistake costs nothing). `quitlock enrol --key <new>` then replaces every key, and the CLI pulls the phone's config to send with it.
  - Partner mode: the re-pair waits the longer of the tier and 72 hours, as the keyless replacement did, so the owner cannot drop the partner on the spot.
  - While armed, a re-pair enrolment may only keep or tighten the config (new result path: `not_permitted`), so a new key cannot skip the delay. Shared vectors `enrol_after_re_pair_*`.
- **The signed exit works in solo mode:** `quitlock exit request` signs an exit with the owner key; while armed it waits out the delay and can be cancelled on the phone. In partner mode it needs both signatures (milestone 8).
- **Session window only on API 29** (milestone 6 decision 6 changed). On API 30 and later the system records the shell as the initiating installer whatever adb claims, so an install from the Play Store during a session is now trusted there. On API 29 adb can claim any installer, so the window stays. `docs/VERIFIED.md` item 5.
- **Event log** (brought forward from milestone 9; protocol section 8.5). An append-only, hash-chained log on the phone: sessions, every bundle with its result, countdowns started, cancelled and finished, configs put into force, keys enrolled, re-pairs, arming, removal, updates, self-check problems when they change, and apps suspended or released by the app rules. Entries caused by a bundle come after its entry. The newest 5000 are kept. The phone shows the latest eight; `quitlock log pull` fetches it in pages over the session, describes each entry (a config entry with what changed from the one before) and checks the chain; `log verify` checks a saved copy.
- **The app restyled:** cards, a coloured status pill, a progress bar under the countdown, a dark theme, an adaptive launcher icon, no action bar, and margins kept clear of the system bars where API 35 and later draw the app under them. Still platform views only.
- **The CLI restyled:** colour on terminals (honouring `NO_COLOR` and `CLICOLOR_FORCE`), aligned fields, and **`quitlock dash`** (ratatui): an interactive, read-only view with tabs for the overview (countdown as a gauge), the history and the config, refreshed every five seconds and reconnecting by itself.
- `scripts/check-invariants.sh` now also catches a permission element written across several lines.
- **Race fixed in the app rules:** every `AppGuard` in the process now shares one lock. Two instances (the long-lived one and one made for a job or a test) could interleave a read and a write of the stored state, which showed as an occasional device test failure on API 36.

Tests: `./gradlew :core:test` 64 pass (re-pair, the solo exit, the event log and its chain, the session window per API level); `cargo test` passes (event log descriptions and chain checks); instrumented 42 per image on API 36 and API 29, with `ExitTest` now a re-pair followed by a signed exit, checked against the event log's order. The API 36 suite passed three times in a row after the lock fix.

Decisions to review:

1. **Partner mode keeps a 72-hour minimum on re-pairing.** Without it, the owner alone could replace the partner at once. Solo mode has no wait, as asked.
2. **A re-pair while armed cannot loosen the config.** Otherwise "Pair a new key" would be an instant way round the delay.
3. **App package names are logged** when QuitLock suspends or releases an app. That is QuitLock's own action, not monitoring of use, and the log never records launches or browsing.
4. The event log is a record, not proof: it is read over an unsigned session, and someone with root could rewrite it whole. The chain only shows edits after the fact.

## Milestone 7: provisioning assistant and preflight (2026-11-15)

Done:

- **`quitlock provision --check`** reads the phone over adb and changes nothing: Android version, users and profiles (`pm list users`), accounts by type and count only (`dumpsys account`; names are dropped as each line is read and never printed or kept), device and profile owners (`dumpsys device_policy`), which QuitLock builds are installed. It lists each blocker with what to do, adds notes for Samsung, Xiaomi and OnePlus and about SIM accounts, and exits non-zero when something blocks.
- **`quitlock provision <apk> --key <name>`** (or `--github`): the preflight, then help with each blocker. It asks before removing each extra user or profile (`pm remove-user`), reminds the user to be able to sign back in before removing accounts and opens the accounts screen, then checks again. Then it checks the APK (package name read from the binary manifest; a release APK must be signed with the compiled-in release certificate, and a CLI without one refuses release APKs; a dev build gets a warning), installs it, runs `dpm set-device-owner`, confirms the owner from `dumpsys device_policy`, opens QuitLock on the phone and enrols the key (the same code as `enrol`). It ends by telling the user to sign back in and how arming works. If QuitLock is already the owner it goes straight to enrolment.
- **`dpm` errors** are mapped to plain words (accounts, users, an owner already set, a profile owner, setup complete, unknown admin, Xiaomi's permission error), with Android's own text always printed below.
- `cli/src/preflight.rs` (parsers and rules, no I/O but `read_facts`), `cli/src/provision.rs` (the assistant), `Adb::shell` and `Adb::install`.

Tests:

- `cargo test`: 66 pass (plus one `--ignored` network test); clippy and fmt clean. New: the parsers against output captured from both emulators (`cli/tests/fixtures/preflight`), account parsing that never keeps names, owner parsing with and without an owner, findings and their order, `dpm` errors as captured on both API levels, manufacturer notes.
- By hand on the API 29 emulator: `provision --check` with an extra user (listed, exit 1); `provision` removed the user after a yes, installed the dev APK, set the device owner and, after Connect was tapped, enrolled the key; run again, it saw QuitLock as owner and went straight to enrolment; `log pull` showed the enrolment with an intact chain.
- `docs/VERIFIED.md` item 11.

Not verified:

- **Accounts:** the emulator images have none and cannot add one, so the account line format is from the AOSP source and its test is synthesised. Removing accounts through the assistant was not tried.
- Profile owners and work profiles, Samsung Secure Folder, Xiaomi and OnePlus phones: the notes and error mappings come from documentation and AOSP, not from a device.
- A release APK through `provision` (there is no release build yet, milestone 10).
- Windows.

Decisions to review:

1. **`provision` runs `pm remove-user` itself** after a yes for each user, as the spec allows. Accounts are left for the user to remove by hand on the phone.
2. **One automatic retry** of `dpm set-device-owner` when it fails with `Not active admin`, seen on API 36 right after a refused attempt.
3. **A dump that cannot be parsed does not block** provisioning: it is shown as a warning, and Android checks again when the owner is set.
4. User names from `pm list users` are printed, so the user knows what they are agreeing to delete. They are names of users on the phone, not account names.

## Milestone 8: partner mode, `partner sign`, plain-language summaries (2026-11-15)

The phone already enforced two signatures (milestone 2 vectors, milestone 5 processor). This milestone made the flow usable.

Done:

- **Half-signed bundles.** In partner mode, every command whose action needs the partner (`config push` that loosens, `update`, `exit request`, `key add --owner`, `key remove`) signs with the owner key and writes `quitlock-<type>-<time>.qlb` (or `--to-file`) instead of sending, with the next three steps printed. Such a bundle expires after 7 days instead of 24 hours.
- **`quitlock partner sign <bundle>`** shows the plain-language summary, refuses expired bundles, enrolments, bundles with no owner signature yet, bundles already carrying this key's signature and updates whose attached APK does not match; asks for a typed `yes`; and appends the partner's signature, keeping the payload and any APK byte for byte (`bundle::add_signature`). The file is replaced atomically, or written to `--out`.
- **`replaces` in config bundles** (protocol 4.2, step 7d, new code `config_changed`): a config bundle may carry the config it replaces, and the phone accepts it only while that is the config in force. The CLI always sends it, so `inspect` and `partner sign` can show the exact diff from the signed bytes alone, without trusting anything the owner sends with it. Four new shared vectors; Kotlin parser, verifier and processor test.
- **`quitlock key add --partner <hex> | --owner <hex|name>`** and **`key remove --partner | --owner <hex|name>`**, with the checks the phone would make done first (one partner at most, never the last owner key, not already enrolled).
- **Plain-language summaries.** `inspect` was rewritten: a headline, what the action does and needs in sentences, the diff with tightens/LOOSENS tags and the delay of the config being replaced, the whole config when the bundle does not name what it replaces, signatures marked valid, invalid or not checkable here, and for an update with the APK attached, whether it matches and who signed it. `send` shows the same summary first and stops early when a partner-mode bundle has one signature.
- **Status** reports the enrolled public keys (`owner_keys`, `partner_key`, protocol 8.3.1); `quitlock status` lists them and marks which are on this computer.
- **The log** now says "Partner enrolled: partner mode is on", "Partner removed: back to solo mode" and so on, by comparing each key entry with the one before.
- **App:** the mode reads "partner · loosening needs both of you"; the leaving hint mentions `partner sign` in partner mode; a pending partner removal says so; `config_changed` is explained. The arm dialog's bullets were run together (raw newlines in a string resource collapse); now explicit line breaks.

Tests:

- `cargo test`: 70 pass (plus one `--ignored` network test); clippy and fmt clean. New: `replaces` parsing, `add_signature`, summaries for config diffs (loosening, tightening, no change, no `replaces`), partner and key bundles, updates with a matching, missing and wrong APK, word wrapping, key log entries.
- Kotlin core: 67 pass. New: adding a partner is immediate and turns on partner mode; removing it waits, then returns to solo; a `replaces` bundle is accepted against the config in force and refused with `config_changed` once the config has moved on.
- Instrumented, API 36 and API 29 emulators: the full suite passes on both (no new device tests: partner mode lives in the core and the CLI, which have their own tests).
- By hand on the API 29 emulator, the whole flow with two key folders (owner, partner): provision; `key add --partner` (immediate); `status` listing both keys; a loosening `config push` wrote a half-signed file; `send` refused it locally with one signature; `partner sign` with `no` left the file unchanged, with `yes` signed it; `send` applied it (unarmed). A bundle approved before a later tightening change was refused by the phone (`stale_sequence`, see below). `key remove --partner` through the same flow returned the phone to solo mode. Then armed: `key add --partner` applied at once, and a loosening change through the partner flow was accepted with a 24-hour countdown. `log pull` showed it all with an intact chain.

Found along the way:

- An approval goes stale as soon as anything newer reaches the phone, because the sequence number check (step 6a) comes before step 7d. This is safe and keeps the protocol simple, but it means the owner must send nothing else while a file is with the partner. The CLI and README say so. `config_changed` still matters for a delayed config change that completes while an approval is out, since completing does not move the sequence number.

Not verified:

- Two people on two computers; the partner flow was run with two key folders on one machine.
- An update through the partner flow on a device (covered by the summary tests and the existing update tests).

Decisions to review:

1. **`replaces` in config bundles** is a protocol addition (optional field, new result code). The alternative, showing the partner only the new config in full, leaves them to spot what changed by eye.
2. **Approval files expire after 7 days**, against 24 hours for bundles sent at once.
3. **`partner sign` replaces the file in place** by default (atomically), since it only appends a signature; `--out` writes a copy instead.
4. **The phone's status now lists public keys.** They are not secret, and the CLI needs the partner's to remove it.
5. **In partner mode the CLI writes a file even before arming**, because the phone requires the partner's signature then too (protocol section 6), though nothing is enforced yet and "Remove now" is available.


## Milestone 9: people and approvals (2026-11-15)

Added at the owner's request (spec section 6, amended 2026-11-15). Each person, owner and partner, can approve with a key on their computer, a phone PIN or password, or both; a change that lacks an approval waits on the phone; a partner can join and approve in three ways; keys have recovery phrases. App updates stay a loosening change (invariant 10), as agreed.

Done:

- **Spec and protocol.** Section 6 of the main spec rewritten (people and approvals, phone secrets, waiting changes, becoming a partner, partner approvals, lost keys and forgotten secrets); protocol sections 4.6 `partner_remove`, 4.7 `phone_secret_allow`, 5.1 waiting changes, the approval table in section 6, the `waiting` request (8.3.2), effect `waiting` with `needs`, new log kinds, and section 10 for the invite and reply files. `key_remove` no longer removes the partner. A bundle with no signature is a draft; a partner `key_add` must be signed by the key it adds; an enrolment by an owner key it lists.
- **Core.** The verifier's new steps (3a, 7c, 9a, 9b) and the waiting slot in the processor: one waiting change, merged when the same payload arrives with more signatures, checked again in full when it completes (except the sequence number, which it never consumed), dropped on expiry, cancel, re-pair, teardown and the failures that end it, held while a countdown runs. Phone secrets: Argon2id (BouncyCastle; 64 MiB, 3 iterations), PIN 6–32 digits, password 8–128 printable characters, five free tries then 30 s doubling to an hour, measured by the countdown clock rules, never wiping. Ready for a partner (10 minutes), the 10-minute allowance after `phone_secret_allow`, Request exit on the phone, and the plain diff the phone shows (`ConfigDiff`, checked against the classifier). All of it is stored with the enrolment, in the same commit.
- **App.** A waiting-change card (what it does, a config item by item marked tightens or loosens, who approved, who still needs to, expiry, why it is held, Approve as each person, Confirm the new partner by fingerprint, Cancel); a People card (both people's key fingerprints and phone secrets; set, change and remove a PIN or password; Add a partner three ways, with the 10-minute wait and Stop; the partner's set-PIN button during the allowance window); Request exit; Arm confirmed with the owner's phone secret when there is one. PINs and passwords are typed on QuitLock's own keypad and keyboard in a `FLAG_SECURE` window that ignores obscured touches and hides its keys from accessibility services. The owner may choose the phone's screen lock instead (`KeyguardManager`). Hashing runs off the main thread. History lines for every new log kind.
- **CLI.** Key files take a PIN of at least 8 digits (with a warning) or a password of at least 10 characters; `key new` shows the 24-word recovery phrase once (BIP-39 English, encoding the seed itself, `bip39` crate), `key restore` and `key phrase`. `partner invite`, `join` (in person over USB, or from an invite), `accept`, `review`, `sign`, `remove`, and `phone-secret allow [--partner]`. In partner mode a change is sent to the phone, where it waits, and also written to a file, and the CLI lists the ways the partner can approve. `--draft` on every command that changes something. `status` shows phone secrets and the waiting change; `explain` covers `approval_pending`; the log reader describes the new kinds; fingerprints everywhere keys are shown. `key add --partner` and `key remove --partner` now point to the partner commands.

Tests:

- Kotlin core: 82 pass. New: PIN and password rules; a partner with only a PIN approving on the phone; the lockout; changing and removing secrets; Request exit on the phone; joining with a tap; the allowance window; waiting expiry and cancel; a countdown holding back a completed change; a draft approved on the phone; re-pair clearing people; `partner_remove` removing the PIN; people surviving storage; the signature that completes a change logged as an approval; the phone's diff agreeing with the classifier.
- Shared vectors: 20 new or changed (waiting, drafts, `partner_remove`, `phone_secret_allow`, partner proof), run by both the Kotlin and the Rust suites.
- `cargo test`: 77 library tests and 4 integration tests pass (plus one `--ignored` network test); clippy and fmt clean. New: recovery phrases against the BIP-39 vectors for all-zero and all-ones entropy, mistakes named by position, the key file rules, invite files, the new log descriptions.
- Instrumented: the suite of milestone 8 (42) passes on API 36 and API 29. New `SecretPadTest`: listening as an accessibility service that includes views marked not important, it sees the PIN dialog's title but no key label, nothing typed and no click. It failed on the first version of the keypad (see below) and passes now on API 29. After the keypad change the suite was rerun on API 29 only: the first seven classes (40 tests, `SecretPadTest` among them) passed, then the emulator crashed in its host GPU layer before `RemovalTest`, `ExitTest` and `AdbLockTest`. Those three and `SecretPadTest` on API 36 are still to run; the emulators kept crashing on start.
- By hand on the API 36 emulator, with the real CLI and two key folders: enrol; `partner invite`, `join <invite>`, `accept` (applied at once; both fingerprints matched on the phone); a loosening push waiting on the phone and written to a file; `partner review` completing it; another one completed by `partner sign` on the file and `send`; the owner's phone PIN set on the keypad; a tightening `--draft` refused with a wrong PIN and approved with the right one; `phone-secret allow --partner`, then the partner's PIN set within the window; a loosening change approved by the partner's PIN on the phone; `partner remove` approved with `partner review`, back to solo with the partner's key and PIN gone; Add a partner in person, `partner join` over USB, the fingerprint shown on both sides, confirmed with the owner's PIN; a waiting change cancelled on the phone; `status` with a waiting change; `log pull` with an intact chain describing all of it. The arm dialog asked for the owner's PIN. By hand on the API 29 emulator: with a screen lock set, the owner chose it as their phone secret; a draft was approved through Android's confirm-credential screen (a wrong PIN kept it up, Back approved nothing); the PIN dialog was refused by `screencap` and black in `screenrecord`.

Found along the way:

- **The keypad was not hidden from accessibility services.** `IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS` hides nothing from a service that asks for views marked not important, and any service may ask. `uiautomator dump` listed every key, and a listening test received each key press with its label: the PIN, digit by digit. The keys and the display now carry an accessibility delegate that reports no text and sends no events, the dialog's root lets no event out, and from Android 14 the dialog is marked accessibility-data-sensitive. `docs/VERIFIED.md` item 19.
- With the screen lock set, the API 29 emulator restarted after a crash and QuitLock's screen "did not exist" until the phone was unlocked: the app is not direct-boot aware. Enforcement does not need the screen, but a phone that reboots shows QuitLock only after unlock.
- `uiautomator dump` never sees the app idle, because the screen refreshes every second, so screens were driven from screenshots. The secret dialog is black in screenshots (`FLAG_SECURE`), so the keypad's position was measured once on a local build without the flag and the source restored; the real build was used for every step above.
- When a partner's signature completed a waiting change, the log said only "every approval given". It now records that approval too.
- Wording fixed after seeing it on the screen: a waiting change on an unarmed phone said it would wait out the delay; a key's fingerprint wrapped inside the headline.

Not verified:

- Arming with a waiting change and a countdown on a device: arming turns adb off, which ends the scripted control of a headless emulator. The core tests cover a change held back by a countdown and completed after it.
- A low-end phone's Argon2id time (verify item 21), and an accessibility service's own screenshot of the PIN dialog (part of item 18); see `docs/VERIFIED.md`. The screen-lock option (item 20) was checked on API 29 only.
- Two people on two computers, as in milestone 8.

Decisions to review:

1. **Phone secret rules:** PIN 6–32 digits and password 8–128 printable ASCII characters on the phone; key files on the computer need 8 digits or 10 characters, because a copied file can be attacked offline without the phone's lockout.
2. **Argon2id 64 MiB, 3 iterations** for phone secrets, stored per secret so they can change.
3. **The partner cannot use the phone's screen lock**, since the owner knows it.
4. **Invite files are plain JSON, unsigned.** They only tell the partner's CLI which phone to make a `key_add` for; the phone checks the reply, and the fingerprints are compared by voice.
5. **`partner join` makes a key called `partner`** unless `--key` names one; an existing key of that name is used as is.
6. **A partner-mode change is both sent and written to a file**, so a partner far away can approve it without another step from the owner.
7. **Drafts last 7 days**, like a change waiting for the partner.

## Milestone 10: updates, event log and verification, session tamper watch, self-check hardening (2026-11-16)

App updates (between milestones 5 and 6) and the event log with `log pull` and `log verify` (between milestones 6 and 7) were built early. This milestone did the rest: what an adb shell can do during a session, and the defences against it.

Done:

- **What a shell can change** (`docs/VERIFIED.md` item 16, checked on both emulators). Android already refuses most of it to a shell facing a device owner: Private DNS, automatic time, force-stopping, clearing, disabling, suspending, hiding or uninstalling QuitLock, unsuspending an app QuitLock suspended, new users, safe mode. Four things got through:
  - a global proxy;
  - cancelling QuitLock's jobs;
  - restricting QuitLock in the background, which stops its periodic job;
  - killing its process with `am kill` once it is off screen.

  The last two together would have left adb on after a session until the next boot.
- **Tamper watch** (`TamperWatch`). While a session is open on an armed phone, it checks the following every second, and at once on any global setting change, install, unsuspension or restriction change:
  - a proxy;
  - Private DNS mode and lock;
  - the restrictions, automatic time and the uninstall block;
  - wireless debugging;
  - a background restriction;
  - the periodic job;
  - released apps;
  - an install over adb.

  The first finding ends the session, is logged (new kind `tamper`, `session_close` reason `tamper`), and is undone by the closing self-check where QuitLock can undo it. It judges whether policy still holds, not what changed, so QuitLock's own work during a session never counts, and the session runs the self-check as it opens, so only changes made during it count.
- **Keeping the session's process alive.** A foreground service runs for exactly the session's length; with it, `am kill` leaves the process alone. A one-off job runs 30 to 60 seconds after the time limit, so a process that dies anyway still has adb turned off. A session the process did not live to close is logged as closed (`app_stopped`) when the app starts again.
- **Self-check hardening.**
  - It reschedules a cancelled periodic job.
  - It reports a background restriction, which a device owner cannot lift.
  - It turns wireless debugging off outside a session.
  - It reports a proxy stored in the old `http_proxy` setting. Android restores that proxy at every boot and a device owner cannot clear it, so the self-check names the command that removes it.
  - Arming schedules the periodic job.
  - Applying and checking policy share one lock.
- **The log** on the phone and in `quitlock log pull` describes tamper entries and the new close reasons in plain words. Protocol section 8.5 lists the codes.
- Closes milestone 3's known gaps 2 to 4 (tamper watch, boot and periodic self-checks, the app kept alive during a session) and the last item from milestone 9's device tests: `RemovalTest`, `ExitTest`, `AdbLockTest` and `SecretPadTest` now pass on both images.

Tests:

- Instrumented: 50 per image, all passing on API 36 and API 29 (the full suite run twice on each over the milestone). New `TamperTest` (7) uses the instrumentation's own adb shell. It covers:
  - a proxy;
  - the job cancelled;
  - a new background restriction ending the session, and one from before not ending it;
  - an install over adb, which is logged with its package and suspended;
  - drift from before the session being repaired, not counted;
  - QuitLock's own self-check and config work during a session not counting.
- Kotlin core: 82 pass (unchanged). `cargo test`: 78 library and 4 integration tests pass (new: tamper descriptions), plus one `--ignored` network test; clippy and fmt clean. Lint: nothing new. `scripts/check-invariants.sh` passes with the two new permissions allowed.
- By hand on the API 36 emulator, with the real CLI: a job cancelled in a session, then `log pull` showing the tamper, the closing self-check and an intact chain. On both emulators: `am kill` with and without a session. On API 29: a session whose process was killed (as root) logged as `app_stopped` by the one-off job about 6 minutes after it opened, with nobody opening the app.

Found along the way:

- **A stored `http_proxy` survives clearing the proxy, and Android turns it back into a global proxy at the next boot** (seen after a cold start of the API 36 emulator). A device owner cannot clear it. The boot self-check clears the proxy each time, and the status screen says how to remove the setting.
- **The emulators on this host** started crashing in the host GPU layer during milestone 9. SwiftShader and `-gpu guest` crash too: SwiftShader's render thread jumps into memory that is not executable. They run with `-gpu host -feature -Vulkan` and Mesa's software renderer (`LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe`). A reboot from inside the guest still crashes the API 36 emulator, so a cold start stood in for a reboot.
- A probe of mine (`settings put global adb_enabled 0`) cut adb on an unarmed dev build and the emulator had to be wiped. Nothing in QuitLock was involved.

Not verified:

- Wireless debugging: the emulator has no real Wi-Fi to debug over, so turning it off at a session's end is untested.
- Shell commands not tried (`device_config`, `cmd overlay`, `cmd role`, `cmd netpolicy`, secure and system settings); see item 16.
- The tamper watch in a release build with adb really switched off. It does not depend on adb management; the dev build leaves adb on, and `AdbLockTest` covers the switching.
- Real phones, Windows, CI, a signed release build: as before. Items 18 (an accessibility service's screenshot) and 21 (Argon2id on a low-end phone) are still open.

Decisions to review:

1. **Two permissions added:** `FOREGROUND_SERVICE` and `FOREGROUND_SERVICE_SPECIAL_USE`, for the session's foreground service. Neither is a network permission. The service type is "special use" because the closer types (`connectedDevice`) need a network or radio permission.
2. **No notification permission.** On Android 13 and later the service's notification may not show, since QuitLock does not ask to post notifications; the service keeps the process alive regardless, and the screen shows the session.
3. **A tamper ends the session; it does not lock sessions out.** The user can open another one at once; every tamper is in the log for a partner to see.
4. **On API 29 any install during a session ends it**, a Play Store install included, because adb can claim any installer there. From API 30 only installs started by the shell do.
5. **A background restriction already in place when a session opens does not end it.** QuitLock cannot lift it and only an adb shell can, so ending every session would leave no way to fix it. The self-check reports it with that command until it is lifted. (First written as "Settings can set one"; that was wrong, see the follow-up below.)
6. **The session runs the self-check as it opens**, which can make opening a session take a few seconds if DNS has to be set again.

Follow-up after review (2026-11-16), on the owner's go-ahead for the permissions and to take QuitLock out of battery management:

- **Settings cannot restrict a device owner's battery use** on either API level: both battery pages show the controls greyed out, and the optimization list says "not available" (`docs/VERIFIED.md` item 16, corrected). Only adb can set a background restriction. On API 36 it does not even stop the periodic job (a device owner is in the `EXEMPTED` standby bucket); on API 29 it does.
- **QuitLock now asks to leave battery optimization** before arming, through the system dialog. On Android's power allowlist, Doze cannot hold back its jobs and a restriction set over adb no longer stops them (checked on API 29). A device owner cannot join the allowlist on its own (the device-policy call for it is reserved to a system role). New permission `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`, allowed in `scripts/check-invariants.sh`.
- **Removing the exemption over adb during a session is tampering** (new code `battery_optimized` in the app, the CLI and protocol section 8.5). Missing at the start of a session, it is left to the self-check, like a restriction. The self-check reports it, and tapping that line on the status screen asks again.
- Tests: `TamperTest` has two more cases (the exemption removed during a session, and missing before one). The device reset in tests grants the exemption through the shell, standing in for the dialog. The full suite (52 per image) passes on API 36 and API 29. By hand on both emulators: tapping Arm brings up the system dialog, Allow puts QuitLock on the allowlist (`dumpsys deviceidle whitelist`) and the arm dialog follows. On API 29 also: Deny, arm anyway, the status screen reports it, a tap on that line asks again, and after Allow the self-check is clean.

7. **Arming goes ahead if the user declines the battery dialog.** The self-check then reports it on every check. Refusing to arm instead would be stricter; say if you want that.

## Milestone 11: release pipeline, checksums, README, threat model, uninstall guide (2026-11-16)

Done:

- **Release workflow** (`.github/workflows/release.yml`), on a `vMAJOR.MINOR.PATCH` tag:
  - reads the version from the tag; the app's `versionCode` follows from it (1.2.3 becomes 1002003), so updates always go up;
  - runs the Kotlin and Rust tests, and the invariant checks on the merged release manifest;
  - builds the release APK and checks that it is `org.quitlock.app` at that version and not test-only;
  - signs it with `apksigner` (v2 and v3, v1 off). The keystore exists only as secrets of a `release` environment, written to the runner's temporary directory for that step and deleted after it;
  - checks the signature against the public certificate hash `QUITLOCK_RELEASE_CERT_SHA256`;
  - builds the CLI for Linux (static, musl) and Windows with that hash compiled in, with a pinned Rust version and path remapping;
  - writes `SHA256SUMS` (the names `update --github` expects), attests every file's build provenance, and creates a **draft** release.
- **`scripts/verify-release.sh`**: anyone can check a published APK, and the Linux CLI, against the source at its tag. The APK check rebuilds the unsigned release at the same version and compares every file inside; the CLI check rebuilds it the way the workflow does and compares hashes.
- **`docs/RELEASING.md`**: what a release contains; four levels of checking one; making the release key once on a system that is not a developer machine, uploading it, backing it up offline; making a release.
- **`docs/THREAT_MODEL.md`**: who QuitLock defends against; what it protects; a table of every way out and how it is handled; the session window; secrets; partners; supply chain.
- **`docs/UNINSTALL.md`**: removal in each state (not owner, not armed, armed, key lost, dev build); what teardown undoes and leaves; what does not work; factory reset as the last resort.
- **`docs/MANUAL_CHECKS.md`**: the checklist for real phones (spec section 14), gathering every "not checked on an emulator" item from `VERIFIED.md`.
- **README**: status, where to read what, installing, the full list of known limits from the spec, links to the new documents.

Tests and checks:

- The workflow has not run: nothing was pushed, and the repository has no signing secrets. Its steps were rehearsed locally instead:
  - the release build, `zipalign` check, `aapt2` package, version and test-only checks;
  - signing with a throwaway key made in a temporary directory and deleted afterwards;
  - the certificate check. This caught a bug before it shipped: `apksigner` labels its output "V3.0 Signer", not "Signer #1", so the first version of the check would have failed every release;
  - the tag parsing, on eight valid and invalid tags.
- **Two `pipefail` traps fixed before use**: `aapt2 ... | head` and `aapt2 ... | grep -q` can fail on SIGPIPE. In the test-only check, that would have let a test-only APK through.
- **Reproducibility, locally:**
  - two CLI builds from copies in different directories gave identical binaries, with no local paths left inside;
  - a release APK built in a fresh copy at another path had exactly the same files as the signed one;
  - `verify-release.sh` passes against that signed APK.
- **A release build end to end** on the API 36 emulator (VERIFIED items 13 and 16), never done before:
  - made device owner, it refused `dpm remove-active-admin` and `adb uninstall`;
  - the CLI enrolled a key over a session;
  - arming (with a stub `com.android.chrome`, since arming needs Chrome) turned adb off;
  - a session opened by a tap brought adb back for `quitlock status`, and it went off when the CLI finished;
  - a proxy set in a session ended it, with adb gone 222 ms later;
  - `log pull` showed the tamper, the repair and an intact chain.
  
  The emulator image now holds an armed release build and will be wiped before its next use.
- `cargo test`, `:core:test`, lint and `scripts/check-invariants.sh` pass. The device suite was not re-run, since no app code changed after the battery follow-up, which passed on both images.

Not verified:

- The workflow on GitHub: the actions, the runners' build tools, the musl and Windows builds, the attestation, the draft. The first tag will be its first run; read its log closely.
- The musl and Windows CLI builds, and reproducing CI's own builds rather than local ones.
- Everything in `docs/MANUAL_CHECKS.md`.

Decisions to review:

1. **The package ID is still the placeholder `org.quitlock.app`** (spec section 18). It cannot change once phones run a release; decide before the first tag.
2. **Releases are drafts until a maintainer publishes them**, after checking the files. `update --github` sees only published ones.
3. **`versionCode` from the tag**: MAJOR×1,000,000 + MINOR×1,000 + PATCH, each part at most 999; `v0.0.0` is refused.
4. **The signing key is made on a live system**, not on a developer machine or in CI, and backed up offline on two encrypted drives. The secrets live in a `release` environment that only `v*` tags may use.
5. **APK signature schemes v2 and v3 only.** Android 10 and later need nothing else, and without v1 the files inside a signed APK equal those of the unsigned build, which is what makes `verify-release.sh` simple.
6. **Linux CLI built static against musl**, so one file runs on any distribution. Windows with MSVC. No macOS build (spec: Linux and Windows).
7. **Provenance attestations are skipped while the repository is private**, since GitHub offers them only for public repositories on ordinary plans.

## Milestone 12: sessions over the USB accessory (2026-11-17)

Asked for by the owner: a way to reach the phone that needs no adb. Android Open Accessory, listed as out of scope for v1, is now the default session transport on Linux, with adb kept as the fallback.

Done:

- **Phone.** `AccessoryLink` (`android/core`): one link per plug-in, read on one thread until the cable goes and handed to the session of the moment; the sync record; whole-packet writes split. `UsbAccessories` (app): finds the CLI's accessory, asks for permission, opens it only for a session. `SessionManager` offers both transports in every session, and the first connection claims it. adb comes on, on an armed phone, only for the new **Connect with USB debugging** button. The event log records whether a session had adb on, and the phone's screen and notification say so. `MainActivity` handles the accessory attach intent (single top), which opens no session.
- **CLI.** `aoa.rs` (Linux only, `nusb`, no C code): finds a phone by its MTP, PTP or adb interface and nothing else, switches it, opens the accessory, syncs. `link.rs`: `--transport auto|usb|adb`; auto tries the accessory and adb together, and a missing adb is fine while the accessory is on offer. A missing udev permission prints the rule to install. `quitlock dash` says which transport it uses; `log pull` marks sessions with USB debugging on.
- **Spec and docs:** `protocol/SPEC.md` 8.1 (sync record, packet rules), `QUITLOCK_SPEC.md` (invariant 13, section 9, CLI, known limits, milestone 12, verify item 22), README, threat model, `VERIFIED.md` item 22, manual checks for real phones.

Tests:

- New unit tests: `AccessoryLinkTest` (7, Kotlin) and `aoa.rs` (4, Rust), plus the log wording. `cargo test`, clippy and fmt pass; clippy also passes for the Windows target and the code type-checks for musl. `:core:test`, both APK builds, lint (no new findings) and `scripts/check-invariants.sh` pass.
- `AdbLockTest` gained a check that a session opened without USB debugging leaves adb off on an armed release-mode phone.
- **The device suite was not run.** The API 36 emulator's QEMU crashed in its render thread (SIGSEGV) shortly after each boot on the development PC, with host and software rendering alike; guest rendering never came up. The suite passed there on 2026-11-16, so the host changed. Run `scripts/emulator-test.sh` before relying on the session changes: the device tests now call `open(adb = ...)`, and the new `AdbLockTest` step is unproven.

Not verified:

- **The USB accessory has not run on a phone.** Emulators have none, and no phone was attached. Everything in `VERIFIED.md` item 22 under "to be checked on phones", and the new section of `docs/MANUAL_CHECKS.md`, is open.

Decisions to review:

1. **Windows keeps adb.** Its MTP driver blocks the switch to accessory mode; the alternative was libusb with the UsbDk driver, which every user would have to install. That can be added later.
2. **Both transports in every session**, AOA by default. Removing adb sessions from armed phones would close the window entirely but leave Windows with file import only.
3. **The accessory stays open between sessions**, ignored, until the cable goes, because a closed accessory cannot be reopened while a read on it is blocked. While plugged in after a session, the phone stays in accessory mode and file transfer is off.
