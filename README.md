# QuitLock

QuitLock is an open-source commitment tool for people quitting porn. An Android app, set up as device owner, blocks most adult content and makes its own removal slow. A desktop command-line tool (Linux and Windows) sets it up and authorises changes over a USB cable.

**Status: early development. Nothing here is usable yet.** See [docs/PROGRESS.md](docs/PROGRESS.md) for what exists.

## What it is and is not

QuitLock is for someone restricting their own phone. The person it guards against is you, during an urge, holding both the phone and the PC. It does not try to be unbreakable; it tries to make every way out slow, visible and deliberate.

- No server, no account, no network protocol. The app's own code never opens a network connection. It does hold the internet permission, because Android's call for setting Private DNS tests the DNS server from inside the app and fails without it; the build checks that no networking code is added.
- No monitoring. It never records what you browse or which apps you use.
- No stealth. The app is always visible and always shows whether it is armed.
- You can always get out. A keyless exit, started on the phone and subject to a delay, exists in every mode.

## Known limits

- A factory reset from recovery mode removes QuitLock and wipes the phone.
- While a session with the PC is open, adb is on. Sessions are short, logged and followed by a self-check, but they are a window.
- Content inside apps that are not suspended (social and messaging apps) is not filtered.
- Domain lists apply inside Chrome only, and an allowlist entry cannot unblock a domain the DNS provider blocks.
- Other devices are unaffected.
- Becoming device owner requires temporarily removing accounts, and permanently removing extra users and profiles such as Samsung Secure Folder.
- DNS filtering fails closed: on a network that blocks DNS over TLS, the phone has no internet until it leaves that network. Arming checks that the DNS host works, so the phone must be online to arm.

## Repository

| Path | Contents |
|---|---|
| `QUITLOCK_SPEC.md` | The build specification |
| `android/` | The Android app (Kotlin). `core/` is plain Kotlin logic; `app/` is the application. |
| `cli/` | The `quitlock` command-line tool (Rust) |
| `protocol/` | The bundle and session formats, and test vectors shared by both test suites |
| `docs/` | Progress log, verified platform facts, threat model, uninstall guide |
| `scripts/` | Repository checks used by CI |

## The command-line tool so far

```
quitlock key new <name>            create a key, encrypted with a passphrase
quitlock key list                  show keys with public keys and key IDs
quitlock key export <name> <file>  copy the encrypted key file out, for backup
quitlock key import <name> <file>  copy an encrypted key file in
quitlock inspect <bundle>          show what a bundle would change, in plain words

quitlock config init [file]        write a config file with the defaults, to edit
quitlock config validate [file]    check a config file
quitlock config pull [file]        fetch the config the phone is using
quitlock config push <file>        show what would change, sign it, send it

quitlock status                    state, mode and self-check result of the phone
quitlock enrol --key <name>        enrol your key and the default config (before arming)
quitlock send <bundle>             send an already signed bundle
```

`status`, `enrol`, `send`, `config pull` and `config push` talk to the phone over USB. On the phone, open QuitLock and tap Connect to PC; the command waits until you do. `enrol --to-file <path>` writes the bundle to a file instead, to be copied to the phone and opened with Import bundle from file.

A config change that only tightens applies at once. Anything else waits out the delay on the phone (3 to 72 hours, set in the config), where it is shown with a countdown and can be cancelled with one tap. Only one such change can wait at a time. Shortening the delay is itself a loosening change and waits out the old delay. Domain lists in the config apply inside Chrome only, and an allowlist entry cannot unblock a domain the DNS provider blocks.

While a session is open, adb is on and anyone at the computer has an adb shell. Sessions are opened only by hand on the phone and end after five minutes at most.

## Getting out

While armed, the phone always offers two ways out that need no key:

- **Request exit** removes all of QuitLock's protection after the delay.
- **Request key replacement**, for a lost key, makes the phone forget its keys after the delay and accept one new enrolment. Protection stays on throughout.

Both use the config's delay; in partner mode, at least 72 hours. Either can be cancelled at any time before it completes. Countdowns survive a reboot, and changing the phone's clock does not speed them up.

## Building and testing

```
cd cli && cargo test                 # CLI and shared test vectors
cd android && ./gradlew :core:test   # Kotlin logic; needs only a JDK (17 or newer)
cd android && ./gradlew :app:assembleDebug   # needs the Android SDK
scripts/check-invariants.sh
```

Device-owner behaviour is tested on an emulator. Boot an AOSP image without Google services (such images have no accounts, so the dev build can be made device owner directly), then:

```
ANDROID_HOME=~/Android/Sdk scripts/emulator-test.sh
```

The script refuses to run against anything that is not an emulator.

## Licence

GPLv3. See [LICENSE](LICENSE).
