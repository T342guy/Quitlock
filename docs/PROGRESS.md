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

Needed before milestone 1: an Android SDK and an emulator image (AOSP, without Google services) on the development machine, or a decision to do device-owner testing some other way.
