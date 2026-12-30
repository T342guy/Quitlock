# CLAUDE.md

Guidance for AI coding agents (and a quick start for anyone) working in this repository. The full documentation is the book in `docs/src/` (https://quitlock.org). This file points into it rather than repeating it. When the two disagree, the book wins; fix this file.

## What QuitLock is

An open-source commitment tool that gets in the way of adult content and stays out of the way of everything else. An Android app, set up as **device owner**, blocks most adult content and makes its own removal slow. The desktop app and CLI for Linux and Windows set it up and send signed changes over USB. The person it defends against is the user themselves, acting on impulse. Read `docs/src/design/overview.md` and `docs/src/design/threat-model.md` before changing behaviour.

**People rely on this to stay locked.** A bug that lets an armed phone be loosened early, or that traps a user with no way out, is the worst kind. Work carefully.

## Repository

| Path | What | Language |
|---|---|---|
| `android/core/` | Rules with no Android dependency: bundle verification, the tightening classifier, the delay engine, the event log, the connection protocol | Kotlin |
| `android/circle/` | What a phone and a group's own server say to each other, and the phone's side of it. No networking | Kotlin |
| `android/simphone/` | A simulated phone for trying a group's server: the real rules, no Android. Never shipped | Kotlin |
| `android/app/` | The phone app: enforcement, connecting, storage, screens. `src/debug` holds dev-only code, `src/release` its null stubs | Kotlin |
| `desktop/core/` | `quitlock-core`, the library both desktop programs use, and QuitLock Circle from crates.io. No terminal or window code. `src/circle/` is the server's half of the group messages | Rust |
| `desktop/cli/`, `desktop/gui/` | `quitlock` (CLI) and `quitlock-gui` (egui desktop app) | Rust |
| `protocol/vectors/` | Test vectors that the Rust and Kotlin code must both pass, byte for byte | JSON |
| `docs/src/` | The book (Starlight). `SUMMARY.md` is the sidebar | Markdown |
| `scripts/` | Build, checks, emulator tests, release verification; `make-logos.mjs` makes every copy of the logo | Bash |

More detail: `docs/src/dev/repository.md`.

## Hard rules

These are the rules in `docs/src/dev/contributing.md`, "Rules", with the same numbers. That page has the detail.

1. **The invariants hold** (`docs/src/design/invariants.md`):
   - nothing is enforced until it is armed;
   - always a way out;
   - cancel always works;
   - the phone stays usable;
   - teardown is complete;
   - released phones stay reachable;
   - loosening waits, tightening is immediate;
   - when unsure, it loosens;
   - partners need the owner;
   - one way in;
   - signatures cover the exact bytes received;
   - bound to one phone, numbered, and expiring;
   - no stealth;
   - no monitoring;
   - no third-party services;
   - no instant removal in release builds;
   - adb is off while armed.

   If a task seems to need breaking or weakening one, **stop and ask the owner**. Do not work around one. Never weaken the tightening classifier's default.
2. **No new permission, and no networking code in the Android app** beyond what `scripts/check-invariants.sh` allows. Today that is the server of a group the holder joined (`CircleTransport.kt` alone, `docs/src/design/connecting.md`) and a dev build's live log stream (`tracemark-otlp`, `src/debug` only, `docs/src/dev/debugging.md`). `WifiListener.kt` alone may accept connections on the local network, and open none (`docs/src/design/connecting.md`, "Wi-Fi"). Another connection of any kind is an owner decision, and it updates the check in the same change.
3. **A protocol change updates both sides and the shared vectors** in the same change, is marked breaking (`!`), and keeps released phones reachable: later desktop programs must still be able to update, re-pair and free a phone running any release.
4. **Debug-only code** lives in `android/app/src/debug`, behind an interface in `src/main` and a null stub in `src/release`.
5. **Never commit keys, keystores, `.qlb` bundles or secrets.** Test keys are derived from public labels.
6. **Platform facts are checked before code relies on them** (Android and Chrome docs, an emulator), then recorded in `docs/src/dev/platform-facts.md`.
7. **Do not guess at behaviour you could not test,** on real Android phones or on Windows. It goes in `docs/src/dev/manual-checks.md` or `docs/src/dev/open-items.md`, not in a claim that it works.
8. **The book describes QuitLock as it is.** A behaviour change updates its page in the same series of commits (see Documentation below).

## Writing code

- **Concise and readable over clever.** Plain control flow, descriptive names, and no abstraction until a second use needs it. Match the style of the file you are in.
- **Document the why.** Each file starts with a comment saying what it is for. Public functions and types get doc comments (`///` in Rust, KDoc in Kotlin). Comment the reasons a reader cannot see in the code (a platform quirk, a security reason, an invariant), not what the next line does.
- **Keep files and functions small enough to review.** Aim for files under about 800 lines and functions that fit on a screen. A file growing past that is split by responsibility: a page, a command or a concern per file. Never generate a huge file, and never paste in large generated data or vendored code. `desktop/cli/src/args.rs` holds the argument definitions, and `main.rs` connecting, signing and sending, and the dispatch in `run`; each command's work lives in its own module beside them. Put a new command in a module of its own, not in `main.rs`.
- **Small, focused changes.** Do only what the task asks. Do not reformat, rename or "tidy" unrelated code in the same change: it hides the real diff from reviewers.
- **Do not break other features.** Before changing shared code (`desktop/core`, `android/core`, the protocol), find its callers and check each still works. Both desktop programs share `quitlock-core`, so a change there affects the CLI and the desktop app alike.
- **Tests come with the change.** A fix gets a test that fails without it. Logic belongs in `android/core` or `desktop/core`, where it can be unit-tested, not in screens.
- **User-facing text is plain English,** saying what happened and what to do next, as the existing messages do.
- **The look is shared.** `docs/src/dev/look.md` is the source for the colours, type, shapes and movement of both apps and the site. Use its named colours and the shared parts (`Look.kt`, `desktop/gui/src/theme/`), and change that page and all three together.
- **Dependencies:** add one only when it clearly earns its place, and say why in the commit. `desktop/deny.toml` is the policy; `cargo deny check` must pass.

## Logging

New and changed code logs as it is written, in enough detail to find a fault from a saved log alone. The phone app uses [Tracemark](https://github.com/T342guy/tracemark), the owner's library; the desktop programs use `tracing`. How to, with examples: `docs/src/dev/debugging.md`, "Adding logs".

- **One logger per file:** `private val trace = logger("Name")`, listed in that page's table.
- **The message says what happened, and the facts are fields:** `trace.warn("update refused: older version", "theirs" to a, "ours" to b)`. Log the decision and its reason, not only the outcome. For a failure, pass `cause = e` and say what happens next with `"then" to`.
- **Use the Tracemark feature that fits:**
  - `span` for work with parts: it marks every line inside and times itself, so no `took_ms`;
  - `attempt` for a step that may fail while the rest goes on, with `span.recovered(e)`;
  - `problem` around dealing with a fault, so its lines stand out;
  - `withFields` for facts every line needs, `atMostEvery` or `once` for lines that repeat;
  - `Meters` (`android/core`) for counts and durations.
- **Logcat shows a span's name but not its fields,** so put an outcome on a line of its own too.
- **Levels:** Error, QuitLock could not do something it must. Warn, something was wrong and was handled. Info, state changes and decisions. Debug, routine steps and screens. A release build logs from Info up.
- **Never log** a site, an app QuitLock did not act on, a secret, a signature, key bytes or a bundle's payload; a whole config only at Debug ("No monitoring"). `redact` in `Logs.kt` is only a safety net: it checks field names, not messages.
- **Logging never changes what the code does:** building a field takes no lock of its own, does no slow work, saves nothing and cannot throw.
- **Test the lines that matter** with `captureLogs`, including that no secret is in them.

## Checks before you finish

Run what covers your change, from the repository root:

```sh
(cd desktop && cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo test --workspace --locked)
(cd desktop && cargo test -p quitlock-core --no-default-features --features circle --locked)   # after changing desktop/core
(cd desktop && cargo deny check)                              # after dependency changes
(cd android && ./gradlew :core:test :circle:test :simphone:test :app:assembleDebug :app:assembleRelease)
scripts/check-invariants.sh
(cd docs && npm ci) && scripts/check-docs.sh                  # Node.js from docs/.node-version
```

Device-owner behaviour also needs `scripts/emulator-test.sh` (`docs/src/dev/testing.md`). If you cannot run a check (no SDK, no emulator), say so plainly. Never claim a check passed when it did not run.

## Documentation

- **The book describes QuitLock as it is.** A behaviour change updates the page that describes it, in the same series of commits.
- **Two readers.** The "Start here" pages (`docs/src/guide/`) are for people who are not technical: plain words, the desktop app first, terms explained in `glossary.md`. Commands and internals go in the CLI reference and the technical groups (How it works, Protocol, Development).
- **One voice.** Describe QuitLock by what it does, with no recovery-programme words ("porn", "relapse", "urge", "sponsor"): the user acts *on impulse*. The rules: docs/src/dev/contributing.md, "Writing".
- Pages are plain Markdown that reads on GitHub: a `title` and a one-sentence `description` in front matter, relative `.md` links, callouts as `> [!NOTE]`. A new page is listed in `docs/src/SUMMARY.md`. `scripts/check-docs.sh` checks the links, the sidebar and the descriptions.
- **Cite invariants by name, never by number.** In code, write the page and the invariant's heading, as in `docs/src/design/invariants.md, "No stealth"`, which `scripts/check-docs.sh` checks. The numbers on that page change when an invariant is added.
- A choice the docs did not settle is recorded in `docs/src/dev/decisions.md`, with its date. A planned feature, or one being decided, goes in `docs/src/dev/roadmap.md`. A milestone gets an entry in `docs/src/dev/changelog.md`.

## Commits

[Conventional Commits](https://www.conventionalcommits.org/), with the area as the scope:

```
fix(gui): reconnect after the phone switches USB mode
feat(core, app): up to ten partners
docs(guide): explain the recovery phrase in plain words
```

Types: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `style`, `revert`. Areas: `app`, `core`, `cli`, `gui`, `desktop`, `protocol`, `browsers`, `docs`, `guide`, `scripts`, `ci`, `deps`, `release`. Subjects are 72 characters at most. A breaking change gets `!` and a `BREAKING CHANGE:` line. Release notes are generated from these subjects, so write them for a reader of the release. Use one concern per commit; the body says why.

`scripts/check-commits.sh <range>` checks them; `git config core.hooksPath scripts/hooks` checks each commit as it is made. Details: `docs/src/dev/contributing.md`.

Work on `dev`; `main` is what is released. Commit or push only when asked.
