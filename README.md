<p align="center">
  <img src="docs/src/images/logo.svg" alt="QuitLock logo" width="104" height="104">
</p>

<h1 align="center">QuitLock</h1>

<p align="center">
  <strong>A commitment tool for Android that makes leaving slow, visible and deliberate.</strong>
</p>

<p align="center">
  <a href="https://github.com/T342guy/Quitlock/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/T342guy/Quitlock/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/T342guy/Quitlock/actions/workflows/codeql.yml"><img alt="CodeQL" src="https://github.com/T342guy/Quitlock/actions/workflows/codeql.yml/badge.svg?branch=main"></a>
  <a href="https://quitlock.org/"><img alt="Documentation: quitlock.org" src="https://img.shields.io/badge/docs-quitlock.org-2f5bea"></a>
  <a href="LICENSE"><img alt="Licence: GPLv3" src="https://img.shields.io/badge/licence-GPLv3-2f5bea"></a>
  <br>
  <a href="https://quitlock.org/guide/tested-devices.html"><img alt="Android 10 and later" src="https://img.shields.io/badge/Android-10%2B-3DDC84?logo=android&logoColor=white"></a>
  <a href="https://quitlock.org/guide/install.html"><img alt="Desktop app and CLI for Linux and Windows" src="https://img.shields.io/badge/desktop-Linux%20%7C%20Windows-14171C?logo=rust&logoColor=white"></a>
  <a href="https://quitlock.org/guide/tested-devices.html"><img alt="Tested on a Galaxy S20 FE" src="https://img.shields.io/badge/tested%20on-Galaxy%20S20%20FE-1a8754"></a>
  <a href="https://quitlock.org/dev/manual-checks.html"><img alt="Status: ready for use, may have issues" src="https://img.shields.io/badge/status-ready%20for%20use%2C%20may%20have%20issues-a86200"></a>
</p>

<p align="center">
  <a href="https://quitlock.org/"><strong>Documentation</strong></a> ·
  <a href="https://quitlock.org/guide/getting-started.html">Getting started</a> ·
  <a href="https://quitlock.org/guide/install.html">Install</a> ·
  <a href="https://quitlock.org/guide/setup.html">Set up a phone</a> ·
  <a href="https://quitlock.org/guide/tested-devices.html">Tested devices</a> ·
  <a href="SECURITY.md">Security</a>
</p>

---

QuitLock is an open-source commitment tool that gets in the way of adult content and stays out of the way of everything else. An Android app, set up as **device owner**, blocks most adult content and makes its own removal slow. A desktop app and a command-line tool for Linux and Windows set it up and authorise changes over a USB cable.

> [!WARNING]
> **Ready for use, but may have issues.** Tested on Android emulators and on one real phone, a Samsung Galaxy S20 FE on Android 13, with a dev build ([Tested devices](docs/src/guide/tested-devices.md)). What is still to be checked on real phones is in [Manual checks](docs/src/dev/manual-checks.md). Until it has been tried more widely, use it on a phone you could wipe.

## What it is and is not

QuitLock guards you against yourself, acting on impulse, holding both the phone and the computer. It does not try to be unbreakable; it makes every way out slow, visible and deliberate.

- 🛡️ **Blocks**: adult content through a locked filtering DNS; VPNs and proxies; incognito, with SafeSearch on in Chrome and other supported browsers; apps from outside trusted stores, and browsers it cannot configure.
- ⏳ **Delays**: every loosening change, an update or an exit waits 3 to 72 hours, with a countdown on the phone that anyone can cancel. A **partner** can be made to approve them too.
- 🔒 **Keeps nothing on you**: no server, no account, no monitoring. The phone keeps a history of changes to QuitLock itself, and nothing about what you browse or use.
- 👁️ **Hides nothing**: the app is always visible and shows whether it is armed.
- 🚪 **Always lets you out**: after the delay, even without your key.

> [!NOTE]
> It cannot stop a factory reset, and it does not filter content inside apps it allows. See the [known limits](docs/src/guide/limits.md).

## Install

Not technical? [Getting started](docs/src/guide/getting-started.md) explains QuitLock in plain words and walks you through setup with the desktop app, no terminal needed.

1. Download the desktop app or the CLI for your system (or both), and `SHA256SUMS`, from the [releases page](https://github.com/T342guy/Quitlock/releases), and check them: `sha256sum -c SHA256SUMS --ignore-missing`. Setup installs the phone app itself.
2. Put the CLI on your path as `quitlock` (`quitlock.exe` on Windows).
3. Install adb (Android platform tools), which setup needs.

Details: [Installing](docs/src/guide/install.md).

## Quick start

In the [desktop app](docs/src/guide/desktop-app.md), choose **Set up**. Or, in a terminal:

```sh
quitlock setup
```

It walks you through it: a key for signing changes (write down its recovery phrase), USB debugging on the phone, the app, your first settings, and making QuitLock the device owner. The phone must have no accounts while this happens; you sign back in afterwards. Then open QuitLock on the phone and tap **Arm**.

Afterwards, plug the phone in and unlock it: in the desktop app press **Connect to phone**, or run a command. There is nothing to tap on the phone.

```sh
quitlock status
quitlock dash
quitlock config edit                 # change settings in your editor
```

<p align="center">
  <img src="docs/src/images/desktop-settings.png" alt="The desktop app's Settings page" width="720">
</p>

More in [Setting up a phone](docs/src/guide/setup.md) and [Everyday use](docs/src/guide/everyday.md).

## Getting out

`quitlock exit request` signs an exit. While armed, it waits out the delay, then QuitLock undoes every setting and removes itself. Lost your key? Restore it from its recovery phrase, or tap **Pair a new key** on the phone and enrol a new one. See [Leaving](docs/src/guide/leaving.md).

## For developers

How QuitLock works, its protocol, building, testing and releasing are all in the book: start at [Contributing](docs/src/dev/contributing.md). The [threat model](docs/src/design/threat-model.md) covers every way around QuitLock and how each is handled.

| Part | Language | Where |
|---|---|---|
| Phone app | Kotlin, Android 10 and later | [`android/`](android) |
| Desktop app, CLI and their library | Rust, for Linux and Windows | [`desktop/`](desktop) |
| Protocol and test vectors | Specification, JSON | [`protocol/`](protocol) |
| The documentation | Markdown, built with Starlight | [`docs/src/`](docs/src/index.md) |

To try release behaviour without a release, turn on **tester mode** in a dev build's Settings: it then behaves as a release, and can still be removed at once from Settings ([Building](docs/src/dev/building.md#tester-mode)).

## Security

Please report vulnerabilities privately; see [SECURITY.md](SECURITY.md).

## Licence

GPLv3. See [LICENSE](LICENSE).
