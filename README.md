# QuitLock

QuitLock is an open-source commitment tool for people quitting porn. An Android app, set up as device owner, blocks most adult content and makes its own removal slow. A desktop command-line tool (Linux and Windows) sets it up and authorises changes over a USB cable.

**Status: early development. Nothing here is usable yet.** See [docs/PROGRESS.md](docs/PROGRESS.md) for what exists.

## What it is and is not

QuitLock is for someone restricting their own phone. The person it guards against is you, during an urge, holding both the phone and the PC. It does not try to be unbreakable; it tries to make every way out slow, visible and deliberate.

- No server, no account, no network protocol. The app's own code never opens a network connection. It does hold the internet permission, because Android's call for setting Private DNS tests the DNS server from inside the app and fails without it; the build checks that no networking code is added. The only network use anywhere is on the computer, when you ask the CLI to download an app update from GitHub.
- No monitoring. It never records what you browse or which apps you use. The phone keeps a history of changes to QuitLock itself (see below), and nothing else.
- No stealth. The app is always visible and always shows whether it is armed.
- You can always get out. With your key, `quitlock exit request` removes QuitLock after the delay. Without it, "Pair a new key" on the phone lets you enrol a new key, which can then do the same.

## Known limits

- A factory reset from recovery mode removes QuitLock and wipes the phone.
- While a session with the PC is open, adb is on. Sessions are short, logged and followed by a self-check, but they are a window.
- Content inside apps that are not suspended (social and messaging apps) is not filtered.
- Browser detection finds apps that declare they open web links. An app that shows web pages without declaring that is not recognised as a browser.
- Apps already installed when you arm are left alone, browsers included, unless they are on the blocklist. Uninstall other browsers before arming, or blocklist them.
- An app installed while QuitLock's process is not running may run for up to about 15 minutes before it is suspended.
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
| `scripts/` | Build script, repository checks used by CI, emulator test runner |

## The command-line tool so far

```
quitlock provision --check         what stops this phone from being set up; changes nothing
quitlock provision <apk> --key <name>
                                   set it up: clear what blocks setup (asking first), install
                                   the app, make it device owner, enrol your key
quitlock provision --github --key <name>
                                   the same, with the APK from the latest GitHub release

quitlock key new <name>            create a key, encrypted with a passphrase
quitlock key list                  show keys with public keys and key IDs
quitlock key export <name> <file>  copy the encrypted key file out, for backup
quitlock key import <name> <file>  copy an encrypted key file in
quitlock key add --partner <hex>   enrol a partner (turns on partner mode)
quitlock key add --owner <hex|name>
                                   enrol another owner key
quitlock key remove --partner      remove the partner (needs both signatures)
quitlock key remove --owner <hex|name>
                                   remove an owner key
quitlock inspect <bundle>          show what a bundle would change, in plain words
quitlock partner sign <bundle>     for a partner: check a change and approve it

quitlock config init [file]        write a config file with the defaults, to edit
quitlock config validate [file]    check a config file
quitlock config pull [file]        fetch the config the phone is using
quitlock config push <file>        show what would change, sign it, send it

quitlock status                    state, mode, countdown and self-check result of the phone
quitlock dash                      interactive view: status, countdown, history, config
quitlock enrol --key <name>        enrol your key on a new phone, or pair a new key
quitlock send <bundle>             send an already signed bundle
quitlock exit request              remove QuitLock, after the delay

quitlock log pull [--out <file>]   the phone's history of changes, with its hash chain checked
quitlock log verify <file>         check a saved history

quitlock update <apk>              sign and send a new version of the app
quitlock update --github           the same, with the APK downloaded from the latest GitHub release
                [--tag <tag>]      a specific release instead of the latest
```

Everything except `key`, `inspect` and `config init`/`validate` talks to the phone over USB. Apart from `provision`, they need a session: on the phone, open QuitLock and tap Connect to PC; the command waits until you do. `enrol --to-file <path>` writes the bundle to a file instead, to be copied to the phone and opened with Import bundle from file.

A config change that only tightens applies at once. Anything else waits out the delay on the phone (3 to 72 hours, set in the config), where it is shown with a countdown and can be cancelled with one tap. Only one such change can wait at a time. Shortening the delay is itself a loosening change and waits out the old delay. Domain lists in the config apply inside Chrome only, and an allowlist entry cannot unblock a domain the DNS provider blocks.

App rules apply to apps installed after arming. With the default `install_policy = "trusted_installers"`, an app from anywhere but the Play Store or F-Droid is suspended, as is any new browser other than Chrome, whatever the policy. The phone's status screen lists suspended apps and why. To approve one, add it to `allowlist` (or a browser to `browser_allowlist`) and `config push`; that is a loosening change. Apps installed through adb, which is possible only during a session, are never trusted.

