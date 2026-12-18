<p align="center">
  <img src="docs/src/images/logo.svg" alt="QuitLock logo" width="104" height="104">
</p>

<h1 align="center">QuitLock</h1>

<p align="center">
  <strong>In the way of adult content. Out of the way of everything else.</strong>
</p>

<p align="center">
  <a href="https://github.com/T342guy/Quitlock/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/T342guy/Quitlock/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://quitlock.org/"><img alt="Documentation: quitlock.org" src="https://img.shields.io/badge/docs-quitlock.org-2f5bea"></a>
  <a href="LICENSE"><img alt="Licence: GPLv3" src="https://img.shields.io/badge/licence-GPLv3-2f5bea"></a>
  <a href="https://quitlock.org/advisories/release-preview.html"><img alt="Status: release preview" src="https://img.shields.io/badge/status-release%20preview-a86200"></a>
  <a href="https://bsky.app/profile/quitlock.org"><img alt="Bluesky: @quitlock.org" src="https://img.shields.io/badge/Bluesky-%40quitlock.org-0285FF?logo=bluesky&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://quitlock.org/"><strong>Documentation</strong></a> ·
  <a href="https://quitlock.org/guide/getting-started.html">Getting started</a> ·
  <a href="https://quitlock.org/guide/install.html">Install</a> ·
  <a href="https://quitlock.org/guide/faq.html">Questions and answers</a> ·
  <a href="https://quitlock.org/guide/tested-devices.html">Tested devices</a> ·
  <a href="https://quitlock.org/guide/limits.html">Known limits</a> ·
  <a href="SECURITY.md">Security</a>
</p>

---

QuitLock is a free, open-source Android app that gets in the way of adult content and stays out of the way of everything else. It filters the whole phone, locks the filter in place, and makes itself slow to remove, so a decision made on impulse has hours to pass. It is not a perfect blocker and does not claim to be: it makes every way around it slow, visible and deliberate.

It runs on your own phone, with Android 10 or later. You set it up from a Windows or Linux computer, with the desktop app or the command-line tool.

> [!WARNING]
> **[Release preview](docs/src/advisories/release-preview.md).** QuitLock is ready for use on phones. It is a preview because it is new: its stability is not yet known, and it may still have bugs. So far it has been tested on Android emulators and on one real phone, a Samsung Galaxy S20 FE on Android 13, with dev builds ([Tested devices](docs/src/guide/tested-devices.md)). What is still to be checked on real phones is in [Manual checks](docs/src/dev/manual-checks.md). If you find a bug, please [report it](https://github.com/T342guy/Quitlock/issues/new/choose); if it runs well on your phone, [tell us that too](docs/src/advisories/compatibility-reports.md).

<p align="center">
  <img src="docs/src/images/desktop-settings.png" alt="The desktop app's Settings page" width="720">
</p>

## In the way of adult content

- **A locked filter for the whole phone.** Every app looks up web addresses through a filtering DNS service that refuses adult sites, and the setting cannot be changed on the phone.
- **No easy way around it.** VPNs, proxies, and new users and profiles are blocked.
- **Browsers kept in line.** Chrome and Vivaldi keep SafeSearch on and private browsing off, and follow your own lists of blocked and allowed sites. Browsers QuitLock cannot configure are suspended, and so are apps from outside the Play Store and F-Droid.
- **Slow to loosen.** Any change that weakens protection, removing QuitLock included, waits 3 to 72 hours, with a countdown on the phone that anyone can cancel with one tap. Adding a partner, someone you trust who must approve such changes too, is recommended, and more than one is better still.

## Out of the way of everything else

- **Your phone works as before.** Apps from the Play Store and F-Droid run as normal, apart from browsers QuitLock cannot configure, and there is nothing to tap day to day.
- **Nothing kept about you.** No account, no server, no monitoring. The phone keeps a history of changes to QuitLock itself, and nothing about what you browse or which apps you use.
- **Nothing hidden.** QuitLock is always visible on the phone and always shows whether it is on.
- **Stricter is instant.** A change that only tightens protection applies at once.
- **Always a way out.** You can always leave after the delay, even if you lose your key.

## How it works

1. **You set it up once, from a computer.** Over a USB cable, the desktop app installs QuitLock and makes it the phone's **device owner**, the role Android gives to apps that manage work phones. That lets it lock settings and block its own uninstall.
2. **Changes come from your key.** The key lives on your computer, locked with a PIN or password, and a 24-word recovery phrase can rebuild it. The phone accepts a change only if it is signed with your key or approved on the phone with that PIN or password.
3. **Loosening waits.** The phone holds each loosening change for the delay you chose, shows the countdown, and applies it only at the end.
4. **Leaving works the same way.** An exit is a loosening change. After the delay, QuitLock undoes every setting it made and asks Android to uninstall it.

## Get started

Not technical? [Getting started](docs/src/guide/getting-started.md) walks you through it step by step with the desktop app, in plain words: what you need, what to do before you begin, and each step to an armed phone. No terminal needed. [Questions and answers](docs/src/guide/faq.md) has short answers to what people ask most.

Comfortable with a terminal? Install the CLI and adb ([Installing](docs/src/guide/install.md#with-the-command-line)), then run `quitlock setup`. The [CLI reference](docs/src/guide/cli-reference.md) lists every command.

## Not a perfect blocker

QuitLock makes the ways out slow; it does not make them impossible. A factory reset removes it. It does not filter what is shown inside apps it allows, such as social media, and it does not protect your other devices. [Known limits](docs/src/guide/limits.md) lists them all, and the [threat model](docs/src/design/threat-model.md) goes through every way around QuitLock and how each is handled.

## For developers

How QuitLock works, its protocol, building, testing and releasing are all in the book: start at [Contributing](docs/src/dev/contributing.md).

| Part | Language | Where |
|---|---|---|
| Phone app | Kotlin, Android 10 and later | [`android/`](android) |
| Desktop app, CLI and their library | Rust, for Linux and Windows | [`desktop/`](desktop) |
| Protocol and test vectors | Specification, JSON | [`protocol/`](protocol) |
| The documentation | Markdown, built with Starlight | [`docs/src/`](docs/src/index.md) |

To try release behaviour without a release, turn on **tester mode** in a dev build's Settings: it then behaves as a release, and can still be removed at once from Settings ([Building](docs/src/dev/building.md#tester-mode)).

## Follow the project

News is on Bluesky at [@quitlock.org](https://bsky.app/profile/quitlock.org). QuitLock is not on X (Twitter): an account there that says it is QuitLock is not official. Every real account is on [Official accounts](docs/src/socials/official-accounts.md).

## Security

Please report vulnerabilities privately; see [SECURITY.md](SECURITY.md).

## Licence

GPLv3. See [LICENSE](LICENSE).
