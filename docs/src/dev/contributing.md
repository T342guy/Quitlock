---
title: "Contributing"
description: "How to contribute to QuitLock: issues, the rules for changes, how the docs are written, commit messages and release notes."
---

## Issues

Bugs, ideas and reports of a phone QuitLock ran on go through the [issue forms](https://github.com/T342guy/Quitlock/issues/new/choose), one for each part. A way to disarm or remove an armed phone early is a vulnerability: it goes to a [private report](https://github.com/T342guy/Quitlock/security/advisories/new), never an issue ([SECURITY.md](https://github.com/T342guy/Quitlock/blob/main/SECURITY.md)).

## Rules

These rules hold for every change, whoever makes it. `CLAUDE.md` gives coding agents the same list with the same numbers.

1. **The [invariants](../design/invariants.md) hold.** If a change seems to need breaking or weakening one, stop and ask the project owner, and do not work around it. Changing an invariant is an owner decision, recorded with its date and reason in [Decisions](decisions.md). The invariants page and every citation of it change in the same series of commits.
2. **No new permission, and no networking code in the app** beyond what `scripts/check-invariants.sh` allows. Today that is a [group's own server](../design/connecting.md#a-groups-own-server), in `CircleTransport.kt` alone, and a dev build's live log stream ([Debugging](debugging.md)). The phone also accepts connections on the local network in `WifiListener.kt` alone, which may open none ([Wi-Fi](../design/connecting.md#wi-fi)). Another connection of any kind is an owner decision ([No third-party services](../design/invariants.md#no-third-party-services)), and it changes the check in the same change.
3. **A protocol change updates both sides and the shared vectors** in the same change. That covers the bundle format, the connection protocol, the config schema, the event log and the key files. Such a change is marked breaking (`!`, see [Commits](#commits)), and it keeps [released phones reachable](../design/invariants.md#released-phones-stay-reachable): every later desktop program must still be able to connect to a released phone and send it an update, a re-pair enrolment and an exit ([Compatibility with released phones](../protocol/compatibility.md#compatibility-with-released-phones)).
4. **Debug-only code** (instant removal, the developer tools, the live log stream) lives in `android/app/src/debug`, behind an interface in `src/main` and a null stub in `src/release`.
5. **Nothing secret goes in the repository:** no keys, keystores, `.qlb` bundles, recovery phrases or passwords. The release signing key exists only in CI's secrets and offline backups ([Releasing](releasing.md)). Test keys are derived from public labels, never stored.
6. **Platform facts are checked before code relies on them,** against current Android and Chrome documentation and, where possible, an emulator. What was found goes in [Platform facts](platform-facts.md).
7. **What was not tested is not claimed.** Behaviour that could not be tried on a real phone, or on Windows, goes in [Manual checks](manual-checks.md) or [Open items](open-items.md), not in a statement that it works. Nobody guesses how Android behaves on real phones.
8. **The book describes QuitLock as it is.** A change that alters behaviour updates the page that describes it, in the same series of commits. A decision the docs did not settle goes in [Decisions](decisions.md), with its date.

New and changed code also logs what it does, so a fault can be found from a saved log: [Adding logs](debugging.md#adding-logs) says how.

## Writing

The book, the README and the text in the apps speak in one voice ([Decisions](decisions.md#how-quitlock-describes-itself-2026-12-18)).

- **Say what QuitLock does, not who it is for.** It gets in the way of adult content and stays out of the way of everything else. It is not a perfect blocker; it makes every way around it slow, visible and deliberate. Say once, where it matters, that it is for your own phone.
- **No recovery-programme words.** Not "porn", "relapse", "urge", "weakness", "sponsor" or "struggle". The person QuitLock guards against is the user **acting on impulse**; a partner is a friend, a family member or someone else they trust. "Adult content" and "adult sites" name what the filter blocks.
- **Two readers.** The "Start here" and "Using QuitLock" pages, all but the CLI reference, are for people who are not technical: plain words, short sentences, the desktop app first, and an **In short** tip at the top. Commands, flags, config keys and adb go in a closing "From the command line" section, or in the [CLI reference](../guide/cli-reference.md) and the technical pages. Words a newcomer may not know are explained in [Words explained](../guide/glossary.md).
- **The technical pages** (How it works, Protocol, Development) follow four rules:
  - Words are used as the [Overview](../design/overview.md#terms) defines them. "The desktop programs" means both the CLI and the desktop app.
  - Each fact has one home page, and other pages link to it rather than repeat it.
  - The normative pages, Protocol and Invariants, carry no history. When something was added or decided goes in [Decisions](decisions.md) or the [Changelog](changelog.md).
  - Invariants are cited by name, never by number.
- **The [Roadmap](roadmap.md)** lists what is planned, what is being decided and what is not planned. Each item links to its detail and promises nothing. An item leaves the roadmap when it ships, into the [Changelog](changelog.md), or when it is dropped, with the reason in [Decisions](decisions.md).
- **Honest about limits.** Every way around QuitLock that the [threat model](../design/threat-model.md) accepts is also in [Known limits](../guide/limits.md), in plain words.
- **Questions and answers.** A question people ask more than once, in an issue or anywhere else, gets an answer in [Questions and answers](../guide/faq.md): the question as a heading, so it can be linked to, and a few sentences that link to the page with the detail. The detail itself stays on that page, so it is kept up to date in one place.
- **Getting started is the walkthrough.** [Getting started](../guide/getting-started.md) takes a newcomer from nothing to an armed phone with the desktop app. A change to the setup pages of the desktop app or to arming on the phone updates it too, with the labels as they appear on screen.
- **Advisories** are notices about QuitLock as a whole (kind **notice**) and requests to the people who use it (kind **request**), written for the same readers as "Start here". Each page opens with a status line (status, kind, published, applies to) and an **In short** tip, says what it means and what to do, and ends with a dated **History**. A new one goes into the table in [Advisories](../advisories/all.md) and into `SUMMARY.md`. One that no longer applies is closed, never deleted: its status line and the table say so, with the date and the reason, so links to it keep working. The readiness notices in the README, the home page, Getting started and Questions and answers link to [Release preview](../advisories/release-preview.md), and change with it.
- **User-facing messages** say what happened and what to do next.

## Commits

Commit subjects follow [Conventional Commits](https://www.conventionalcommits.org/): a **type**, the **area** it touches in brackets, and a plain summary.

```
feat(gui): show the time left on a waiting change
fix(core, app): refuse a bundle signed for another phone
docs(guide): a plain-language Getting started page
```

| Type | For | In the release notes |
|---|---|---|
| `feat` | Something new a user or contributor can do | Features |
| `fix` | A bug fixed | Fixes |
| `docs` | The book, README, SECURITY.md, comments only | Documentation |
| `refactor` | Code changed, behaviour not | Code clean-up |
| `perf` | Faster or smaller, behaviour not changed | Performance |
| `test` | Tests only | Tests |
| `build`, `ci` | Build scripts, Gradle, Cargo, workflows | Build and CI |
| `chore`, `style` | Upkeep: dependency bumps, formatting | Upkeep |
| `revert` | Undoing an earlier commit | Reverted |

- **Areas:** `app` (the Android app), `core` (`android/core` and `android/circle`), `cli`, `gui`, `desktop` (the Rust library, `quitlock-core`), `protocol`, `browsers` (the browser table), `docs`, `guide` (the user guide pages), `scripts`, `ci`, `deps`, `release`. Several are separated by a comma: `fix(core, app): …`. The area may be left out when none fits.
- **Breaking changes** get a `!` after the area, `feat(protocol)!: …`, and a `BREAKING CHANGE:` line in the body saying what breaks. Anything that changes the bundle format, the connection protocol or the key files is breaking.
- The subject is at most 72 characters, in the imperative or a plain description, with no full stop.
- **One concern per commit,** small where possible. A change that fixes a bug and adds a feature is two commits.
- **The body says why,** and what a reader would not see in the diff.

`scripts/check-commits.sh` checks this, and CI runs it on every pull request and push: on a push to `main`, the commits it adds; on a push to another branch, every commit not yet on `main`, so none escapes when a newer push cancels a run. A subject already on `main` stays as it is, since rewording it would rewrite the history after it. To have it check each commit as you make it, turn on the project's hook once in your clone:

```
git config core.hooksPath scripts/hooks
```

Commits from before 2026-12-14 used an area prefix only (`cli: …`) and are not checked.

## Release notes

The release workflow writes each release's notes from the commit subjects since the last version tag, grouped by type ([`cliff.toml`](https://github.com/T342guy/Quitlock/blob/main/cliff.toml), read by [git-cliff](https://git-cliff.org)). Each CI run on `main` and `dev` shows the notes so far, and the next version the commits call for, in its summary. To see them locally: `npx git-cliff@2.14.2 --unreleased`.

The [Changelog](changelog.md) in this book stays written by hand: it tells the story of each milestone, where the release notes list commits.

## Before sending a change

From the repository's root:

```
(cd desktop && cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo test --workspace --locked && cargo deny check)
(cd android && ./gradlew :core:test :circle:test :simphone:test :app:assembleDebug :app:assembleRelease)
scripts/check-invariants.sh
(cd docs && npm ci) && scripts/check-docs.sh
```

Device-owner behaviour also needs `scripts/emulator-test.sh` ([Testing](testing.md)).
