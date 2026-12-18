---
title: QuitLock
description: A commitment tool for Android that makes leaving slow, visible and deliberate.
template: splash
hero:
  tagline: A commitment tool for Android that makes leaving slow, visible and deliberate.
  image:
    file: ./images/logo.svg
  actions:
    - text: Get started
      link: /guide/getting-started
      icon: right-arrow
    - text: Install
      link: /guide/install
      variant: minimal
---

<div class="ql-badges">
<a href="https://github.com/T342guy/Quitlock/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/T342guy/Quitlock/actions/workflows/ci.yml/badge.svg?branch=main"></a>
<a href="https://github.com/T342guy/Quitlock/actions/workflows/codeql.yml"><img alt="CodeQL" src="https://github.com/T342guy/Quitlock/actions/workflows/codeql.yml/badge.svg?branch=main"></a>
<a href="https://github.com/T342guy/Quitlock/blob/main/LICENSE"><img alt="Licence: GPLv3" src="https://img.shields.io/badge/licence-GPLv3-2f5bea"></a>
<a href="/guide/tested-devices"><img alt="Android 10 and later" src="https://img.shields.io/badge/Android-10%2B-3DDC84?logo=android&amp;logoColor=white"></a>
<a href="/guide/install"><img alt="Desktop app and CLI for Linux and Windows" src="https://img.shields.io/badge/desktop-Linux%20%7C%20Windows-14171C?logo=rust&amp;logoColor=white"></a>
<a href="/guide/tested-devices"><img alt="Tested on a Galaxy S20 FE" src="https://img.shields.io/badge/tested%20on-Galaxy%20S20%20FE-1a8754"></a>
<a href="/dev/manual-checks"><img alt="Status: ready for use, may have issues" src="https://img.shields.io/badge/status-ready%20for%20use%2C%20may%20have%20issues-a86200"></a>
</div>

QuitLock is an open-source commitment tool that gets in the way of adult content and stays out of the way of everything else. An Android app, set up as **device owner**, blocks most adult content and makes its own removal slow. A desktop app and a command-line tool for Linux and Windows set it up and authorise changes over a USB cable.

> [!WARNING]
> **Ready for use, but may have issues.** QuitLock has been tested on Android emulators and on one real phone, with a dev build ([Tested devices](guide/tested-devices.md)). What is still to be checked on real phones is in [Manual checks](dev/manual-checks.md). Until it has been tried more widely, use it on a phone you could wipe.

## What it is and is not

QuitLock is for someone restricting their own phone. The person it guards against is you, acting on impulse, holding both the phone and the computer. It does not try to be unbreakable; it tries to make every way out slow, visible and deliberate.

- **No server, no account, no network protocol.** The app's own code never opens a network connection. It holds the internet permission only because Android's call for setting Private DNS tests the DNS server from inside the app. The only network use anywhere is on the computer: downloading an app update from GitHub when you ask for it, and checking that a DNS filter you chose answers before the phone is told to use it.
- **No monitoring.** It never records what you browse or which apps you use. The phone keeps a history of changes to QuitLock itself, and nothing else.
- **No stealth.** The app is always visible and always shows whether it is armed.
- **You can always get out.** With your key, `quitlock exit request` removes QuitLock after the delay. Without it, "Pair a new key" on the phone lets you enrol a new key, which can then do the same.

## What it does, once armed

- Locks Private DNS to a filtering DNS provider, and blocks VPNs, proxies and other users.
- Keeps SafeSearch on and incognito off in Chrome and other supported browsers, applies domain block and allow lists there, and suspends browsers it cannot configure ([Browsers](guide/browsers.md)).
- Suspends apps installed from outside trusted stores, and new browsers.
- Makes every loosening change (a looser config, an update, an exit) wait out a delay of 3 to 72 hours, shown on the phone with a countdown anyone can cancel.
- With a **partner**, needs their approval as well.

## Where to start

<div class="ql-cards">
<a class="ql-card" href="/guide/getting-started"><strong>New to QuitLock? Start here</strong><span>What it does, whether it suits you, and how to set it up with the desktop app, in plain words. No terminal needed.</span></a>
<a class="ql-card" href="/guide/cli-reference"><strong>Comfortable with a terminal?</strong><span>The <code>quitlock</code> command does everything the desktop app does, and a little more.</span></a>
</div>

## This book

<div class="ql-cards">
<a class="ql-card" href="/guide/glossary"><strong>Words explained</strong><span>Device owner, adb, armed, keys, recovery phrases and the rest, in plain language.</span></a>
<a class="ql-card" href="/design/overview"><strong>How it works <em>(technical)</em></strong><span>The design, the rules it never breaks, and every way around it in the threat model.</span></a>
<a class="ql-card" href="/protocol/bundles"><strong>Protocol <em>(technical)</em></strong><span>Bundles, signatures and the connection format, for checking this client or writing another.</span></a>
<a class="ql-card" href="/dev/contributing"><strong>Development <em>(technical)</em></strong><span>Building, testing, releasing, platform facts and the decisions behind it.</span></a>
</div>

QuitLock is free software under the GPLv3; to report a security problem, see the [security policy](https://github.com/T342guy/Quitlock/security/policy).
