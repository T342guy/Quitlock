---
title: "Words explained"
description: The words this guide uses, in plain language.
---

The words you will meet in this guide, in plain language. Technical readers will find the exact meanings in [How it works](../design/overview.md).

## About QuitLock

- **Commitment tool**: Something you set up now to hold you to a choice later. QuitLock does it by making every way out of it slow, so that a decision made on impulse has time to pass.
- **Armed**: QuitLock is switched on and enforcing its settings. Before you tap **Arm** on the phone, it is installed but changes nothing.
- **Delay** (or delay tier): How long a loosening change waits before it happens: 3, 12, 24 or 72 hours. You choose it in the settings. Making the delay shorter is itself a loosening change, so it waits out the old delay.
- **Countdown**: What the phone shows while a change waits out the delay. Anyone holding the phone can cancel it at once, with no password.
- **Loosening and tightening**: A change that makes protection weaker (allowing an app, removing a blocked site, a shorter delay, leaving) is *loosening*: it waits out the delay. A change that only makes it stronger is *tightening*: it happens at once.
- **Partner**: Someone you trust, such as a friend or family member, whose approval loosening changes also need. Optional, but recommended, and more than one is better still. See [Partners](partner.md).
- **Group, leader** (beta): A group can run a server of its own, QuitLock Circle, which you may join from your phone. Its leaders then see how QuitLock is doing there, suggest changes and, if they are your partners, approve yours from far away. See [A group's own server](group.md).
- **Solo mode and partner mode**: Solo mode means only you approve changes. Partner mode means a partner must approve them too.
- **Self-check**: QuitLock regularly checks that every protection is still in place, puts back anything that was changed, and shows the result on the phone.
- **Monitoring**: Recording, keeping or sending what someone does with their phone: the sites they visit or look up, what they search for or see, which apps they open, when and for how long, their messages and their location. QuitLock does none of it ([No monitoring](../design/invariants.md#no-monitoring)).
- **History**: The phone's list of changes made to QuitLock itself (armed, settings changed, an exit requested). It never records what you browse or which apps you use.

## Keys and passwords

- **Key**: A small file on your computer that proves a change really comes from you. It is locked with a PIN or password you choose. The phone accepts a change only if it was signed with your key. See [Keys, PINs and passwords](keys.md).
- **Recovery phrase**: 24 words, shown once when a key is made, that can rebuild the key on any computer. Write them on paper and keep them safe: anyone with them can act as you.
- **Phone PIN or password**: The PIN or password of your key, which your computer also gives the phone, so that you (or a partner) can approve some things on the phone without a computer. It is separate from the phone's own screen lock, which can [stand in for yours](keys.md#approving-with-your-screen-lock) if you turn that on.
- **Fingerprint**: A short code such as `266B 5A11 059C 338D` that identifies a key. Comparing fingerprints on the phone and the computer proves you have the right key.

## Android and the computer

- **Device owner**: A special role Android gives one app per phone, normally used by companies to manage work phones. It lets QuitLock lock settings and stop itself being uninstalled. Android allows it only on a phone with no accounts signed in, which is why setup asks you to sign out for a while.
- **adb** (Android Debug Bridge): A free tool from Google that lets a computer control an Android phone over USB. QuitLock uses it for setup. See [Installing](install.md).
- **USB debugging**: The phone setting that lets adb work. It lives in Android's hidden **Developer options**, which you unlock by tapping **Build number** seven times in Settings, About phone. QuitLock turns it off while armed, so nobody can use adb to get around it.
- **USB accessory**: On Linux, the way the computer talks to an armed phone without USB debugging. The first time, the phone asks which app to open: choose QuitLock and tick **Always**.
- **Local network**: The devices joined to the same Wi-Fi or router as yours. QuitLock can connect a computer to the phone within it, without a cable and without the internet, if you turn that on ([Without a cable](desktop-app.md#without-a-cable)).
- **DNS filter** (Private DNS): The phone looks up every web address through a DNS service. QuitLock points that lookup at a filter that refuses adult sites (Cloudflare's filter for families, unless you choose another), and locks the setting. A fallback filter, from another provider, takes over while the first does not answer.
- **VPN and proxy**: Services that route your internet through somewhere else. They are the usual way around a filter, so QuitLock blocks them.
- **Suspended app**: An app QuitLock has paused. Its icon is greyed out and it cannot open, but nothing is deleted. Browsers QuitLock cannot control, apps with a VPN, and apps from outside trusted stores are suspended.
- **Standard blocklist**: QuitLock's own list of apps that get around the DNS filter, suspended on every armed phone unless you add them to **Allowed apps** ([Apps QuitLock allows and blocks](app-lists.md)).
- **Supported browser**: A browser QuitLock can configure: for now Chrome and Vivaldi ([Browsers](browsers.md)).
- **Factory reset**: Wiping the phone back to how it came from the shop. It removes QuitLock along with everything else, and is the last-resort way out.

- **Beta**: A feature that works but is still being worked on. It may have bugs and may change. QuitLock marks one with a **Beta** tag.

## For terminal users

- **CLI**: The command-line program `quitlock`, typed in a terminal. It does everything the desktop app does, and a little more ([CLI reference](cli-reference.md)).
- **Bundle** (`.qlb` file): One signed change, such as new settings, an app update or an exit. Normally it is sent over the USB cable or Wi-Fi and you never see it; it can also be saved as a file and imported on the phone.
- **Config** (`quitlock.toml`): The settings file: the delay, the DNS filter, the app rules and the site lists ([Config](../design/config.md)).
- **Dev build and tester mode**: A build of QuitLock for testing, marked DEV, that can be removed at once. Not for real protection ([Building](../dev/building.md#tester-mode)).
