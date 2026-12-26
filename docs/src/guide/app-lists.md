---
title: "Apps QuitLock allows and blocks"
description: "Which apps QuitLock suspends or lets run by itself: apps with a VPN, its standard blocklist, the phone's own apps, makers' plugins and app stores, and how to tell us about another."
---

> [!TIP]
> **In short:** besides your own lists in Settings, QuitLock suspends every app with a VPN, and the apps on its standard blocklist, which get around the DNS filter. It always lets the phone's own essential apps run, and lets in makers' plugins for watches and earbuds, and F-Droid. Found an app that gets around the filter, or one suspended that should not be? [Tell us](#tell-us-about-an-app).

These rules and lists are part of QuitLock itself, the same on every phone. A new version can add to them; your own lists, in the desktop app's **Settings** ([The desktop app](desktop-app.md#settings)), come on top.

## Apps with a VPN

A VPN carries the phone's traffic through an app, which can take it around the DNS filter. So an armed phone suspends every app that has one, including one installed before it was armed. That covers VPN services, apps that change the DNS server (such as Cloudflare's 1.1.1.1), and firewalls and ad blockers that work as a VPN. Versions up to 1.0.0-rc4 only lock Android's VPN settings, which keeps most of these apps from connecting.

**Some apps have a VPN beside what you use them for,** such as security apps and a few password managers. They are suspended too, all of the app and not just its VPN. Before you arm, the **Arm** screen names every app it will suspend.

