---
title: QuitLock
description: In the way of adult content. Out of the way of everything else. A free, open-source Android app that filters the whole phone and makes itself slow to remove.
template: splash
head:
  - tag: title
    content: "QuitLock: free, open-source adult content filter for Android"
hero:
  title: In the way of adult content. Out of the way of everything else.
  tagline: A free, open-source Android app that filters the whole phone, locks the filter in place, and makes itself slow to remove.
  image:
    file: ./images/logo/padlock.svg
    alt: The QuitLock logo, a padlock in the shape of a cube
  actions:
    - text: Get started
      link: /guide/getting-started
      icon: right-arrow
    - text: Questions and answers
      link: /guide/faq
      variant: secondary
    - text: Source on GitHub
      link: https://github.com/T342guy/Quitlock
      variant: minimal
      icon: github
---

<div class="ql-facts">

- Android 10 or later
- Set up from Windows or Linux
- Free and open source (GPLv3)
- No account or server needed, no monitoring

</div>

> [!WARNING]
> **[Release preview](advisories/release-preview.md).** QuitLock is ready for use on phones. It is a preview because it is new: its stability is not yet known, and it may still have bugs. So far it has run on Android emulators and on two real phones, both Samsung: a Galaxy S20 FE on Android 13 and a Galaxy S25 Ultra on Android 17 ([Tested devices](guide/tested-devices.md)). Tried it on another phone? Please [tell us how it went](advisories/compatibility-reports.md).

<div class="ql-island">

## What it does

QuitLock makes your own phone a much harder place to find adult content, and keeps itself from being switched off or removed on impulse. It does not make leaving impossible: it makes leaving **slow**, so a decision made on impulse has hours to pass.

</div>

<div class="ql-pair">
<div class="ql-island ql-features">

### In the way of adult content

- <span class="ql-i shield"></span> **A filter for the whole phone**<br>Every app looks up web addresses through a filtering DNS service that refuses adult sites.
- <span class="ql-i lock"></span> **Locked in place**<br>The filter cannot be changed on the phone. VPNs, proxies and new users and profiles, the usual ways around a filter, are blocked.
- <span class="ql-i browser"></span> **Browsers kept in line**<br>Chrome and Vivaldi keep SafeSearch on and private browsing off, and follow your own lists of sites. Browsers QuitLock cannot configure are suspended ([Browsers](guide/browsers.md)).
- <span class="ql-i clock"></span> **Slow to loosen**<br>Any change that weakens protection, removing QuitLock included, waits 3 to 72 hours, with a countdown on the phone that anyone holding it can cancel at once.

</div>

<div class="ql-island ql-features">

### Out of the way of everything else

- <span class="ql-i phone"></span> **Your phone works as before**<br>Apps from the Play Store and F-Droid run as normal, and there is nothing to tap day to day. A change that only makes protection stricter applies at once.
- <span class="ql-i eye-off"></span> **Nothing kept about you**<br>No account, no server it needs, no monitoring. The phone keeps a history of changes to QuitLock itself, and nothing about what you browse or which apps you use.
- <span class="ql-i people"></span> **A partner, recommended**<br>Someone you trust approves every loosening change with you, and two or more are better still. They see the change, never how you use the phone ([Partners](guide/partner.md)).
- <span class="ql-i exit"></span> **Always a way out**<br>QuitLock is always visible and always shows whether it is on. You can always leave after the delay, even if you lose your key ([Leaving](guide/leaving.md)).

</div>

</div>

<div class="ql-island">

## How setting it up works

QuitLock is set up once, from a computer, over a USB cable. The desktop app walks you through it in a window, so no terminal is needed. Plan on about an hour the first time.

<div class="ql-steps">

1. **Install**<br>The QuitLock desktop app and Google's free adb tool, on a Windows or Linux computer.
2. **Connect**<br>Turn on USB debugging on the phone, and plug it in with a cable that carries data.
3. **Set up**<br>The desktop app makes your key, installs QuitLock and sends your settings.
4. **Arm**<br>Sign back in to your accounts, then open QuitLock on the phone and tap **Arm**.

</div>

[Getting started](guide/getting-started.md) goes through each step in detail, with what to check before you begin.

</div>

<div class="ql-island">

## What it does not do

QuitLock is not a perfect blocker, and does not claim to be. It makes every way around it slow, visible and deliberate. It does not protect your other devices, it does not filter what is shown inside apps it allows (such as social media), and a factory reset removes it. [Known limits](guide/limits.md) lists them all.

</div>

<div class="ql-island">

## Where to go next

<div class="ql-cards">
<a class="ql-card" href="/guide/getting-started"><strong>Getting started</strong><span>Step by step, from what you need to an armed phone, with the desktop app. In plain words; no terminal needed.</span></a>
<a class="ql-card" href="/guide/faq"><strong>Questions and answers</strong><span>Short answers to what people ask most: which phones, privacy, partners, and how to get out again.</span></a>
<a class="ql-card" href="/guide/glossary"><strong>Words explained</strong><span>Device owner, adb, armed, keys, recovery phrases and the rest, in plain language.</span></a>
<a class="ql-card" href="/guide/cli-reference"><strong>Comfortable with a terminal?</strong><span>The <code>quitlock</code> command does everything the desktop app does, and a little more.</span></a>
</div>

</div>

<div class="ql-island">

### For technical readers

<div class="ql-cards">
<a class="ql-card" href="/design/overview"><strong>How it works</strong><span>The design, the rules it never breaks, and every way around it in the threat model.</span></a>
<a class="ql-card" href="/protocol/bundles"><strong>Protocol</strong><span>Bundles, signatures and the connection format, for checking this client or writing another.</span></a>
<a class="ql-card" href="/dev/contributing"><strong>Development</strong><span>Building, testing, releasing, platform facts and the decisions behind them.</span></a>
</div>

</div>

<div class="ql-island">

QuitLock is free software under the GPLv3. The source code and the releases are on [GitHub](https://github.com/T342guy/Quitlock), and news is on Bluesky at [@quitlock.org](https://bsky.app/profile/quitlock.org). QuitLock is not on X (Twitter) ([Official accounts](socials/official-accounts.md)). To report a security problem, see the [security policy](https://github.com/T342guy/Quitlock/security/policy).

</div>
