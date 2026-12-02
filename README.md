# QuitLock

QuitLock is an open-source commitment tool for people quitting porn. An Android app, set up as device owner, blocks most adult content and makes its own removal slow. A command-line tool for Linux and Windows sets it up and authorises changes over a USB cable.

> **Preview:** tested on Android emulators (Android 10 and 16), not yet on real phones, and no signed release has been published yet.

**[Read the documentation](https://quitlock.t342.dev/)** (source in [`docs/src`](docs/src/index.md)).

## What it is and is not

QuitLock guards you against yourself, during an urge, holding both the phone and the computer. It does not try to be unbreakable; it makes every way out slow, visible and deliberate.

- **Blocks:** adult content through a locked filtering DNS; VPNs and proxies; incognito, with SafeSearch on in Chrome; apps from outside trusted stores, and new browsers.
- **Delays:** every loosening change, an update or an exit waits 3 to 72 hours, with a countdown on the phone that anyone can cancel. A **partner** can be made to approve them too.
- **No server, no account, no monitoring.** The phone keeps a history of changes to QuitLock itself, and nothing about what you browse or use.
- **No stealth.** The app is always visible and shows whether it is armed.
- **You can always get out,** after the delay, even without your key.

It cannot stop a factory reset, and it does not filter content inside apps it allows. See the [known limits](docs/src/guide/limits.md).

## Install

1. Download the APK, the CLI for your system and `SHA256SUMS` from the releases page, and check them: `sha256sum -c SHA256SUMS --ignore-missing`.
2. Put the CLI on your path as `quitlock` (`quitlock.exe` on Windows).
3. Install adb (Android platform tools), which setup needs.

Details: [Installing](docs/src/guide/install.md).

## Quick start

```
quitlock setup
```

It walks you through it: a key for signing changes (write down its recovery phrase), USB debugging on the phone, the app, your first settings, and making QuitLock the device owner. The phone must have no accounts while this happens; you sign back in afterwards. Then open QuitLock on the phone and tap **Arm**.

Afterwards, plug the phone in and unlock it whenever a command needs it; there is nothing to tap:

```
quitlock status
quitlock dash
quitlock config pull quitlock.toml   # edit it, then:
quitlock config push quitlock.toml
```

More in [Setting up a phone](docs/src/guide/setup.md) and [Everyday use](docs/src/guide/everyday.md).

## Getting out

`quitlock exit request` signs an exit. While armed, it waits out the delay, then QuitLock undoes every setting and removes itself. Lost your key? Restore it from its recovery phrase, or tap **Pair a new key** on the phone and enrol a new one. See [Leaving](docs/src/guide/leaving.md).

## For developers

How QuitLock works, its protocol, building, testing and releasing are all in the book: start at [Contributing](docs/src/dev/contributing.md). The [threat model](docs/src/design/threat-model.md) covers every way around QuitLock and how each is handled.

## Licence

GPLv3. See [LICENSE](LICENSE).
