---
title: QuitLock
description: In the way of adult content. Out of the way of everything else. A free, open-source Android app that filters the whole phone and makes itself slow to remove.
template: splash
hero:
  tagline: In the way of adult content. Out of the way of everything else.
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
<a href="https://github.com/T342guy/Quitlock/blob/main/LICENSE"><img alt="Licence: GPLv3" src="https://img.shields.io/badge/licence-GPLv3-2f5bea"></a>
<a href="/dev/manual-checks"><img alt="Status: ready for use, may have issues" src="https://img.shields.io/badge/status-ready%20for%20use%2C%20may%20have%20issues-a86200"></a>
</div>

QuitLock is a free, open-source Android app that gets in the way of adult content and stays out of the way of everything else. It filters the whole phone, locks the filter in place, and makes itself slow to remove, so a decision made on impulse has hours to pass. It is not a perfect blocker and does not claim to be: it makes every way around it slow, visible and deliberate.

It runs on your own phone, with Android 10 or later. You set it up from a Windows or Linux computer, with the desktop app or the command-line tool.

> [!WARNING]
> **Ready for use, but may have issues.** QuitLock has been tested on Android emulators and on one real phone, a Samsung Galaxy S20 FE on Android 13, with dev builds ([Tested devices](guide/tested-devices.md)). What is still to be checked on real phones is in [Manual checks](dev/manual-checks.md). Until it has been tried more widely, use it on a phone you could wipe.

## In the way of adult content

- **A locked filter for the whole phone.** Every app looks up web addresses through a filtering DNS service that refuses adult sites, and the setting cannot be changed on the phone.
- **No easy way around it.** VPNs, proxies, and new users and profiles are blocked.
- **Browsers kept in line.** Chrome and Vivaldi keep SafeSearch on and private browsing off, and follow your own lists of blocked and allowed sites. Browsers QuitLock cannot configure are suspended, and so are apps from outside the Play Store and F-Droid ([Browsers](guide/browsers.md)).
- **Slow to loosen.** Any change that weakens protection, removing QuitLock included, waits 3 to 72 hours, with a countdown on the phone that anyone can cancel with one tap. A [partner](guide/partner.md), someone you trust, can be asked to approve such changes too.

## Out of the way of everything else

- **Your phone works as before.** Apps from the Play Store and F-Droid run as normal, apart from browsers QuitLock cannot configure, and there is nothing to tap day to day.
- **Nothing kept about you.** No account, no server, no monitoring. The phone keeps a history of changes to QuitLock itself, and nothing about what you browse or which apps you use.
- **Nothing hidden.** QuitLock is always visible on the phone and always shows whether it is on.
- **Stricter is instant.** A change that only tightens protection applies at once.
- **Always a way out.** You can always leave after the delay, even if you lose your key ([Leaving](guide/leaving.md)).

It is not a perfect blocker. A factory reset removes it, it does not filter what is shown inside apps it allows, and it does not protect your other devices. [Known limits](guide/limits.md) lists them all.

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
