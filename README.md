<p align="center">
  <img src="docs/src/images/logo/padlock.svg" alt="QuitLock logo" width="104" height="104">
</p>

<h1 align="center">QuitLock</h1>

<p align="center">
  <strong>In the way of adult content. Out of the way of everything else.</strong><br>
  A free, open-source Android app that filters the whole phone and makes itself slow to remove.
</p>

<p align="center">
  <a href="https://github.com/T342guy/Quitlock/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/T342guy/Quitlock?label=release&color=5a45f2"></a>
  <a href="https://quitlock.org/advisories/release-preview"><img alt="Status: release preview" src="https://img.shields.io/badge/status-release%20preview-a86200"></a>
  <a href="https://github.com/T342guy/Quitlock/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/T342guy/Quitlock/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://quitlock.org/"><img alt="Documentation: quitlock.org" src="https://img.shields.io/badge/docs-quitlock.org-5a45f2"></a>
  <a href="LICENSE"><img alt="Licence: GPLv3" src="https://img.shields.io/badge/licence-GPLv3-5a45f2"></a>
  <a href="https://bsky.app/profile/quitlock.org"><img alt="Bluesky: @quitlock.org" src="https://img.shields.io/badge/Bluesky-%40quitlock.org-0285FF?logo=bluesky&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://github.com/T342guy/Quitlock/releases/latest"><strong>Download</strong></a> ·
  <a href="https://quitlock.org/guide/getting-started">Getting started</a> ·
  <a href="https://quitlock.org/guide/faq">Questions and answers</a> ·
  <a href="https://quitlock.org/guide/limits">Known limits</a> ·
  <a href="https://quitlock.org/">Documentation</a> ·
  <a href="SECURITY.md">Security</a>
</p>

---

QuitLock makes your own Android phone a much harder place to find adult content, and keeps itself from being switched off or removed on impulse. It filters the whole phone, locks the filter in place, and makes every way around it slow, visible and deliberate. Leaving is never impossible, only **slow**, so a decision made on impulse has hours to pass.

You set it up once from a Windows or Linux computer, over a USB cable. After that it simply runs: there is nothing to tap day to day. It is free, needs no account and no rooting, and keeps nothing about how you use the phone.

> [!WARNING]
> **[Release preview](docs/src/advisories/release-preview.md).** QuitLock is ready for use on phones. It is a preview because it is new: it has run on few phones so far, so its stability is not yet known, and it may still have bugs. One thing is guaranteed: QuitLock lets you out after your delay. Back up the phone before you set it up, and keep QuitLock up to date. [Tested devices](docs/src/guide/tested-devices.md) lists the phones it has run on.

<p align="center">
  <img src="docs/src/images/desktop-phone.png" alt="The QuitLock desktop app showing an armed phone: all protections in place, the suspended apps, and a request to remove QuitLock counting down with 14 hours to go" width="720">
</p>

## What it does

### In the way of adult content

- **A filter for the whole phone.** Every app looks up web addresses through a filtering DNS service that refuses adult sites, and the setting cannot be changed on the phone.
- **No easy way around it.** VPNs, proxies, and new users and profiles, the usual ways around a filter, are blocked.
- **Browsers kept in line.** Chrome and Vivaldi keep SafeSearch on and private browsing off, and follow your own lists of blocked and allowed sites. Browsers QuitLock cannot configure are suspended, and by default so are apps from outside the Play Store and F-Droid ([Browsers](docs/src/guide/browsers.md)).
- **Slow to loosen.** Any change that weakens protection, removing QuitLock included, waits out a delay you choose: 3, 12, 24 or 72 hours. The phone shows a countdown, and anyone holding the phone can cancel the change at once.

### Out of the way of everything else

