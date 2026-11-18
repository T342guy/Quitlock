# QuitLock

QuitLock is an open-source commitment tool for people quitting porn. An Android app, set up as device owner, blocks most adult content and makes its own removal slow. A desktop command-line tool (Linux and Windows) sets it up and authorises changes over a USB cable.

**Status: version 1 is built and tested on Android emulators (Android 10 and 16), but not yet on real phones, and no signed release has been published.** Until real phones have been checked ([docs/MANUAL_CHECKS.md](docs/MANUAL_CHECKS.md)), treat it as a preview. [docs/PROGRESS.md](docs/PROGRESS.md) records what was built and how it was tested.

| Read | For |
|---|---|
| [docs/THREAT_MODEL.md](docs/THREAT_MODEL.md) | Who QuitLock defends against, every way around it and how each is handled |
| [docs/UNINSTALL.md](docs/UNINSTALL.md) | Removing QuitLock, in every state |
| [docs/RELEASING.md](docs/RELEASING.md) | What a release contains, and how to check one against the source |
| [docs/VERIFIED.md](docs/VERIFIED.md) | The Android behaviour QuitLock relies on, and how each was checked |

## What it is and is not

QuitLock is for someone restricting their own phone. The person it guards against is you, during an urge, holding both the phone and the PC. It does not try to be unbreakable; it tries to make every way out slow, visible and deliberate.

- No server, no account, no network protocol. The app's own code never opens a network connection. It does hold the internet permission, because Android's call for setting Private DNS tests the DNS server from inside the app and fails without it; the build checks that no networking code is added. The only network use anywhere is on the computer, when you ask the CLI to download an app update from GitHub.
- No monitoring. It never records what you browse or which apps you use. The phone keeps a history of changes to QuitLock itself (see below), and nothing else.
- No stealth. The app is always visible and always shows whether it is armed.
- You can always get out. With your key, `quitlock exit request` removes QuitLock after the delay. Without it, "Pair a new key" on the phone lets you enrol a new key, which can then do the same.

## Known limits

- A factory reset from recovery mode removes QuitLock and wipes the phone.
- A session opened with "Connect with USB debugging" turns adb on while it lasts. Sessions are short, logged and followed by a self-check, but they are a window. The plain Connect to PC uses the USB accessory and leaves adb off; on Windows, for now, USB debugging is needed.
- Content inside apps that are not suspended (social and messaging apps) is not filtered.
- Browser detection finds apps that declare they open web links. An app that shows web pages without declaring that is not recognised as a browser.
- Apps already installed when you arm are left alone, browsers included, unless they are on the blocklist. Uninstall other browsers before arming, or blocklist them.
- An app installed while QuitLock's process is not running may run for up to about 15 minutes before it is suspended.
- Domain lists apply inside Chrome only, and an allowlist entry cannot unblock a domain the DNS provider blocks.
- Other devices are unaffected.
- Becoming device owner requires temporarily removing accounts, and permanently removing extra users and profiles such as Samsung Secure Folder.
- DNS filtering fails closed: on a network that blocks DNS over TLS, the phone has no internet until it leaves that network. Arming checks that the DNS host works, so the phone must be online to arm.
- Arming needs Chrome installed: it is the one browser QuitLock manages.
- A remote partner cannot see the phone, so they cannot be sure the key enrolled as "partner" is theirs until they check the phone in person once.
- A phone PIN or password is only as private as the moment it is typed: someone watching the screen learns it. The approval screen keeps keyboards, screenshots and accessibility services out, and hides its keys from screen readers too.
- Anyone with a recovery phrase can sign as that person. It belongs on paper or in a password manager, never in a photo or a chat.

## Repository

| Path | Contents |
|---|---|
| `QUITLOCK_SPEC.md` | The build specification |
| `android/` | The Android app (Kotlin). `core/` is plain Kotlin logic; `app/` is the application. |
| `cli/` | The `quitlock` command-line tool (Rust) |
| `protocol/` | The bundle and session formats, and test vectors shared by both test suites |
| `docs/` | Progress log, verified platform facts, threat model, uninstall guide, release guide, manual checks for real phones |
| `scripts/` | Build script, repository checks used by CI, emulator test runner, release verification |
| `.github/workflows/` | CI on every push; the release build on every version tag |

