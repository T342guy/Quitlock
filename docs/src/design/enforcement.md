---
title: "Enforcement"
description: "What an armed phone enforces, and how: the DNS filter, restrictions set at arming, browsers, app rules, the self-check, and teardown."
---

What an armed phone enforces, and how. Android 10 (API 29) is the minimum; the app targets the current SDK.

## DNS

- Private DNS is set with `DevicePolicyManager.setGlobalPrivateDnsModeSpecifiedHost`, off the main thread, with its result code checked, and locked with `DISALLOW_CONFIG_PRIVATE_DNS`.
- The default host is `family.cloudflare-dns.com`, Cloudflare's filter for families: adult sites and malware blocked, SafeSearch enforced on Google, Bing and DuckDuckGo. The default fallback is `adult-filter-dns.cleanbrowsing.org`, CleanBrowsing's adult filter. Neither blocks Reddit or puts YouTube in Restricted Mode, as CleanBrowsing's Family filter, the default up to 1.0.0-rc2, did ([Platform facts](../dev/platform-facts.md), item 34). The hosts are config fields; changing either is a loosening change, whichever way it goes. A phone set up with CleanBrowsing's Family filter is moved to the new defaults once, at the first start after updating ([Decisions](../dev/decisions.md#moving-phones-to-the-new-filters-2026-12-20)).
- The call tests the resolver before accepting the host, so arming needs the phone online and refuses a host that does not serve DNS over TLS.
- When the self-check has to restore a DNS setting that drifted and that test fails (no network, DNS over TLS blocked), it writes the Private DNS settings directly instead, without the test: the filter must come back even offline.
- It fails closed. On a network that blocks DNS over TLS the phone has no name resolution, whichever filter is set. Nothing ever falls back to unfiltered DNS.

### The fallback filter

The config may name a fallback host, run by another provider (`dns.fallback_host`, [Config](config.md)). Android's Private DNS takes one host, so QuitLock moves between the two:

- In strict mode, Android counts a network as working only when the Private DNS host answers too ([Platform facts](../dev/platform-facts.md), item 33). QuitLock reads that judgment (`ACCESS_NETWORK_STATE`; it opens no connection). Connected but not working, while on the DNS filter, is the sign that the filter does not answer, and QuitLock sets the fallback. It writes the settings directly: the platform's test would fail, since the fallback's own name cannot be looked up through a filter that does not answer.
- On the fallback, with a working network, QuitLock tries the DNS filter with the documented call, which can now look its name up through the fallback, and moves back as soon as it answers.
- On the fallback, with a network that still does not work, the trouble is most likely the network itself: QuitLock sets the DNS filter back and does not try the fallback again for an hour.
- A network Android has just joined looks the same until Android has checked it, so "connected but not working" counts only once it has lasted 30 seconds. The periodic check waits those 30 seconds out when it finds a network in that state.
- Each move is given two minutes to settle before the network is judged again. A captive portal (a sign-in page on public Wi-Fi) or no network at all moves nothing.
- QuitLock looks at each background check (about every 15 minutes, [Platform facts](../dev/platform-facts.md), item 29), when the app opens and, while its process runs, as soon as Android reports a change of network.
- Only the two hosts of the config in force are ever set, so the phone is filtered throughout. The self-check accepts either; any other host it puts back to the DNS filter. Each move is in the history (`dns_fallback`), and the phone's main screen and the desktop's phone page say when the fallback is in use.

## Restrictions applied at arm

| Restriction | Purpose |
|---|---|
| `DISALLOW_CONFIG_PRIVATE_DNS` | Lock DNS |
| `DISALLOW_CONFIG_VPN` | Stop a VPN bypass, together with the [rule for apps with a VPN](#app-rules) |
| `DISALLOW_DEBUGGING_FEATURES` | Keep adb off outside a debugging window ([Connecting](connecting.md)) |
| `DISALLOW_NETWORK_RESET` | Stop a network settings reset |
| `DISALLOW_ADD_USER` | Stop a clean secondary user |
| `DISALLOW_ADD_MANAGED_PROFILE` | Stop a work profile |
| `DISALLOW_CONFIG_DATE_TIME` | Protect the countdown clock |

Also: QuitLock blocks its own uninstall, and automatic time is forced on. Private Space (`DISALLOW_ADD_PRIVATE_PROFILE`, API 35 and later) needs nothing from QuitLock: Android already enforces it on any phone with a device owner, and a device owner cannot change it.

Deliberately not set:

- `DISALLOW_INSTALL_UNKNOWN_SOURCES`: it would block F-Droid; app rules replace it.
- `DISALLOW_USB_FILE_TRANSFER`: the file fallback needs it.
- `DISALLOW_SAFE_BOOT` and `DISALLOW_FACTORY_RESET`: QuitLock does not block safe mode or a factory reset, whether from Settings or recovery mode ([Decisions](../dev/decisions.md#not-blocking-safe-mode-or-a-factory-reset-2026-12-15)). Safe mode leaves QuitLock's protections in force, and QuitLock keeps running there ([Manual checks](../dev/manual-checks.md#filtering)), so blocking it would add nothing.

## What Android says

Android names the organisation that manages a phone on the lock screen and in Settings, and shows a message when a blocked setting or a suspended app is opened. Without a name and message from the device owner it says "your organization" and shows text of its own. QuitLock gives it both: the name **QuitLock** and the message "QuitLock has blocked this action." (`setOrganizationName`, `setShortSupportMessage`; [Platform facts](../dev/platform-facts.md), item 35). They block nothing, so they are set as soon as QuitLock is device owner, before arming too, and checked at every upkeep. The dialog's title is Android's own and cannot be changed by an app.

## Browsers

The browsers QuitLock can configure are listed in `Browsers.kt`: verified ones, tested on a phone, and Chromium-based candidates. [Browsers](../guide/browsers.md) has the current list. Every verified and candidate browser gets the same managed configuration (`setApplicationRestrictions`), installed or not, so one installed later has it before it first opens. Keys are Chromium policy names:

- incognito disabled
- SafeSearch forced
- Chrome's own adult-site filter (`SafeSitesFilterBehavior`), when `chrome.safe_sites` is on
- the browser's own DNS over HTTPS off, so it uses the system's DNS
- no proxy (`ProxyMode` set to `direct`), so a system proxy cannot carry the browser around the DNS filter
- the URL blocklist and allowlist from the config's `[chrome]` section, which keeps its name but applies to every configured browser
- on the same blocklist, before the config's entries, QuitLock's own list of sites (below)

Verified browsers are exempt from the browser rule below. Candidates are exempt only in dev builds, tester mode included (`BuildConfig.TRUST_CANDIDATE_BROWSERS`) until a phone test marks them verified. A release build, or a dev build in tester mode, refuses to arm unless an exempt browser is installed, since every other browser is suspended.

Domain lists apply only inside browsers that honour the configuration, and an allowlist entry cannot unblock a domain the DNS provider blocks.

**The standard sites:** QuitLock's own list of blocked sites (`StandardSites.kt`, [Sites QuitLock blocks](../guide/browsers.md#sites-quitlock-blocks)), the counterpart of the standard blocklist for apps. The DNS filter sees only a site's address, and these show adult content at an address that has nothing adult about it.

- **Search engines that nothing holds to SafeSearch,** while `chrome.force_safesearch` is on. The default DNS filter locks Google, Bing, DuckDuckGo and Yandex's main sites, which stay open ([platform facts](../dev/platform-facts.md), item 48).
- **Sites that show other sites' pages:** web proxies, web archives and whole-page translators, whatever the config says.
- **`chrome.url_allowlist` overrides it:** an entry spelled the same is left out. Adding one is loosening like any other, so the classifier knows nothing of this list, and no tightening change can ever open a site on it (`StandardSitesTest`).
- **QuitLock's entries come first,** since Chromium reads only the first 1500 and the config's list may hold 1000.
- The list changes only with a new version of QuitLock, and then applies to armed phones too.

## Pages inside other apps

Many apps show web pages themselves, without a browser. The pages come from Android's own part for that (WebView), which is Chromium too and reads a blocklist from the managed configuration of the app that shows the page ([platform facts](../dev/platform-facts.md), item 49). So QuitLock gives **the standard sites** (above) to every app that can use the network, but itself and the browsers it configures, which have their own (`AppPagePolicy.kt`).

- **Only QuitLock's own list.** An app can read its managed configuration, so the config's blocked and allowed sites are never given to one: they would tell every app what the holder of the phone blocks. An entry that `chrome.url_allowlist` names is left out for apps too, and nothing says why.
- **A new app gets it** at the next check after its install, like the app rules, and that is not reported as a problem.
- **Android keeps the setting of an app that is uninstalled.** QuitLock remembers which apps it gave the list to (`StateStore.pageListApps`), and takes it back at the next check, or at teardown.
- **What it does not cover:** an app that brings a browser engine of its own, an app that fetches pages by itself, and a phone whose WebView is older than version 86.

## App rules

Checked on every package install (while QuitLock's process runs), at boot and on a periodic job (at most every 15 minutes).

| Config field | Effect |
|---|---|
| `install_policy = "open"` | No install-source check |
| `install_policy = "trusted_installers"` (default) | Apps from other sources are suspended until allowed |
| `install_policy = "approval_required"` | Every new app is suspended until allowed |
| `trusted_installers` | Default: the Play Store and F-Droid |
| `blocklist` | Always suspended |
| `allowlist` | Allowed apps, and apps on the standard blocklist or with a VPN allowed after all |
| `browser_allowlist` | Browsers exempt from automatic suspension |

- **The standard blocklist:** QuitLock's own list of apps that get around the DNS filter (`StandardBlocklist.kt`, [Apps QuitLock allows and blocks](../guide/app-lists.md)). Like `blocklist`, it covers apps installed before arming, whatever the install policy, and only `blocklist` comes before it. Unlike `blocklist`, an app on it runs if the config's `allowlist` names it; adding it there loosens, so it waits out the delay. `browser_allowlist` does not exempt from it. The list changes only with a new version of QuitLock. So far it holds proxy and tunnel apps, and two apps that use their own DNS over HTTPS.
- **Browsers:** a browser is suspended unless it is a managed browser (see above) or on `browser_allowlist`, whatever the install policy. This includes browsers installed before arming, such as one that came with the phone. An app is a browser if any of these holds (`AppSigns.kt`):
  - it opens `http` or `https` links to any site;
  - it is in the [browser table](../guide/browsers.md#at-a-glance), by name;
  - it offers other apps its Custom Tabs, as Tor Browser does;
  - its files contain Firefox's engine (`libxul.so`);
  - its files contain Tor, and it calls itself a browser or a dark web app in its name or package name. Tor alone is not enough: wallets and messengers contain it too ([platform facts](../dev/platform-facts.md), item 45).

  The last three do not count for an app that came with the phone.
- **Apps with a VPN:** an app that declares a VPN service (one guarded by `BIND_VPN_SERVICE`) is suspended unless `allowlist` names it, whatever the install policy, also when it was installed before arming. Android starts a VPN only for an app that declares one, so none can hide it. The lock on VPN settings stops most of them already, but not one approved before arming on Android 10 and 11, nor one approved through adb ([platform facts](../dev/platform-facts.md), item 7). Three kinds of app are left alone:
  - browsers, which the browser rule alone judges, so that a managed or allowed one needs no second entry for a VPN of its own;
  - apps that came with the phone, since suspending the wrong one could break it ([The phone stays usable](invariants.md#the-phone-stays-usable));
  - essential apps (below).
- **What an app is, is looked at again at every check,** since an update can make a browser of it or give it a VPN. Once found it is remembered, so an app stays suspended even if it no longer answers the question. An app is looked into again only after an update, and only the names of the libraries in its files are read.
- Apps installed through adb (possible only while USB debugging is allowed) count as coming from an untrusted source.
- **A trusted store itself runs.** F-Droid has to be installed from its web site, so it would count as coming from an untrusted source and be suspended. A store in `trusted_installers` whose signing certificate matches the one QuitLock knows for it (`Stores.kt`; so far F-Droid, `org.fdroid.fdroid`) is allowed however it was installed. The name alone is not enough: a sideloaded app can take any free package name, and one that passed for a trusted store would have its own installs trusted. Another store must be added to `allowlist`.
- **Essential apps run however they were installed.** Some apps arrive after arming as parts of an app already on the phone: on a Samsung phone, pairing a watch or earbuds makes Samsung's app for them install a plugin itself, and that app is not a trusted installer, so the install policy would suspend it and the watch or earbuds would stop working. Two kinds of app pass the install policy, whatever the policy is (`Essentials.kt`):
  - an app on the list there, signed with the certificate given for it, however it was installed;
  - an app signed with a phone maker's certificate on the list there (so far Samsung's), installed by another app signed with the same certificate: the maker's own app installed a part of itself. The installer must be one the system recorded, not the adb shell or an install that may have come through adb. This covers plugins for watches and earbuds not yet on the list.

  Certificates decide, as with stores: a name alone is not enough. The blocklist and the browser rule still apply; the VPN rule does not. Changing either list takes a new version of QuitLock.
- Other apps already installed when the phone is armed are left alone, unless they are on either blocklist.
- Suspension uses `setPackagesSuspended`. Some system packages cannot be suspended; failures are logged and shown in the status. If Android refuses to unsuspend an app that is allowed again, QuitLock tries again at every check, and the self-check names the app.
- **What the phone needs is never suspended,** whatever the config, so the phone can always be unlocked and QuitLock reached ([The phone stays usable](invariants.md#the-phone-stays-usable); `AppRules.kept`):
  - core system apps: Settings, the system UI, the phone, telecom and emergency apps, the permission controller and the package installer, matched only against system apps, since another phone's system app name can be taken by a sideloaded one;
  - a keyboard, home screen, dialer or SMS app that is a system app or was installed before arming;
  - if every app in one of those roles would be suspended, the one in use, whatever it is.

  An app installed after arming gets no protection from filling a role while another remains, so a new browser cannot escape the browser rule by also being a keyboard. The self-check names every app kept this way.
- Where an app came from is not checked again when it is updated.
- To allow a suspended app: tap **Allow** next to it on the phone and approve the change, or add it to `allowlist` (a browser to `browser_allowlist`) and send the config from a desktop program (**Allow…** on the desktop app's Phone page, or `quitlock config push`). Either way it is a loosening change.

## Self-check

Runs at boot, when the app opens, on the periodic job and at the end of every debugging window. It checks every policy above, re-applies any that drifted, clears a global HTTP proxy, and, when armed with no debugging window open, makes sure adb is off and the debugging restriction applied (this covers the app being killed with a window open). Problems are shown on the status screen and written to the event log.

## When the app fails

The policies above stay in force whatever happens to the app; only the app can lift them. So a fault in the app must never take away the ways out. A factory reset always remains, but it erases the phone.

- **A fault in a connection ends that connection, not the app.** Every connection, wake-up, upkeep and boot thread runs under a guard (`Crashes.thread`) that catches anything thrown, records it and lets that thread's work end. The USB accessory's reader and session catch everything too, and the session answers a fault on its side with a BYE, `error`.
- **Garbage from a computer is only refused.** Unit tests feed every parser (canonical JSON, payloads, envelopes, frames, the sync scanner, a whole connection) random and damaged input, and the bundle processor every shared vector cut short, flipped and padded. None may throw.
- **A record of what went wrong.** Before anything else starts, the app installs a handler that records each crash: the time, the thread's name and the exception's class. The last 20 records stay on the phone; the main screen's crash loop below is counted from them. A crash, or a contained failure, also writes a log dump with recent log records and the stack trace ([Debugging](../dev/debugging.md#dumps)).
- **Recovery, apart from the main screen.** If the main screen fails to show, or has crashed twice in 10 minutes, it opens **Recovery** instead. Long-pressing QuitLock's icon offers it too. Recovery is a plain screen that shares as little as it can with the rest of the app. It shows the state and the phone's device ID, and offers Import a bundle from a file, Pair a new key, Remove now (when not armed), the Leave screen, and the main screen again. It goes through the same bundle processor and teardown as everything else, so it can do nothing the other ways out cannot: it lifts no protection by itself.
- **Ways out that do not need the computer's connection:** a bundle from a file (`--to-file` with `--device-id`, for an exit, a config, an update or a re-pair), and Request exit on the phone with the owner phone secret. Setup recommends setting one.

## Teardown

In order: unsuspend everything QuitLock suspended, clear the browsers' managed configuration and the site list given to other apps, return Private DNS to automatic, clear every user restriction, lift the uninstall block, clear the name and message Android shows, forget the [group](connecting.md#a-groups-own-server) if the phone is in one, then clear device owner. Only then does the app offer to uninstall itself. Teardown is safe to re-run if it was interrupted.

Nothing may hold a removal up for good ([Teardown is complete](invariants.md#teardown-is-complete)):

- Every step is tried, whatever happened to the ones before it.
- A removal is marked as started before anything is undone, and upkeep (boot, the periodic job, opening the app) finishes one left half-done.
- Device owner is given up only once every step that only the device owner can undo has taken. Otherwise something could be left that nobody can remove.
- Private DNS is the exception: once its lock is cleared the user can change it in Settings, so failing to set it back to automatic does not stop the removal; the screen and the log name the host it was left at.
- The name and message are only words, so failing to clear them does not stop the removal either.
- A group is forgotten on the phone alone, without the network. Its server is told afterwards, from a thread nothing waits for.
