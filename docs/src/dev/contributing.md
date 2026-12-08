---
title: "Contributing"
---

## Issues

Bugs, ideas and reports of a phone QuitLock ran on go through the [issue forms](https://github.com/T342guy/Quitlock/issues/new/choose), one for each part. A way to disarm or remove an armed phone early is a vulnerability: it goes to a [private report](https://github.com/T342guy/Quitlock/security/advisories/new), never an issue ([SECURITY.md](https://github.com/T342guy/Quitlock/blob/main/SECURITY.md)).

## Rules

- **The [invariants](../design/invariants.md) hold.** If a change seems to need breaking one, stop and ask the project owner. Changing one is a decision, recorded in [Decisions](decisions.md) with its date and reason.
- **No networking code in the app,** and no permission outside the list `scripts/check-invariants.sh` allows. The app holds `INTERNET` for the Private DNS call only.
- **Never commit keys, keystores or secrets.** The release signing key exists only in CI's secrets ([Releasing](releasing.md)). Test keys are derived from public labels, never stored.
- **Platform facts are checked before code relies on them,** against current Android and Chrome documentation and, where possible, an emulator. Record what was found in [Platform facts](platform-facts.md); what an emulator cannot show goes in [Manual checks](manual-checks.md).
- **Debug-only code** (instant removal, the developer tools) lives in `android/app/src/debug`, behind an interface in `src/main` and a null stub in `src/release`.
- **The book describes QuitLock as it is.** A change that alters behaviour updates the page that describes it in the same commit series, and a decision that the docs did not settle goes in [Decisions](decisions.md).

## Commits

- One concern per commit, small where possible.
- Subject: a lowercase area prefix and a plain summary, for example `cli: quitlock setup` or `core, app: sessions over the USB accessory`. Areas: `cli`, `gui`, `desktop` (the Rust library), `core`, `app`, `docs`, `scripts`, `ci`.
- The body says why, and what a reader would not see in the diff.

## Before sending a change

From the repository's root:

```
(cd desktop && cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo test --workspace --locked && cargo deny check)
(cd android && ./gradlew :core:test :app:assembleDebug :app:assembleRelease)
scripts/check-invariants.sh
(cd docs && npm ci) && scripts/check-docs.sh
```

Device-owner behaviour also needs `scripts/emulator-test.sh` ([Testing](testing.md)).
