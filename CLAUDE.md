# CLAUDE.md

Guidance for AI coding agents (and a quick start for anyone) working in this repository. The full documentation is the book in `docs/src/` (https://quitlock.org). This file points into it rather than repeating it. When the two disagree, the book wins; fix this file.

## What QuitLock is

An open-source commitment tool that gets in the way of adult content and stays out of the way of everything else. An Android app, set up as **device owner**, blocks most adult content and makes its own removal slow. The desktop app and CLI for Linux and Windows set it up and send signed changes over USB. The person it defends against is the user themselves, acting on impulse. Read `docs/src/design/overview.md` and `docs/src/design/threat-model.md` before changing behaviour.

**People rely on this to stay locked.** A bug that lets an armed phone be loosened early, or that traps a user with no way out, is the worst kind. Work carefully.

## Repository

| Path | What | Language |
|---|---|---|
| `android/core/` | Rules with no Android dependency: bundle verification, the tightening classifier, the delay engine, the event log, the connection protocol | Kotlin |
| `android/app/` | The phone app: enforcement, connecting, storage, screens. `src/debug` holds dev-only code, `src/release` its null stubs | Kotlin |
| `desktop/core/` | `quitlock-core`, the library both desktop programs use. No terminal or window code | Rust |
| `desktop/cli/`, `desktop/gui/` | `quitlock` (CLI) and `quitlock-gui` (egui desktop app) | Rust |
| `protocol/vectors/` | Test vectors that the Rust and Kotlin code must both pass, byte for byte | JSON |
| `docs/src/` | The book (Starlight). `SUMMARY.md` is the sidebar | Markdown |
| `scripts/` | Build, checks, emulator tests, release verification | Bash |

More detail: `docs/src/dev/repository.md`.

## Hard rules

1. **The invariants hold** (`docs/src/design/invariants.md`). Among them: loosening always waits out the delay; the holder of the phone can always get out; no stealth; no monitoring; no instant-removal code in release builds; signatures are checked over the exact bytes received. If a task seems to need breaking one, **stop and ask the owner**. Do not work around one.
2. **No networking code in the Android app,** and no new permission. `scripts/check-invariants.sh` enforces the list. The one exception: a dev build's live log stream (`tracemark-otlp`, `src/debug` only, `docs/src/dev/debugging.md`).
3. **When unsure whether a change tightens or loosens, it loosens.** Never weaken the classifier's default.
4. **Never commit keys, keystores, `.qlb` bundles or secrets.** Test keys are derived from public labels.
5. **A protocol change updates both sides and the shared vectors** in the same change, and is marked breaking (`!`).
6. **Platform facts are checked before code relies on them** (Android and Chrome docs, an emulator), then recorded in `docs/src/dev/platform-facts.md`.
7. **Do not guess at Android behaviour on real phones.** What could not be tested goes in `docs/src/dev/manual-checks.md` or `docs/src/dev/open-items.md`, not in a claim that it works.

## Writing code

- **Concise and readable over clever.** Plain control flow, descriptive names, and no abstraction until a second use needs it. Match the style of the file you are in.
- **Document the why.** Each file starts with a comment saying what it is for. Public functions and types get doc comments (`///` in Rust, KDoc in Kotlin). Comment the reasons a reader cannot see in the code (a platform quirk, a security reason, an invariant), not what the next line does.
- **Keep files and functions small enough to review.** Aim for files under about 800 lines and functions that fit on a screen. A file growing past that is split by responsibility: a page, a command or a concern per file. Never generate a huge file, and never paste in large generated data or vendored code. `desktop/cli/src/args.rs` holds the argument definitions, and `main.rs` connecting, signing and sending, and the dispatch in `run`; each command's work lives in its own module beside them. Put a new command in a module of its own, not in `main.rs`.
- **Small, focused changes.** Do only what the task asks. Do not reformat, rename or "tidy" unrelated code in the same change: it hides the real diff from reviewers.
- **Do not break other features.** Before changing shared code (`desktop/core`, `android/core`, the protocol), find its callers and check each still works. Both desktop programs share `quitlock-core`, so a change there affects the CLI and the desktop app alike.
- **Tests come with the change.** A fix gets a test that fails without it. Logic belongs in `android/core` or `desktop/core`, where it can be unit-tested, not in screens.
- **User-facing text is plain English,** saying what happened and what to do next, as the existing messages do.
- **Dependencies:** add one only when it clearly earns its place, and say why in the commit. `desktop/deny.toml` is the policy; `cargo deny check` must pass.

## Checks before you finish

Run what covers your change, from the repository root:

```sh
(cd desktop && cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo test --workspace --locked)
(cd desktop && cargo deny check)                              # after dependency changes
(cd android && ./gradlew :core:test :app:assembleDebug :app:assembleRelease)
scripts/check-invariants.sh
(cd docs && npm ci) && scripts/check-docs.sh                  # Node.js from docs/.node-version
```

Device-owner behaviour also needs `scripts/emulator-test.sh` (`docs/src/dev/testing.md`). If you cannot run a check (no SDK, no emulator), say so plainly. Never claim a check passed when it did not run.

## Documentation

- **The book describes QuitLock as it is.** A behaviour change updates the page that describes it, in the same series of commits.
- **Two readers.** The "Start here" pages (`docs/src/guide/`) are for people who are not technical: plain words, the desktop app first, terms explained in `glossary.md`. Commands and internals go in the CLI reference and the technical groups (How it works, Protocol, Development).
- **One voice.** Describe QuitLock by what it does, with no recovery-programme words ("porn", "relapse", "urge", "sponsor"): the user acts *on impulse*. The rules: docs/src/dev/contributing.md, "Writing".
- Pages are plain Markdown that reads on GitHub: a `title` and a one-sentence `description` in front matter, relative `.md` links, callouts as `> [!NOTE]`. A new page is listed in `docs/src/SUMMARY.md`. `scripts/check-docs.sh` checks the links, the sidebar and the descriptions.
- A choice the docs did not settle is recorded in `docs/src/dev/decisions.md`, with its date. A milestone gets an entry in `docs/src/dev/changelog.md`.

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