To use such an app, [allow it](#allowing-one-anyway). Do that before arming if you can, while there is no delay. Its VPN still cannot connect on Android 12 and later, because Android's VPN settings are locked, but the rest of the app works.

Left alone are the apps that came with the phone, and browsers, which have [rules of their own](browsers.md).

## The standard blocklist

Apps that get around the DNS filter, for example with a VPN, a proxy, a secure DNS of their own or a whole other system built in. Every armed phone suspends them, including ones installed before it was armed, whatever your settings say.

They are of three kinds:

- **Proxy and tunnel apps,** made to get around network filters. Most have a VPN, so the rule above covers them as well; they are named here because a proxy they run on the phone without a VPN could carry other apps' traffic past the filter too.
- **Apps with a secure DNS of their own** that load from sites with adult content among other things. They look up addresses themselves, so the phone's DNS filter has no say in what they reach.
- **A whole other system inside an app,** such as a Linux desktop or a second Android. It can have a browser of its own that QuitLock cannot see, with any DNS.

| App | Package | Why | Since |
|---|---|---|---|
| Orbot | `org.torproject.android` | Tor, with a proxy and no VPN in its Power User Mode | 1.0.0-rc3 |
| Psiphon | `com.psiphon3` | A tunnel, with a browser of its own | 1.0.0-rc3 |
| v2rayNG | `com.v2ray.ang`, and `com.v2ray.ang.fdroid` for its F-Droid build | A "Proxy only" mode | 1.0.0-rc3 |
| Shadowsocks | `com.github.shadowsocks` | A "Proxy only" mode | 1.0.0-rc3 |
| Clash Meta | `com.github.metacubex.clash.meta` | A proxy client | 1.0.0-rc3 |
| sing-box | `io.nekohasekai.sfa` | A proxy client | 1.0.0-rc3 |
| Hiddify | `app.hiddify.com` | A proxy client | 1.0.0-rc3 |
| NekoBox | `moe.nb4a` | A proxy client | 1.0.0-rc3 |
| InviZible Pro | `pan.alexander.tordnscrypt.gp` | Tor and I2P, with proxies | 1.0.0-rc5 |
| Rakkyo | `org.mhatta.rakkyo` | A proxy through Tor, without a VPN | 1.0.0-rc5 |
| DPI Tunnel v2 | `ru.evgeniy.dpitunnelcli` | A proxy with its own DNS, without a VPN. Its page says it needs a rooted phone | 1.0.0-rc5 |
| Pix-EzViewer | `com.perol.asdpl.play.pixivez.libre` for its F-Droid build, and `com.perol.asdpl.play.pixivez` | Its own secure DNS | 1.0.0-rc4 |
| Pixiv-MultiPlatform | `top.kagg886.pmf` | Its own secure DNS, or a proxy, as a setting | 1.0.0-rc4 |
| PiPixiv | `com.mrl.pixiv` | Its own secure DNS, as a setting | 1.0.0-rc5 |
| Kahon | `com.amanoteam.kahon` | A comic reader with its own secure DNS, as a setting | 1.0.0-rc5 |
| Taison | `com.gent8.taison` | The same | 1.0.0-rc5 |
| Futon | `io.github.landwarderer.futon` | The same | 1.0.0-rc5 |
| Usagi | `org.draken.usagi` | The same, and a tunnel | 1.0.0-rc5 |
| DropSauce | `org.haziffe.dropsauce` | The same | 1.0.0-rc5 |
| Torrent Search | `com.prajwalch.torrentsearch` | Its own secure DNS, as a setting | 1.0.0-rc5 |
| Virtual Master | `com.clone.android.dual.space` | A second Android on the phone | 1.0.0-rc5 |
| Redfinger | `com.redfinger.global` | A second Android, on a server | 1.0.0-rc5 |
| UserLAnd | `tech.ula` | A Linux desktop | 1.0.0-rc5 |
| Complete Linux Installer | `com.devwithzachary.completelinuxinstaller` | A Linux desktop | 1.0.0-rc5 |
| FluxLinux | `com.ivarna.fluxlinux` | A Linux desktop | 1.0.0-rc5 |
| Limbo x86 PC Emulator | `com.limbo.emu.main` | A whole PC | 1.0.0-rc5 |
| ThothTerm | `com.thothterm.arch`, `com.thothterm.debian`, `com.thothterm.security` and `com.thothterm.ubuntu` | A Linux system, one for each version of the app | 1.0.0-rc5 |

Reading comics or drawing is not why an app is on the list: other comic readers and other Pixiv apps are not. Add them to **Blocked apps** if you want them suspended. If you use one of the Linux apps for your work, [allow it](#allowing-one-anyway) before you update or arm. The apps new in 1.0.0-rc5 were picked from their store pages and their code; none has been tried on a phone with QuitLock yet.

Each app on the list was checked and approved by the project owner before it was added. Browsers with Tor or a proxy of their own are listed under [Browsers](browsers.md#at-a-glance).

## Allowing one anyway

- **Before arming:** on the phone, open **Settings**, then **Propose a change** and **Choose apps…**, and tick the app under **Allow** ([Choosing apps](phone-app.md#choosing-apps)). Or use **Choose apps…** in the desktop app. It applies at once.
- **On an armed phone:** tap **Allow** next to the app under **Checks and apps**, or add it to **Allowed apps** in the desktop app's Settings. That counts as loosening, so it waits out the delay, and in partner mode needs your partners first ([Everyday use](everyday.md)).

## Apps that always run

### The phone's own apps

QuitLock never suspends what the phone needs to be unlocked and used, even if your own blocklist names it ([The phone stays usable](../design/invariants.md#the-phone-stays-usable)):

- Settings, the system screens, the phone and emergency apps, the permission screens and the app installer, when they came with the phone: `android`, `com.android.systemui`, `com.android.settings`, `com.android.phone`, `com.android.server.telecom`, `com.android.providers.telephony`, `com.android.emergency`, `com.google.android.emergency`, `com.android.permissioncontroller`, `com.google.android.permissioncontroller`, `com.android.packageinstaller` and `com.google.android.packageinstaller`;
- the keyboard, home screen, dialer and messaging app, when they came with the phone or were there before arming;
- the last keyboard, home screen, dialer or messaging app that would be left, whatever it is.

### Plugins for watches and earbuds

Pairing a watch or earbuds can make the phone maker's app install a plugin for it. QuitLock lets these in however your install setting is, because otherwise the watch or earbuds stop working. The app's signature decides, not its name, which another app could take:

| Plugin | Package |
|---|---|
| Galaxy Watch7 | `com.samsung.wearable.watch7plugin` |
| Galaxy Buds | `com.samsung.accessory.paranmgr` |
| Any other app signed by Samsung and installed by one of Samsung's own apps | |

Your blocklists still apply to them.

### App stores

With installs limited to trusted app stores (the recommended setting), apps from the Play Store and F-Droid run. F-Droid itself has to come from its web site, so QuitLock lets it run when its signature is F-Droid's (`org.fdroid.fdroid`). Another store has to go on **Allowed apps**.

### Browsers

Which browsers QuitLock can configure, and which it suspends, is on its own page: [Browsers](browsers.md).

## Tell us about an app

- **An app that gets around the filter**, so it could go on the standard blocklist: use the [A way around a block](https://github.com/T342guy/Quitlock/issues/new?template=4-way-around.yml) form. Say what the app is, its package name if you can find it, and what it lets through.
- **An app suspended that should not be**, such as one taken for a browser that is none, or a part of a phone maker's app that stops something you need working: use the [Phone app bug](https://github.com/T342guy/Quitlock/issues/new?template=1-app-bug.yml) form, with the app's package name from the phone's checks screen (tap the self-check line on its main screen).

In the meantime, **Allowed apps** lets a suspended app run, after the delay.

## Adding an app to a list (technical)

How a VPN or a browser is recognised is in `AppSigns.kt`, in `android/core` ([Enforcement](../design/enforcement.md#app-rules)). Each list is in the phone app's code there too: `StandardBlocklist.kt`, `Essentials.kt` and `Stores.kt`, with the phone's own apps in `AppRules.kt` ([Enforcement](../design/enforcement.md#app-rules)). A change adds the package there, with a comment saying why, and to the table on this page, in the same commit, and the next release carries it. Essentials and stores are matched by their signing certificate, read from the app as in [Platform facts](../dev/platform-facts.md), item 32.
