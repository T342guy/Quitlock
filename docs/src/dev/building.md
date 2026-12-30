---
title: "Building"
description: "Building the CLI, the desktop app and the phone app with scripts/build.sh: dev and release builds, tester mode and dependencies."
---

`scripts/build.sh` builds the CLI, the desktop app and the phone app into `dist/`, with a `SHA256SUMS` file:

```
scripts/build.sh                  # CLI, desktop app and dev APK
scripts/build.sh cli              # CLI only
scripts/build.sh gui              # desktop app only
scripts/build.sh apk              # dev APK only
scripts/build.sh apk --release    # release APK, unsigned (signed releases come from CI)
scripts/build.sh --help           # all options: --version-code, --version-name, --target
```

It needs Rust 1.95 or newer for the CLI and the desktop app, and JDK 27 ([Kotlin and Java](#kotlin-and-java)) and the Android SDK for the app. The SDK is found through `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `android/local.properties` or `~/Android/Sdk`. The book needs Node.js (the version in `docs/.node-version`): run `npm ci` in `docs/` once, then `npm run dev` there shows it at <http://localhost:4321> while you edit. It is built with [Starlight](https://starlight.astro.build/).

## Dev and release builds

| | Dev build | Dev build in tester mode | Release build |
|---|---|---|---|
| Package ID | `org.quitlock.dev` | `org.quitlock.dev` | `org.quitlock` |
| Gradle build type | `debug` | `debug` | `release` |
| Signing | The local debug key | The local debug key | The release key, held only in CI's secrets |
| `testOnly`, debuggable | Yes | Yes | No |
| Instant removal | Remove now on the Leave screen, and in Settings under Developer tools | In Settings under Developer tools only | Never |
| Instant disarm, keeping keys and config | In Settings under Developer tools | Same | Never: an exit removes QuitLock |
| adb while armed | Left on | Off except while USB debugging is allowed on the phone (5 minutes) | Same as tester mode |
| Updates itself | No (test-only apps cannot) | No | Yes, with release APKs |
| Arming without a managed browser or an enrolled key | Allowed | Refused | Refused |
| Candidate browsers ([Browsers](../guide/browsers.md)) | Allowed | Allowed | Suspended unless in `browser_allowlist` |
| Other browsers QuitLock cannot configure | Allowed | Suspended unless in `browser_allowlist` | Suspended unless in `browser_allowlist` |
| Marked on its screen | Dev | Dev · tester mode | Nothing |

The release certificate's SHA-256 is compiled into the release CLI and desktop app (`QUITLOCK_RELEASE_CERT_SHA256` at build time). A program built without it provisions dev builds only, and says so.

## Tester mode

A dev build hides what a release does: adb stays on, arming needs nothing, and removal is always on the Leave screen. To check the real thing on a phone you can wipe, turn on **tester mode**: in the dev build's **Settings**, under **Developer tools**, **Turn tester mode on**. It can be switched at any time, armed or not; USB debugging and browser suspension follow at once (turned off when tester mode goes on while armed, allowed again when it goes off). The history records each switch. The main screen then shows DEV · TESTER MODE.

In tester mode the dev build behaves as a release:

- adb is kept off while armed, except while USB debugging is allowed on the phone;
- arming needs a finished setup (an owner key and a config) and a supported browser;
- browsers QuitLock cannot configure are suspended (a plain dev build lets them run);
- the Leave screen offers what a release offers: Request exit, Pair a new key, and Remove now only while not armed.

Two buttons in Settings under Developer tools work in either mode:

- **Disarm now (dev build)**, while armed: undoes every setting at once and leaves QuitLock set up, with its keys, config and device owner, so it can be armed again from the main screen. A pending exit is cancelled. The history records it as a dev disarm.
- **Remove now (dev build)**: removes QuitLock at once, armed or not, as an exit does. The history records it as a dev removal.

**Request exit** works as in a release, in both modes: it waits out the delay, then removes QuitLock, and the keys and config go with it. An exit is how QuitLock leaves a phone, not a way to pause it; to stop and arm again in a dev build, use Disarm now.

What tester mode cannot change is the build itself. The app is still test-only and debuggable, so it cannot update itself, and adb can still remove it as device owner. To test updates, or anything about the release APK, use a release build. Candidate browsers stay allowed, so they can be tested ([Browsers](../guide/browsers.md#testing-a-browser)).

Tester mode is kept on the phone, apart from QuitLock's state; removing QuitLock leaves it as it was. Instant removal and the developer tools live only in the `src/debug` source set, and a release build contains neither ([No instant removal in release builds](../design/invariants.md#no-instant-removal-in-release-builds)). In a release build, tester mode does not exist. Builds aim to be reproducible, so anyone can check a release against the source ([Releasing](releasing.md)).

Until 2026-12-05 there was a separate tester build (`org.quitlock.tester`, Gradle build type `qa`) with a code that removed it at once. Tester mode replaces it. A phone with a tester build still installed keeps that build's own code; the desktop programs no longer look for it.

## Dependencies

The desktop programs live in one Rust workspace, `desktop/`, with one `Cargo.lock`. Every build uses `--locked`, so a build from the same commit uses the same crates.

`cargo deny check` (in `desktop/`, after `cargo install --locked cargo-deny`) checks them against `desktop/deny.toml`:

- **Advisories:** any [RustSec](https://rustsec.org) advisory against a crate in use fails, and so does a yanked version.
- **Licences:** only licences compatible with the GPL-3.0-or-later.
- **Banned crates:** a second TLS or HTTP stack (OpenSSL, native-tls, reqwest, hyper) or an async runtime. The only network code is the GitHub download and the DNS filter check, both through ureq and rustls ([Decisions](decisions.md)).
- **Sources:** crates.io only.

CI runs it on every push, with advisories in a job of their own (**Security advisories**), and a release waits for the advisory check too. `scripts/check-invariants.sh` runs it when cargo-deny is installed.

The phone app is built from four libraries besides Android itself: Bouncy Castle, Tracemark (from JitPack, which builds it from its Git tag the first time anyone asks), the Kotlin standard library and its annotations. Gradle checks each of them against a SHA-256 in `android/gradle/verification-metadata.xml` and stops the build if one differs, so a library swapped on its way cannot reach the APK. Build tools, Gradle plugins and test libraries are trusted without a checksum, which keeps the file short. `scripts/check-invariants.sh` fails when a library in `android/app`, `android/core` or `android/circle` has no entry.

After changing one of those libraries' versions, or Gradle, the Android plugin or Kotlin (their tools use other versions of the same libraries), add the new checksums:

```sh
cd android
./gradlew --write-verification-metadata sha256 --refresh-dependencies \
    :core:test :circle:test :simphone:test :app:assembleDebug :app:assembleRelease :app:assembleDebugAndroidTest
```

Gradle adds entries only for the pinned libraries and keeps the trust rules. Look at the diff before committing it: an entry that changed for a version you did not change means a library was swapped.

The book's packages are in `docs/package.json`, and `npm audit` in `docs/` lists the known advisories against them. Its `overrides` force versions that a package in between does not ask for yet. Today they are `css-select` 7.0.0 and `css-what` 8.1.0, which also brings a fixed `domutils`: nine advisories were fixed only in versions newer than `svgo` 4.1.0 accepts. The book does not run `svgo`, which Astro uses only when told to optimise SVG images. Remove the overrides once `svgo` asks for these versions itself.

### Kotlin and Java

The phone app is kept on the newest stable Kotlin and Java, not only the long-term versions of Java ([Decisions](decisions.md#newest-kotlin-and-java-2026-12-24)). Today that is Kotlin 2.5.0 and Java 27.

- **One JDK for every build.** The build files ask Gradle for a Java 27 toolchain, for compiling, tests and lint alike. Any Java that Gradle supports can start it; it then finds a JDK 27 installed in the usual places. It does not download one: a build that makes releases fetches as little as it can.
- **No phone runs Java class files.** D8, part of the Android plugin, turns them into the APK's dex. So the number has nothing to do with which Android versions QuitLock runs on, only with what D8 can read. Android's documentation does not say how new that may be, so a move is tried first: the build, then the device tests on API 29 and 36.
- **A newer JDK offers methods that older phones lack,** and compiling `android/core` against it gives no warning. The device tests on API 29 are what would find one.

To move to a new Java, change every `27` in the `build.gradle.kts` of `android/app`, `android/core`, `android/circle` and `android/simphone`, `java-version` in the workflows (but see CodeQL's below), and this page.

#### CodeQL's Kotlin and Java

GitHub's code scanning builds the app to read it, and refuses a Kotlin newer than it knows. CodeQL 2.27.7 reads Kotlin below 2.4.30 and Java up to 26 ([supported languages](https://codeql.github.com/docs/codeql-overview/supported-languages-and-frameworks/)). So `codeql.yml` changes the versions in its own copy of the build files, to Kotlin 2.4.21 and Java 25, before it scans. Nothing it builds is kept, and every other build uses the versions above.

- **The source must compile with both.** A feature only the newest Kotlin has would fail the scan, not the build.
- **When CodeQL catches up,** raise the two versions there, or remove the step once it reads the project's own.

## The simulated phone

`android/simphone` is a phone without a phone, for trying a [group's own server](../design/connecting.md#a-groups-own-server) at a command line: QuitLock's real acceptance path, delay engine, event log and group link, with storage in memory and a clock that can be moved. It shows nothing that Android does, such as suspending apps. QuitLock Circle's own tests drive it too.

```sh
cd android
./gradlew :simphone:installDist
simphone/build/install/simphone/bin/simphone http://localhost:8080 Sam
```

Its keys come from public labels. It is never shipped, and nothing it makes belongs on a real phone.

## The desktop app

The desktop app (`desktop/gui`) uses [egui](https://github.com/emilk/egui) with its OpenGL renderer. It builds with nothing but Rust on Windows and Linux: on Linux, X11, Wayland, OpenGL and the keyboard library are loaded when it starts, so no `-dev` packages are needed, and the program links only to the C library. `cargo run -p quitlock-gui` (in `desktop/`) starts it; `-- --page settings` opens on a page.

Releases build it for Linux on the oldest Ubuntu runner, for an older glibc than the newest, so it runs on more systems; the CLI stays a static musl program. `scripts/verify-release.sh` checks the CLI only: the desktop app is built the same way, but no one has yet confirmed that its builds match byte for byte.
