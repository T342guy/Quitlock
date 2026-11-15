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
