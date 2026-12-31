---
title: "Questions and answers"
description: Short answers to what people ask most about QuitLock, with links to the pages that go into detail.
---

> [!TIP]
> **In short:** QuitLock is free, works on Android 10 or later, is set up from a Windows or Linux computer, records nothing about how you use the phone, and can always be removed, after your delay. The answers below are short; each links to the page with the detail.

Your question not here? See [the last section](#your-question-is-not-here).

## About QuitLock

### What does QuitLock do?

It makes your own Android phone a much harder place to find adult content, and makes itself slow to remove. It filters the whole phone through a DNS filter, locks that filter in place, keeps Chrome and Vivaldi in line, and makes any change that weakens protection wait 3 to 72 hours, with a countdown anyone can cancel ([Getting started](getting-started.md)).

### Is it free?

Yes. QuitLock is free and open-source software under the GPLv3. There is no account, no subscription, no advertising, and no server that it needs. The phone app sends nothing anywhere, unless you join [your group's own server](group.md), a beta feature; the computer goes online only to download a QuitLock release from GitHub and to check that a DNS filter answers.

### Who is it for?

For your own phone, set up by you, for yourself. It is not made for watching someone else's phone: it is always visible, it records nothing about how the phone is used, and whoever holds the phone can always leave after the delay.

### How is QuitLock different from other blockers?

Most blocking apps from an app store can be switched off or uninstalled in seconds, which is exactly what an impulse reaches for. QuitLock works differently:

- **It is the phone's "device owner".** Android gives one app per phone special powers to manage it, as companies do with work phones. QuitLock uses them to lock its settings and to stop Android's normal uninstall.
- **The protection is set in Android itself:** the phone's own DNS setting and its browser policies, not a switch inside an app.
- **Changes come from your computer,** signed with a key kept there, so the phone alone is not enough to weaken anything quickly.
- **It is open source,** so anyone can read exactly what it does.

### Is it a perfect blocker?

No, and it does not claim to be. It makes every way around it slow, visible and deliberate. A factory reset removes it, it does not filter what is shown inside apps it allows, and it does not protect your other devices. [Known limits](limits.md) lists every gap.

### Does QuitLock see what I do?

No. It records nothing about what you browse or which apps you use. The phone keeps a history of changes to QuitLock itself, such as "armed" or "settings changed". An app appears in it only when QuitLock acts on it, for example when it suspends a browser. While the phone is unlocked and connected to a computer, the desktop app there can read QuitLock's settings, that history and which apps are installed, so that you can choose apps by name. Nothing else leaves the phone unless you copy it out yourself, or choose to join [a group's own server](group.md#what-the-group-can-see), which is shown QuitLock's settings and that history.

## Phones and computers

### Which phones does it work on?

Android phones with Android 10 or later. So far it has run on Android emulators and on two real phones, both Samsung: a Galaxy S20 FE on Android 13 and a Galaxy S25 Ultra on Android 17 ([Tested devices](tested-devices.md)). Phone makers change Android's device-owner features in small ways, so on any other phone, treat setup as a first test, on a phone you could wipe. Whatever happens, please [tell us how it went](../advisories/compatibility-reports.md).

### Does it work on an iPhone, an iPad or a computer?

No. QuitLock is made for Android phones only. Computers, tablets, consoles and other phones need protection of their own.

### Do I need to root my phone?

No. QuitLock uses device owner, a standard Android feature for managed phones, set up from a computer over USB. There is no rooting and no unlocking of the phone's bootloader.

### Which computers can I set it up from?

Windows or Linux, on an ordinary 64-bit PC. There is no version for Mac. Setup from Linux has been tested on a real phone; setup from Windows has not yet ([Tested devices](tested-devices.md)).

### Can I install it from the Play Store?

No. On a phone that is already in use, Android lets an app become device owner only from a computer, over USB, while the phone has no accounts; an app from the Play Store cannot do it for itself. So QuitLock is published on [GitHub](https://github.com/T342guy/Quitlock/releases), and setup installs it on the phone for you ([Installing](install.md)).

### Can I connect without a cable?

Yes, once the phone is set up. Turn on **Connect over Wi-Fi** on the phone (QuitLock's **Settings**, **Extras**), set the computer up for it once over a cable, and from then on open QuitLock on the phone while both are on the same network. Nobody else on the network gets an answer from the phone, and nothing goes over the internet ([Without a cable](desktop-app.md#without-a-cable)).

### Do I need the computer after setup?

Not day to day: QuitLock simply runs. To change a setting, you connect the phone and use the desktop app, or propose the change on the phone and approve it with your phone PIN or password ([Everyday use](everyday.md)). Leaving never depends on the computer: an exit can be requested on the phone itself.

## Setting it up

### Why do I have to remove my accounts?

It is Android's rule: an app can become device owner only on a phone with no accounts and no extra users or profiles. Removing an account from the phone does not close or delete it. You sign back in once setup is done, so make sure you know your passwords and have a way through two-step verification first ([Getting started](getting-started.md#before-you-begin)).

### Will setup wipe my phone?

No. Your apps, photos and files stay. Setup does remove extra users and profiles, such as a work profile, Samsung's Secure Folder or a guest, after asking, and everything inside them is deleted. Back up the phone anyway: QuitLock is new software.

### How long does setup take?

About an hour the first time, most of it reading and tapping through Android's settings.

### Is it safe to turn on USB debugging?

USB debugging lets a computer control the phone over a cable, and only a computer you allowed on the phone can use it. Once armed, QuitLock keeps USB debugging off, so nobody can use it to get around QuitLock. When a computer needs it later, you turn it on from QuitLock for at most 5 minutes ([Everyday use](everyday.md#reaching-the-phone)).

### What if setup stops halfway?

Run it again. If the phone says **Almost set up**, QuitLock is installed but your key and settings never arrived; setup carries on from there ([Troubleshooting](troubleshooting.md#the-phone-says-almost-set-up)).

### Can I try it before I commit?

Yes. After setup, nothing is enforced until you tap **Arm**, and until then QuitLock can be removed at once from **Leave or recover**. You can also [try partner mode yourself](partner.md#trying-it-yourself-first) before asking anyone.

## Living with it

### Why is my search engine blocked?

Because nothing can hold it to its safe results. QuitLock can lock SafeSearch on Google, and the DNS filter does so for Google, Bing and DuckDuckGo. Most other search engines can show adult pictures from their own address, where the filter cannot tell them apart, so Chrome and Vivaldi refuse them while SafeSearch is on. Choose another search engine in the browser's settings, or allow this one, after the delay ([Sites QuitLock blocks](browsers.md#sites-quitlock-blocks)).

### Will my apps still work?

Yes. Apps from the Play Store and F-Droid run as normal. With the recommended settings, apps installed from anywhere else are suspended, and so are browsers QuitLock cannot configure and apps with a VPN, which includes some security apps and password managers ([Apps with a VPN](app-lists.md#apps-with-a-vpn)). A suspended app is paused, not deleted, and you can allow it; like any loosening change, that waits out the delay ([Everyday use](everyday.md#apps-that-were-suspended)).

### Which browsers can I use?

Chrome and Vivaldi. QuitLock keeps SafeSearch on and private browsing off in them, blocks [search engines that cannot be held to SafeSearch](browsers.md#sites-quitlock-blocks), and applies your lists of sites. Other browsers, including Samsung Internet and Firefox, are suspended, because they cannot be configured and some go around the filter ([Browsers](browsers.md)).

### Does it filter social media and video apps?

Partly. The DNS filter works for every app, so an adult site does not load anywhere. But what an app shows from its own servers, such as posts and videos inside a social media app, is not filtered. If a service is a problem for you, block all of it: **Block a service** in Settings does that for X, Bluesky, Reddit, Tumblr and Pixiv, and **Blocked apps** for any other app. [Content inside apps](content-in-apps.md) says what is known about each.

### Does it block AI chat sites?

Not all of them. The default DNS filter lets many role-play chat sites through. You can add a site to **Blocked sites**, which applies at once, or change to a DNS filter that refuses more of them ([Content inside apps](content-in-apps.md#ai-chat-sites)).

### Does the filter work on Wi-Fi and mobile data?

QuitLock sets Android's Private DNS for the whole phone, not for one network. On a network that blocks the kind of lookup it uses (DNS over TLS), the phone has no internet until it leaves that network: the filter fails closed rather than open ([Known limits](limits.md)).

### What if the filter service stops working?

The phone switches to the fallback filter, from another provider, while the first does not answer, and back as soon as it answers again. The recommended settings have one: Cloudflare's filter for families, with CleanBrowsing's adult filter as the fallback. Only when both are down, or there is no fallback, does an armed phone have no working internet until one is back, or until you switch to another. Switching counts as loosening, so it waits out the delay ([Known limits](limits.md)).

### Can I make it stricter later?

Yes, at any time, and a change that only makes protection stricter applies at once: a longer delay, a blocked app, a blocked site ([Everyday use](everyday.md#changing-a-setting)).

### How do I update QuitLock?

From the desktop app: **Phone**, then **Update from GitHub…**. It installs at once, armed or not; only a phone still on version 1.0.0-rc1 makes it wait out the delay ([Everyday use](everyday.md#updating-the-app)).

## Delays and partners

### What happens while a change waits?

The phone shows a countdown with what the change is. It keeps counting through restarts, and changing the phone's clock does not shorten it. **Cancel this change** asks once and stops it, with no password, if you change your mind. Only one change can count down at a time.

### Can the delay be skipped in an emergency?

No: that is the point of it. QuitLock does not stop calls, messages, maps or any other app you allowed, so day-to-day use of the phone never needs it gone at once. With partners, you can choose a rule that lets enough of you together make a change apply at once; it is off unless you turn it on ([Partners](partner.md#several-partners)).

### Can I shorten the delay?

Yes, but making the delay shorter is itself a loosening change, so it waits out the delay you have now.

### Do I need a partner?

No, but it is recommended. A partner is someone you trust, such as a friend or family member, who must approve loosening changes with you, so a decision made on impulse cannot go through on your own. At least one is recommended, and more than one is better still: if one partner is away, another can approve. You can add partners at any time ([Partners](partner.md#why-a-partner-and-how-many)).

### What does my partner see?

The change they are asked to approve, in plain words. Never what you browse or which apps you use: the phone does not record that. When you plug your phone into their computer, the desktop app there can also read QuitLock's settings and history, and which apps are installed. If you join your group's own server, its leaders also see QuitLock's settings and history ([What the group can see](group.md#what-the-group-can-see)).

### Can my partner approve from far away?

Yes, in two ways: with a file you send each other ([Partners](partner.md#approving)), or, if your group runs a server of its own, on its website ([A group's own server](group.md), a beta feature).

### What if my partner is no longer around?

You are never stuck. With more than one partner and the default rule, another partner can approve removing the one who is gone ([Partners](partner.md#removing-a-partner)). Otherwise, on the phone, **Leave or recover**, then **Pair a new key**, replaces every key on the phone with a new one of yours. With a partner, this one step waits at least 72 hours (your delay, if that is longer), so a partner cannot be dropped on impulse either ([Leaving](leaving.md#armed-and-the-key-is-lost)).

## Getting out

### Can I remove QuitLock?

Always. Before it is armed, at once: **Leave or recover**, then **Remove now**. Once armed, request an exit (on the phone, or in the desktop app), wait out the delay, and confirm the uninstall. With a partner, they approve the exit first ([Leaving](leaving.md)).

### I lost my computer, or my key.

Rebuild the key on any computer from its 24-word recovery phrase: in the desktop app, **People**, then **Restore from a recovery phrase**. Without the phrase, tap **Pair a new key** on the phone and make a new key; protection stays on, and leaving still waits out the delay ([Keys, PINs and passwords](keys.md#lost-key)).

### I forgot my PIN or password.

Your phone PIN or password is your key's, so both are forgotten. Restore the key from its recovery phrase under a new one, then send the new one to the phone from **People** ([Keys, PINs and passwords](keys.md#forgotten-phone-pin-or-password)).

### What does a factory reset do?

It wipes the phone and removes QuitLock with everything else. QuitLock does not try to stop it: it is the last way out. Back up first, and know your Google account password, which the phone may ask for after a reset ([A factory reset, the last resort](emergencies.md#a-factory-reset-the-last-resort)).

### What if something goes badly wrong?

You are not trapped: protection stays on, and a way out always remains. Save what you can first, then try the ways out in order, and leave a factory reset for last ([When something goes badly wrong](emergencies.md)).

### Does removing QuitLock put my phone back as it was?

Almost. Before it uninstalls, QuitLock releases every app it suspended, clears the browser settings, returns Private DNS to automatic and lifts every restriction it set. Automatic date and time stays on, and USB debugging stays as it is, for you to change if you want. Its history of changes goes with it, so save a copy first if you want to keep it ([Leaving](leaving.md#what-removal-undoes-and-what-it-leaves)).

## Trust and help

### Is QuitLock safe to use?

It is ready for use, as a [release preview](../advisories/release-preview.md): it is new, so its stability is not yet known, and it may still have bugs. Getting out is guaranteed: QuitLock is stable enough to let you out after the delay, and a bug that ever stopped that would be fixed as soon as possible. It is built around rules it never breaks, among them: loosening always waits out the delay, whoever holds the phone can always get out, nothing is hidden, and nothing is monitored ([Invariants](../design/invariants.md)).

### Can I check what it does?

Yes. All of the code is on [GitHub](https://github.com/T342guy/Quitlock). Each release comes with checksums, and can be checked down to rebuilding it from the source ([Releasing](../dev/releasing.md)).

### How do I report a problem?

Open an issue on [GitHub](https://github.com/T342guy/Quitlock/issues/new/choose) and pick the form that fits. For a problem on the phone, attach its app log: in QuitLock, **Settings**, then **App log** under **Save a copy**. It says which phone you have and names apps QuitLock checked, but holds nothing about what you browse ([The phone app](phone-app.md#settings)).

A way to disarm or remove an armed QuitLock early is a security problem: please report it privately, as the [security policy](https://github.com/T342guy/Quitlock/security/policy) says, never in a public issue.

### Is QuitLock on X (Twitter)?

No. QuitLock's one social media account is on Bluesky, as [@quitlock.org](https://bsky.app/profile/quitlock.org). An account on X, or anywhere else, that says it is QuitLock is not official: do not follow its links or install anything it offers. [Official accounts](../socials/official-accounts.md) lists every real one, and says how to tell.

### Your question is not here

Ask it with the **Documentation** form on [GitHub](https://github.com/T342guy/Quitlock/issues/new/choose), choosing "Missing". Questions that come up more than once are added to this page.

## From the command line

### Can I do all of this from a terminal?

Yes. The `quitlock` command does everything the desktop app does, and a little more, such as a live view of the phone (`quitlock dash`) and writing a change to a file instead of sending it. Start with `quitlock setup`, and see the [CLI reference](cli-reference.md).

### Where are my keys kept?

In `%APPDATA%\quitlock\keys` on Windows and `~/.config/quitlock/keys` on Linux, or wherever `QUITLOCK_KEY_DIR` points. The desktop app and the CLI share them. Each file is encrypted under its key's PIN or password ([Keys, PINs and passwords](keys.md#from-the-command-line)).
