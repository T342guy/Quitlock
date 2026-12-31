---
title: "Repository"
description: "What is where in the QuitLock repository: the phone app, the desktop programs, the protocol, the docs and the scripts."
---

| Path | Contents |
|---|---|
| `android/core/` | Plain Kotlin, no Android dependency: bundle verification, the tightening classifier, the delay engine, the event log, the connection protocol, the USB accessory link, the Wi-Fi link's handshake and checks. Tested without an SDK. |
| `android/circle/` | Plain Kotlin too: what a phone and a [group's own server](../protocol/group-server.md) say to each other, and the phone's side of it (`PhoneLink`). It opens no connection. QuitLock Circle, the server's own project, builds this module and `android/core` from here |
| `android/app/src/main/` | The app: enforcement (`Enforcer`, with `PrivateDns`, `BrowserPolicy` and `AppPagePolicy`; `AppGuard`, with `AppKinds`; `TamperWatch`), connecting (`Links`, `LinkService`, `DebugWindow`), a group's own server (`Circle`, the phone's side of it; `CircleTransport`, the only file that opens a network connection; `CircleStore`), storage (`StateStore`, `Events`, `Prefs`), notifications (`Countdowns`, `UpdateNotice`), logging and crash records (`Logs`, `Crashes`) and the screens (`MainActivity` and its sub-screens, `ArmActivity`, `SettingsActivity` with a file for each tab (`AppSettings`, `ProtectionSettings`, `ExtrasSettings`), `AppearanceActivity`, `AppsActivity`, `ReviewActivity`, `GroupActivity`, built on `QuitLockActivity`; `RescueActivity`, the Recovery screen, apart from them; `AccessoryActivity`, which takes the USB accessory) |
| `android/app/src/debug/` | Dev builds only: instant removal and the developer tools |
| `android/app/src/release/` | Null stubs for the debug-only hooks |
| `android/app/src/androidTest/` | Device-owner tests, run on an emulator |
| `android/testapps/` | Small apps the device tests install, nearly all without code |
| `desktop/` | The Rust workspace for computers, with one `Cargo.lock` and the dependency policy `deny.toml` |
| `desktop/core/` | `quitlock-core`, the library: bundles, keys, config, reaching the phone (adb, the USB accessory, the connection protocol), the setup checks. No terminal or window code |
| `desktop/cli/` | `quitlock`, the command line: `args.rs` the arguments, `main.rs` signing, sending and dispatch; one file per command or group (`setup.rs`, `provision.rs`, `enrol.rs`, `status.rs`, `config.rs`, `update.rs`, `exit.rs`, `key_files.rs`, `key_change.rs`, `partner.rs`, `phone_secret.rs`, `log.rs`, `offline.rs`); `ui.rs` and `prompt.rs` the terminal, `tui.rs` the dashboard |
| `desktop/gui/` | `quitlock-gui`, the desktop app (egui): `app/` the window and its connection (`frame.rs` the top bar and rail, `unlock.rs` using an unlocked key, `choosing.rs` asking the phone for its apps, `tests.rs` the window driven as a person would), one file or folder per page (`phone.rs`, `settings.rs`, `people/`, `approvals.rs`, `history.rs`, `setup/`, whose `work.rs` runs on background threads), `jobs.rs` and `task.rs` the work done over the connection and in the background, `keymaker.rs` making and restoring keys, `dialogs.rs` the key and file dialogs, `choose_apps.rs` choosing apps by name, `theme.rs` the colours, `assets/` the icons |
| `protocol/vectors/` | Test vectors shared by both test suites ([Test vectors](../protocol/vectors.md)) |
| `docs/` | This book, built with Starlight: `docs/src/` its pages, each with a `title` and a `description` in its front matter (the description is what search results and link previews show), and `SUMMARY.md` the sidebar's order; `docs/astro.config.mjs` its settings; `docs/wrangler.jsonc` how Cloudflare serves it, for production and each branch's preview; `docs/site/` the Markdown plugins, the sidebar reader, the styles ([Look and feel](look.md#the-site)), and `llms.mjs`, which builds `/llms.txt` and `/llms-full.txt` ([llmstxt.org](https://llmstxt.org)): the book's index and the whole book in one file, for language models; `docs/public/` files served as they are |
| `SECURITY.md` | How to report a vulnerability |
| `scripts/` | `build.sh`, `check-invariants.sh`, `check-docs.sh`, `check-commits.sh` (commit subjects), `emulator-test.sh` (its helpers in `lib/`), `verify-release.sh`; for CI, `retry-on-network-error.sh` and `install-cargo-deny.sh` ([Testing](testing.md#downloads)); `hooks/` the optional commit-msg hook ([Contributing](contributing.md#commits)) |
| `cliff.toml` | How git-cliff writes release notes from commit subjects ([Contributing](contributing.md#release-notes)) |
| `CLAUDE.md` | Guidance for AI coding agents working in this repository |
| `.github/workflows/` | `ci.yml` on pushes to `main` and `dev` and on pull requests, including the commit-message check and a preview of the release notes; `codeql.yml` scans the code; `release.yml` on version tags; Cloudflare Workers Builds deploys this book from `main` to quitlock.org, and a preview of each other branch, with the settings in `docs/wrangler.jsonc` |
| `.github/ISSUE_TEMPLATE/` | The issue forms (phone app, desktop app, CLI, ways around a block, features, tested phones, docs); `config.yml` sends security reports to GitHub's private advisories. `pull_request_template.md` is the checklist from [Contributing](contributing.md) |

The shared vectors matter: the Rust code creates bundles and the Kotlin code verifies them, so both must agree byte for byte. Every bundle type has valid and invalid vectors (bad signature, wrong device, stale sequence, expired, unknown key).