An app update is a loosening change too: while armed it waits out the delay and can be cancelled on the phone. The phone installs it only if it is the same app, signed with the same key as the installed one, and not an older version; it then installs without asking and restarts. `update --github` checks the download against the release's `SHA256SUMS`; for a private repository, set `GH_TOKEN` or `GITHUB_TOKEN`. A dev build cannot update itself (Android refuses to update a test-only app that way); reinstall it with `adb install -t -r`.

While a session is open, adb is on and anyone at the computer has an adb shell. Sessions are opened only by hand on the phone and end after five minutes at most.

Output is in colour on a terminal; set `NO_COLOR=1` to turn that off. `quitlock dash` keeps a session open and refreshes every few seconds: tabs for an overview (with the countdown as a progress bar), the history and the config; `q` quits and ends the session.

### Setting up a phone

Android lets an app become device owner only on a phone with no accounts and no other users or profiles (a work profile, Samsung's Secure Folder, a guest). `quitlock provision --check` reads the phone over adb and lists what is in the way: accounts by type only (never their names), users and profiles, another device owner, an Android older than 10, plus notes for Samsung, Xiaomi and OnePlus phones. `quitlock provision` then walks through it: it asks before removing each user or profile (their contents are lost), opens the accounts screen for you to remove accounts by hand, checks the APK (a release APK must carry the release certificate; a dev build gets a warning), installs it, makes it device owner and enrols your key. If Android still refuses, the CLI says what the message means and shows Android's own words. Afterwards, sign back in to your accounts; nothing is enforced until you tap Arm.

Before removing an account, make sure you can sign back in: password, and a backup code or second device for two-step verification.

### Partner mode

A partner is someone you trust to approve loosening changes with you. They install the CLI on their own computer, run `quitlock key new <name>` and send you only the public key that `quitlock key list` shows. You enrol it with `quitlock key add --partner <hex>` (or `enrol --partner <hex>` on a new phone); that takes effect at once, since it only makes things stricter.

From then on, a change that loosens protection, an app update, a key change and a signed exit all need the partner's signature as well as yours:

1. You run the command as usual, for example `quitlock config push looser.toml`. The CLI signs with your key and writes a file such as `quitlock-config-20261116-0136.qlb` instead of sending it.
2. You send that file to your partner. It holds no secrets.
3. They run `quitlock partner sign <file>`. It shows in plain words exactly what the file does (for a config change, each setting that changes and whether it tightens or loosens), asks them to type `yes`, and adds their signature to the file.
4. They send it back, and you run `quitlock send <file>`.

The partner's approval does not shorten the delay: the change still waits it out on the phone and can still be cancelled there. A config bundle names the config it replaces, so what the partner is shown is exactly what the phone will change; if the phone's config has moved on, the phone refuses the bundle. While a file is out for approval, send nothing else to the phone: the phone only accepts bundles newer than the last one it took, so any other change makes it stale. An approval file expires after 7 days.

Tightening changes need only your signature, as in solo mode. Removing the partner needs both signatures and waits out the delay. If you lose your key in partner mode, "Pair a new key" on the phone waits at least 72 hours before a new key can be enrolled, so a partner cannot be dropped at once.

### History of changes

The phone keeps an event log of every change to QuitLock: sessions, bundles accepted and refused, countdowns started, cancelled and finished, each config put into force, keys enrolled, self-check problems, apps the app rules suspended or released, updates, arming and removal. It records nothing about browsing or app use; an app appears only when QuitLock acts on it. `quitlock log pull` shows it with what each config change did, and checks that each entry carries the hash of the one before, so later edits or removals show. The phone's screen shows the latest entries. It keeps the newest 5000.

## Getting out

- **`quitlock exit request`** signs an exit with your key. While armed it waits out the config's delay, shown on the phone with a countdown and a cancel button; then QuitLock undoes all of its settings and stops being the device owner. Countdowns survive a reboot, and changing the phone's clock does not speed them up.
- **Lost your key?** On the phone, tap **Pair a new key**, then run `quitlock enrol --key <new key>`. The new key replaces every key on the phone at once (in partner mode, only after at least 72 hours, so a partner cannot be dropped instantly). The phone stays armed and keeps its config, so the new key can loosen nothing without waiting out the delay; it can then send `exit request` like any key.

## Building and testing

`scripts/build.sh` builds the CLI and the app and puts them in `dist/`, with a `SHA256SUMS` file:

```
scripts/build.sh                  # CLI and dev APK
scripts/build.sh cli              # CLI only
scripts/build.sh apk              # dev APK only
scripts/build.sh apk --release    # release APK, unsigned (signed releases come from CI)
scripts/build.sh --help           # all options: --version-code, --version-name, --target
```

It needs Rust for the CLI, and a JDK (17 or newer) and the Android SDK for the app. The SDK is found through `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `android/local.properties` or `~/Android/Sdk`.

Tests:

```
cd cli && cargo test                 # CLI and shared test vectors
cd cli && cargo test -- --ignored    # also the test that talks to GitHub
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
