---
title: "Known limits"
description: "What QuitLock does not stop, in plain words: a factory reset removes it, what allowed apps show is not filtered, and other devices are not covered."
---

> [!TIP]
> **In short:** QuitLock makes every way out slow, visible and deliberate, not impossible. A factory reset removes it, it does not filter what is shown inside apps it allows, and it does not protect your other devices.

Each limit, in plain words:

- **A factory reset**, from Settings or from recovery mode, removes QuitLock and wipes the phone.
- **Allow USB debugging** turns USB debugging on for at most 5 minutes. It is opened only on the phone, logged and followed by a self-check, but it is a window. On Linux the computer uses the USB accessory instead and USB debugging stays off. On Windows a cable needs USB debugging for now; [Wi-Fi](desktop-app.md#without-a-cable), which is new, does not.
- **Content inside apps that are not suspended** (social and messaging apps) is not filtered by QuitLock. What has been seen so far, app by app, is in [Content inside apps](content-in-apps.md).
- **The DNS filter knows only the sites on its provider's list.** Newer kinds of site can be missing from it: the default filter lets many AI role-play chat sites through ([Content inside apps](content-in-apps.md#ai-chat-sites)).
- **Browser detection** finds apps that open web links, show web pages inside other apps or contain a browser's engine ([Browsers](browsers.md)). An app that shows web pages and gives no sign of it is not recognised as a browser.
- **An app with its own secure DNS, or with a whole other system inside,** such as a Linux desktop, can reach what the DNS filter blocks. QuitLock suspends the ones it knows by name ([the standard blocklist](app-lists.md#the-standard-blocklist)) and does not recognise others.
- **Apps already installed when you arm** are left alone unless you block them (**Blocked apps** in Settings), with three exceptions: unsupported browsers, even one that came with the phone ([Browsers](browsers.md)), apps with a VPN, and the apps on QuitLock's own blocklist ([Apps QuitLock allows and blocks](app-lists.md)).
- **A VPN app that came with the phone** is not suspended. On Android 12 and later it cannot connect; on Android 10 and 11 one you approved before arming still can.
- **An unsupported browser you allow** (under **Allowed browsers** in Settings) is filtered by DNS only, and not at all if it has its own VPN or proxy, such as one with Tor.
- **An app installed while QuitLock's process is not running** may run for up to about 15 minutes before it is suspended.
- **QuitLock's list of search engines, web proxies and web archives is not complete.** It names the well-known ones ([Sites QuitLock blocks](browsers.md#sites-quitlock-blocks)). Small, new and private ones still open, and some search engines are programs that anyone can run on a server of their own.
- **Your own Blocked sites apply only inside supported browsers** ([Browsers](browsers.md)), not to web pages that open inside other apps, where only the DNS filter and QuitLock's own list apply. An **Allowed sites** entry cannot unblock a domain the DNS provider blocks.
- **Other devices** are unaffected.
- **Becoming device owner** requires temporarily removing accounts, and permanently removing extra users and profiles such as Samsung Secure Folder.
- **DNS filtering fails closed:** on a network that blocks DNS over TLS, the phone has no internet until it leaves that network. Arming checks that the DNS host works, so the phone must be online to arm.
- **If the DNS provider stops working,** for an outage or because it closes or moves, the phone switches to the fallback filter, from another provider, which can take up to about 15 minutes. With both down, or no fallback set, an armed phone has no internet, the same way. The defaults are Cloudflare's filter for families, with CleanBrowsing's adult filter as the fallback. Moving to another DNS filter always counts as loosening, so it waits out the delay, and in partner mode it needs your partners' approval. Choose a provider you trust to stay up.
- **Supported browsers never use a proxy.** QuitLock tells them to connect directly, so a proxy cannot carry them around the filter. On a network that only works through a proxy (some workplaces and schools), web pages in those browsers will not load there.
- **Arming needs a supported browser,** for now Chrome or Vivaldi, since every other browser is suspended.
- **A remote partner cannot see the phone,** so they cannot be sure the key enrolled as "partner" is theirs until they check the phone in person once.
- **If you join a group's own server** (beta), its leaders and whoever runs it can read QuitLock's settings, its history and the phone's model and condition. They never see what you browse or which apps you use ([What the group can see](group.md#what-the-group-can-see)).
- **A phone PIN or password is only as private as the moment it is typed:** someone watching the screen learns it, and so can the phone's keyboard app, if it is one made to record typing. A partner who would rather not type theirs on your phone can approve from their own computer ([Partners](partner.md#approving)). The approval screen keeps screenshots and accessibility services out, and hides what is typed from screen readers too.
- **If you let your screen lock approve, anyone who can unlock the phone can approve as you** ([Approving with your screen lock](keys.md#approving-with-your-screen-lock)). It is off unless you turn it on.
- **Anyone with a recovery phrase can sign as that person.** It belongs on paper or in a password manager, never in a photo or a chat.

The [threat model](../design/threat-model.md) goes through each way out in detail.