## Installing

Releases are on the project's GitHub releases page: the app (`quitlock-<version>.apk`), the CLI for Linux and Windows, and `SHA256SUMS`. Check your downloads with `sha256sum -c SHA256SUMS --ignore-missing`; [docs/RELEASING.md](docs/RELEASING.md) shows how to check further, down to rebuilding them from the source. Put the CLI on your path, plug in the phone with USB debugging on, and run `quitlock provision --github --key <name>` (or `quitlock provision <apk> --key <name>` with the APK you downloaded): see "Setting up a phone" below. The CLI refuses a QuitLock APK that is not signed with the release key.

## The command-line tool

```
quitlock provision --check         what stops this phone from being set up; changes nothing
quitlock provision <apk> --key <name>
                                   set it up: clear what blocks setup (asking first), install
                                   the app, make it device owner, enrol your key
quitlock provision --github --key <name>
                                   the same, with the APK from the latest GitHub release

quitlock key new <name>            create a key, locked by a PIN or password; shows its
                                   recovery phrase once
quitlock key restore <name>        rebuild a key from its 24-word recovery phrase
quitlock key phrase <name>         show a key's recovery phrase again
quitlock key list                  show keys with public keys and fingerprints
quitlock key export <name> <file>  copy the encrypted key file out, for backup
quitlock key import <name> <file>  copy an encrypted key file in
quitlock key add --owner <hex|name>
                                   enrol another owner key
quitlock key remove --owner <hex|name>
                                   remove an owner key
quitlock inspect <bundle>          show what a bundle would change, in plain words

quitlock partner invite            owner: write an invite file for a partner far away
quitlock partner join [<invite>]   partner: make your key and join, in person or from an invite
quitlock partner accept <reply>    owner: enrol a remote partner from their reply
quitlock partner review            partner, with the phone: approve the change waiting on it
quitlock partner sign <bundle>     partner, far away: check a change and approve it
quitlock partner remove            owner: remove the partner (needs both of you)
quitlock phone-secret allow [--partner]
                                   replace a forgotten phone PIN or password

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

Everything except `key`, `inspect`, `config init`/`validate`, `partner sign` and `partner join <invite>` talks to the phone over USB. Apart from `provision`, they need a session: on the phone, open QuitLock and tap Connect to PC; the command waits until you do.

### How the computer reaches the phone

On Linux, a session goes over the **USB accessory**: the CLI switches the phone into accessory mode and talks to QuitLock directly, with no adb and no USB debugging. The first time, Android asks which app to open for the QuitLock CLI: choose QuitLock and tick Always. While the cable stays in after that, the phone is in accessory mode and file transfer is off; unplug to get it back. If the CLI says this computer may not open the phone over USB, it prints a udev rule to install.

On Windows the CLI uses **adb**, because Windows' own driver for the phone blocks the switch to accessory mode. On an armed phone, tap **Connect with USB debugging** instead of Connect to PC: adb comes on for that session only. `--transport adb` does the same on Linux, and `--transport usb` uses only the accessory. `quitlock provision` sets the phone up over adb, so it needs USB debugging on. `enrol --to-file <path>` writes the bundle to a file instead, to be copied to the phone and opened with Import bundle from file. `--draft` on a command that changes something sends it unsigned, to be approved on the phone with your phone PIN or password.

A config change that only tightens applies at once. Anything else waits out the delay on the phone (3 to 72 hours, set in the config), where it is shown with a countdown and can be cancelled with one tap. Only one such change can wait at a time. Shortening the delay is itself a loosening change and waits out the old delay. Domain lists in the config apply inside Chrome only, and an allowlist entry cannot unblock a domain the DNS provider blocks.

App rules apply to apps installed after arming. With the default `install_policy = "trusted_installers"`, an app from anywhere but the Play Store or F-Droid is suspended, as is any new browser other than Chrome, whatever the policy. The phone's status screen lists suspended apps and why. To approve one, add it to `allowlist` (or a browser to `browser_allowlist`) and `config push`; that is a loosening change. Apps installed through adb, which is possible only during a session, are never trusted.

An app update is a loosening change too: while armed it waits out the delay and can be cancelled on the phone. The phone installs it only if it is the same app, signed with the same key as the installed one, and not an older version; it then installs without asking and restarts. `update --github` checks the download against the release's `SHA256SUMS`; for a private repository, set `GH_TOKEN` or `GITHUB_TOKEN`. A dev build cannot update itself (Android refuses to update a test-only app that way); reinstall it with `adb install -t -r`.

While a session opened with USB debugging is open, adb is on and anyone at the computer has an adb shell. A session over the USB accessory gives the computer no shell: only the session itself, where anything that changes the phone must be signed. Sessions are opened only by hand on the phone and end after five minutes at most. While one is open, QuitLock checks every second for what that shell could change against it (a proxy, an app installed over USB, a suspended app released, its own checks cancelled or restricted) and ends the session at once if it finds one; the self-check then undoes it and the log records it. `docs/VERIFIED.md` item 16 lists what a shell can and cannot change. If the phone reports a proxy stored in the old `http_proxy` setting, remove it during a session with `adb shell settings delete global http_proxy`. If it reports that QuitLock is restricted in the background (only adb can set that; Settings cannot lift it), lift it during a session with `adb shell cmd appops set org.quitlock.app RUN_ANY_IN_BACKGROUND allow`.

Output is in colour on a terminal; set `NO_COLOR=1` to turn that off. `quitlock dash` keeps a session open and refreshes every few seconds: tabs for an overview (with the countdown as a progress bar), the history and the config; `q` quits and ends the session.

### Setting up a phone

Android lets an app become device owner only on a phone with no accounts and no other users or profiles (a work profile, Samsung's Secure Folder, a guest). `quitlock provision --check` reads the phone over adb and lists what is in the way: accounts by type only (never their names), users and profiles, another device owner, an Android older than 10, plus notes for Samsung, Xiaomi and OnePlus phones. `quitlock provision` then walks through it: it asks before removing each user or profile (their contents are lost), opens the accounts screen for you to remove accounts by hand, checks the APK (a release APK must carry the release certificate; a dev build gets a warning), installs it, makes it device owner and enrols your key. If Android still refuses, the CLI says what the message means and shows Android's own words. Afterwards, sign back in to your accounts; nothing is enforced until you tap Arm. Before arming, Android asks whether QuitLock may ignore battery optimization: allow it, so Doze cannot hold back the checks that turn adb off after a session with USB debugging. If you decline, the status screen keeps saying so, and tapping that line asks again.

Before removing an account, make sure you can sign back in: password, and a backup code or second device for two-step verification.

### Keys, PINs and recovery phrases

A key file on your computer is unlocked by a password of at least 10 characters, or a PIN of at least 8 digits. A password is better: anyone who copies the file can try every PIN on their own computer. When a key is made, the CLI shows its **recovery phrase**: 24 words that are the key itself. `quitlock key restore` rebuilds the key from them on any computer. Anyone with the words can sign as you, so write them on paper or keep them in a password manager, never in a photo or a chat.

On the phone, each person can also have a **phone PIN or password** (People, on the phone's screen). It is typed on QuitLock's own keypad, which no keyboard app sees, in a window that screenshots show as black. Five wrong tries are free; after that each try waits longer, up to an hour, and nothing is ever wiped. The owner may use the phone's own screen lock instead. With a phone PIN, the owner confirms arming with it, and can approve a draft or request an exit on the phone itself. A forgotten phone PIN is replaced with `quitlock phone-secret allow` (or `--partner`), signed by that person's key: for the next 10 minutes a new one can be set on the phone.

### Partner mode

A partner is someone you trust to approve loosening changes with you. Each of you can approve with a key on your own computer, a phone PIN or password, or both. There are three ways to add a partner, all on the phone's People card under **Add a partner**:

- **A PIN or password on this phone.** Hand the phone to your partner; they choose one there in private. No computer needed.
- **Their computer, in person.** The phone waits 10 minutes for a key. Plug it into your partner's computer, tap Connect to PC, and they run `quitlock partner join`. It makes their key (with its recovery phrase) and sends it. The phone and their computer show the same fingerprint, such as `266B 5A11 059C 338D`; you check them and confirm on the phone.
- **Their computer, far away.** You run `quitlock partner invite` and send them the file it writes. They run `quitlock partner join <invite>`, which makes their key and writes a reply file to send back. You run `quitlock partner accept <reply>`. Then compare fingerprints over a call. Your partner cannot see the phone from where they are: only checking it in person once proves that it is really your phone and that they are its partner.

Adding a partner takes effect at once, since it only makes things stricter. From then on, a change that loosens protection, an app update, an owner key change and an exit all need both of you. You run the command as usual, for example `quitlock config push looser.toml`. The phone keeps it as a **waiting change**, shown on its screen with what it does, who has approved it and who still needs to, and a Cancel button. The CLI also writes it to a file such as `quitlock-config-20261116-0136.qlb`. Your partner approves it in one of three ways:

1. **On the phone:** they tap Approve as the partner and type their phone PIN or password.
2. **In person, with their computer:** plug the phone into it, tap Connect to PC, and they run `quitlock partner review`. It shows the change in plain words, asks them to type `yes`, and sends their signature.
3. **Far away:** send them the file. It holds no secrets. They run `quitlock partner sign <file>`, which shows the same summary and adds their signature; they send it back and you run `quitlock send <file>`.

The phone holds one waiting change at a time, and it expires after 7 days. Approval does not shorten the delay: once both of you have approved, a loosening change still waits it out on the phone and can still be cancelled there. A config change names the config it replaces, so what your partner is shown is exactly what the phone will change; if the phone's config has moved on, it is dropped.

Tightening changes need only you. `quitlock partner remove` needs both of you and waits out the delay; it removes the partner's key and phone PIN. If you lose your key in partner mode, "Pair a new key" on the phone waits at least 72 hours before a new key can be enrolled, so a partner cannot be dropped at once.

### History of changes

The phone keeps an event log of every change to QuitLock: sessions and anything that ended one early, bundles accepted and refused, countdowns started, cancelled and finished, each config put into force, keys enrolled, self-check problems, apps the app rules suspended or released, updates, arming and removal. It records nothing about browsing or app use; an app appears only when QuitLock acts on it. `quitlock log pull` shows it with what each config change did, and checks that each entry carries the hash of the one before, so later edits or removals show. The phone's screen shows the latest entries. It keeps the newest 5000.

## Getting out

[docs/UNINSTALL.md](docs/UNINSTALL.md) covers every case step by step.

- **`quitlock exit request`** signs an exit with your key. While armed it waits out the config's delay, shown on the phone with a countdown and a cancel button; then QuitLock undoes all of its settings and stops being the device owner. Countdowns survive a reboot, and changing the phone's clock does not speed them up.
- **Lost your key?** If you have its recovery phrase, `quitlock key restore` brings it back and nothing else is needed. Otherwise, on the phone, tap **Pair a new key**, then run `quitlock enrol --key <new key>`. The new key replaces every key on the phone at once (in partner mode, only after at least 72 hours, so a partner cannot be dropped instantly). The phone stays armed and keeps its config, so the new key can loosen nothing without waiting out the delay; it can then send `exit request` like any key.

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

Releases are built and signed by `.github/workflows/release.yml` when a version tag is pushed; `scripts/verify-release.sh` checks a published release against the source. See [docs/RELEASING.md](docs/RELEASING.md).

## Licence

GPLv3. See [LICENSE](LICENSE).
