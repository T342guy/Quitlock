# Building

`scripts/build.sh` builds the CLI, the desktop app and the phone app into `dist/`, with a `SHA256SUMS` file:

```
scripts/build.sh                  # CLI, desktop app and dev APK
scripts/build.sh cli              # CLI only
scripts/build.sh gui              # desktop app only
scripts/build.sh apk              # dev APK only
scripts/build.sh apk --release    # release APK, unsigned (signed releases come from CI)
scripts/build.sh --help           # all options: --version-code, --version-name, --target
```

It needs Rust for the CLI and the desktop app, and a JDK (17 or newer) and the Android SDK for the app. The SDK is found through `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `android/local.properties` or `~/Android/Sdk`. The book needs [mdbook](https://rust-lang.github.io/mdBook/) 0.5: `mdbook serve docs` shows it while you edit.

## Dev and release builds

| | Dev build | Dev build in tester mode | Release build |
|---|---|---|---|
| Package ID | `org.quitlock.dev` | `org.quitlock.dev` | `org.quitlock` |
| Gradle build type | `debug` | `debug` | `release` |
| Signing | The local debug key | The local debug key | The release key, held only in CI's secrets |
| `testOnly`, debuggable | Yes | Yes | No |
| Instant removal | Remove now on the Leave screen, and in Settings under Developer tools | In Settings under Developer tools only | Never |
| adb while armed | Left on | Off except while USB debugging is allowed on the phone (5 minutes) | Same as tester mode |
| Updates itself | No (test-only apps cannot) | No | Yes, with release APKs |
| Arming without a managed browser or an enrolled key | Allowed | Refused | Refused |
| Candidate browsers ([Browsers](../guide/browsers.md)) | Allowed | Allowed | Suspended unless in `browser_allowlist` |
| Marked on its screen | DEV | DEV · TESTER MODE | Nothing |

The release certificate's SHA-256 is compiled into the release CLI and desktop app (`QUITLOCK_RELEASE_CERT_SHA256` at build time). A program built without it provisions dev builds only, and says so.

## Tester mode

A dev build hides what a release does: adb stays on, arming needs nothing, and removal is always on the Leave screen. To check the real thing on a phone you can wipe, turn on **tester mode**: in the dev build's **Settings**, under **Developer tools**, **Turn tester mode on**. It can be changed only while QuitLock is not armed. The main screen then shows DEV · TESTER MODE.

In tester mode the dev build behaves as a release:

- adb is kept off while armed, except while USB debugging is allowed on the phone;
- arming needs a finished setup (an owner key and a config) and a supported browser;
- the Leave screen offers what a release offers: Request exit, Pair a new key, and Remove now only while not armed.

**Remove now (dev build)**, in Settings under Developer tools, still removes QuitLock at once, armed or not. It is the way out when a test goes wrong; the history records it as a dev removal.

What tester mode cannot change is the build itself. The app is still test-only and debuggable, so it cannot update itself, and adb can still remove it as device owner. To test updates, or anything about the release APK, use a release build. Candidate browsers stay allowed, so they can be tested ([Browsers](../guide/browsers.md#testing-a-browser)).

Tester mode is kept on the phone, apart from QuitLock's state; removing QuitLock leaves it as it was. Instant removal and the developer tools live only in the `src/debug` source set, and a release build contains neither ([Invariants](../design/invariants.md), invariant 5). In a release build, tester mode does not exist. Builds aim to be reproducible, so anyone can check a release against the source ([Releasing](releasing.md)).

Until 2026-12-05 there was a separate tester build (`org.quitlock.tester`, Gradle build type `qa`) with a code that removed it at once. Tester mode replaces it. A phone with a tester build still installed keeps that build's own code; the desktop programs no longer look for it.

## Dependencies

The desktop programs live in one Rust workspace, `desktop/`, with one `Cargo.lock`. Every build uses `--locked`, so a build from the same commit uses the same crates.

`cargo deny check` (in `desktop/`, after `cargo install --locked cargo-deny`) checks them against `desktop/deny.toml`:

- **Advisories:** any [RustSec](https://rustsec.org) advisory against a crate in use fails, and so does a yanked version.
- **Licences:** only licences compatible with the GPL-3.0-or-later.
- **Banned crates:** a second TLS or HTTP stack (OpenSSL, native-tls, reqwest, hyper) or an async runtime. The only network code is the GitHub download and the DNS filter check, both through ureq and rustls ([Decisions](decisions.md)).
- **Sources:** crates.io only.

CI runs it on every push, and `scripts/check-invariants.sh` runs it when cargo-deny is installed.

## The desktop app

The desktop app (`desktop/gui`) uses [egui](https://github.com/emilk/egui) with its OpenGL renderer. It builds with nothing but Rust on Windows and Linux: on Linux, X11, Wayland, OpenGL and the keyboard library are loaded when it starts, so no `-dev` packages are needed, and the program links only to the C library. `cargo run -p quitlock-gui` (in `desktop/`) starts it; `-- --page settings` opens on a page.

Releases build it for Linux on the oldest Ubuntu runner, for an older glibc than the newest, so it runs on more systems; the CLI stays a static musl program. `scripts/verify-release.sh` checks the CLI only: the desktop app is built the same way, but no one has yet confirmed that its builds match byte for byte.
