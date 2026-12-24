---
title: "Apps QuitLock allows and blocks"
description: "The apps QuitLock knows by name: its standard blocklist, the phone's own apps it never suspends, makers' plugins and app stores it lets in, and how to tell us about another."
---

> [!TIP]
> **In short:** besides your own lists in Settings, QuitLock knows some apps by name. It suspends the apps on its standard blocklist, which get around the DNS filter. It always lets the phone's own essential apps run, and lets in makers' plugins for watches and earbuds, and F-Droid. Found an app that gets around the filter, or one suspended that should not be? [Tell us](#tell-us-about-an-app).

These lists are part of QuitLock itself, the same on every phone. A new version can add to them; your own lists, in the desktop app's **Settings** ([The desktop app](desktop-app.md#settings)), come on top.

## The standard blocklist

Apps that get around the DNS filter, for example with a VPN, a proxy or a secure DNS of their own built in. Every armed phone suspends them, including ones installed before it was armed, whatever your settings say.

To use one anyway, add it to **Allowed apps**. That counts as loosening, so it waits out the delay, and in partner mode needs your partners first ([Everyday use](everyday.md)).

Most of them are proxy and tunnel apps, made to get around network filters. Their VPN modes cannot start on an armed phone, because QuitLock locks the VPN settings. A proxy they run on the phone without a VPN still could carry other apps' traffic past the filter.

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
| Pix-EzViewer | `com.perol.asdpl.play.pixivez.libre` for its F-Droid build, and `com.perol.asdpl.play.pixivez` | Its own secure DNS | After 1.0.0-rc3 |
| Pixiv-MultiPlatform | `top.kagg886.pmf` | Its own secure DNS, or a proxy, as a setting | After 1.0.0-rc3 |

The last two are apps for one site, Pixiv, which hosts adult content among other things. They look up addresses themselves, so the phone's DNS filter has no say in what they reach. Other Pixiv apps are not on the list: add them to **Blocked apps** if you want them suspended.

Each app on the list was checked and approved by the project owner before it was added.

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
- **An app suspended that should not be**, such as a part of a phone maker's app that stops something you need working: use the [Phone app bug](https://github.com/T342guy/Quitlock/issues/new?template=1-app-bug.yml) form, with the app's package name from the phone's checks screen (tap the self-check line on its main screen).

In the meantime, **Allowed apps** lets a suspended app run, after the delay.

## Adding an app to a list (technical)

Each list is in the phone app's code, in `android/core`: `StandardBlocklist.kt`, `Essentials.kt` and `Stores.kt`, with the phone's own apps in `AppRules.kt` ([Enforcement](../design/enforcement.md#app-rules)). A change adds the package there, with a comment saying why, and to the table on this page, in the same commit, and the next release carries it. Essentials and stores are matched by their signing certificate, read from the app as in [Platform facts](../dev/platform-facts.md), item 32.