- **Your phone works as before.** Apps from the Play Store and F-Droid run as normal, apart from browsers QuitLock cannot configure.
- **Stricter is instant.** A change that only tightens protection applies at once.
- **Nothing kept about you.** No account, no server it needs, no monitoring. The phone keeps a history of changes to QuitLock itself, and nothing about what you browse or which apps you use.
- **Nothing hidden.** QuitLock is always visible on the phone and always shows whether it is on.
- **A partner, recommended.** Someone you trust approves every loosening change with you, and two or more are better still. They see the change, never how you use the phone ([Partners](docs/src/guide/partner.md)).
- **Help from far away, if you want it (beta).** A group can run a server for itself, and its leaders can then approve changes from anywhere. You choose to join, and can leave at any time, at once ([A group's own server](docs/src/guide/group.md)).
- **Always a way out.** You can always leave after the delay, even if you lose your key ([Leaving](docs/src/guide/leaving.md)).

## Is it for you?

You need:

- **an Android phone** with Android 10 or later;
- **a Windows or Linux computer** (there is no Mac version yet);
- **a USB cable that carries data**, not one that only charges;
- **Chrome or Vivaldi** on the phone;
- **about an hour** for setup.

It is not the right tool if you need to protect a computer, a tablet or an iPhone, if you want a filter you can turn off the moment you choose, or if you want to watch someone else's phone. QuitLock is for your own phone: it is always visible, records nothing about how the phone is used, and whoever holds the phone can always leave.

## Get started

1. **Install** the QuitLock desktop app from the [latest release](https://github.com/T342guy/Quitlock/releases/latest), and Google's free adb tool, on your computer.
2. **Connect** the phone: turn on USB debugging and plug it in.
3. **Set up** in the desktop app: it makes your key, installs QuitLock on the phone and sends your settings. Write down the 24-word recovery phrase it shows you.
4. **Arm** it: sign back in to your accounts, then open QuitLock on the phone and tap **Arm**.

Before you begin, back up the phone and make sure you can sign back in to every account on it, since setup has you remove them for a while. [Getting started](docs/src/guide/getting-started.md) goes through each step in plain words, with a checklist of what to do first. No terminal needed.

Comfortable with a terminal? Install the `quitlock` command and adb ([Installing](docs/src/guide/install.md#with-the-command-line)), then run `quitlock setup`. The [CLI reference](docs/src/guide/cli-reference.md) lists every command.

## How it works

1. **Set up once, from a computer.** Over USB, the desktop app installs QuitLock and makes it the phone's **device owner**, a standard Android role for apps that manage work phones. That lets it lock settings and block its own uninstall, with no rooting.
2. **Changes come from your key.** The key lives on your computer, locked with a PIN or password, and its 24-word recovery phrase can rebuild it. The phone accepts a change only if it is signed with your key, or approved on the phone with the same PIN or password.
3. **Loosening waits.** The phone holds each loosening change for the delay you chose, shows the countdown, and applies it only at the end.
4. **Leaving works the same way.** Leaving is a loosening change. After the delay, QuitLock undoes every setting it made and removes itself.

## Not a perfect blocker

QuitLock makes the ways out slow; it does not make them impossible. A factory reset removes it. It does not filter what is shown inside apps it allows, such as social media, and it does not protect your other devices. [Known limits](docs/src/guide/limits.md) lists them all, and the [threat model](docs/src/design/threat-model.md) goes through every way around QuitLock and how each is handled.

## Help and feedback

- **Questions?** [Questions and answers](docs/src/guide/faq.md) has short answers to what people ask most.
- **Something not working?** Try [Troubleshooting](docs/src/guide/troubleshooting.md). If it is worse than that, see [When something goes badly wrong](docs/src/guide/emergencies.md).
- **Keep QuitLock up to date.** Fixes arrive in new versions. In the desktop app, open **Phone**, then **Update from GitHub…**. An update installs at once, with your approval ([Updating the app](docs/src/guide/everyday.md#updating-the-app)).
- **Found a bug?** [Open an issue](https://github.com/T342guy/Quitlock/issues/new/choose) with the form that fits, and attach the phone's app log: in QuitLock, **Settings**, then **Save a copy**.
- **Runs well on your phone?** Please [tell us](https://github.com/T342guy/Quitlock/issues/new?template=6-device-report.yml): it helps as much as a bug report ([Compatibility reports wanted](docs/src/advisories/compatibility-reports.md)).
- **Found a security problem,** such as a way to remove an armed QuitLock early? Report it privately ([SECURITY.md](SECURITY.md)), never in a public issue.

## For developers

How QuitLock works, its protocol, and how to build, test and release it are all in the book: start at [Contributing](docs/src/dev/contributing.md) and [Building](docs/src/dev/building.md).

| Part | Language | Where |
|---|---|---|
| Phone app | Kotlin, Android 10 and later | [`android/`](android) |
| Desktop app, CLI and their library | Rust, for Linux and Windows | [`desktop/`](desktop) |
| Protocol and test vectors | Specification, JSON | [`protocol/`](protocol) |
| The documentation | Markdown, built with Starlight | [`docs/src/`](docs/src/index.md) |

To try release behaviour without a release, turn on **tester mode** in a dev build's Settings: it then behaves as a release, and can still be removed at once from Settings ([Building](docs/src/dev/building.md#tester-mode)).

## Follow the project

News is on Bluesky at [@quitlock.org](https://bsky.app/profile/quitlock.org). QuitLock is not on X (Twitter): an account there that says it is QuitLock is not official. Every real account is on [Official accounts](docs/src/socials/official-accounts.md).

## Licence

GPLv3. See [LICENSE](LICENSE).
