---
title: "Browsers"
description: "How QuitLock filters browsing: the DNS filter covers every app, Chrome and Vivaldi are configured, and other browsers are suspended."
---

> [!TIP]
> **In short:** the DNS filter covers every app. Chrome and Vivaldi are also configured: SafeSearch on, private browsing off, your site lists applied. Other browsers are suspended, since they cannot be configured and some go around the filter. Save their bookmarks and passwords before you arm.

QuitLock filters browsing in two layers:

- **DNS** (Private DNS, locked): applies to every app, including every browser, unless the browser goes around the system's DNS.
- **Browser settings** (Android managed configuration): site lists, SafeSearch, incognito, Chrome's own adult-site filter, and the browser's own secure DNS. These apply only in a browser that reads Android managed configuration. In practice that means browsers built on Chromium that keep its policy support.

A browser QuitLock can configure is **supported**: it gets the settings and runs. Every other browser is **suspended**, including one that came with the phone or was installed before arming, unless you allow it (in Settings, **Allowed browsers**; `browser_allowlist` in the config file). Allowing an unsupported browser leaves it filtered by DNS only, and not even that if it has its own VPN or proxy.

QuitLock finds browsers by what they do and what they are made of. An app counts as a browser if it opens links to any web site, shows web pages inside other apps (Custom Tabs), or contains Firefox's engine. One that contains Tor counts if it also calls itself a browser or a dark web app. The last two, and Custom Tabs, are new after 1.0.0-rc4. Every app in the table below counts too, by its name. A browser missing from the table is unsupported.

An app that shows web pages and gives no sign of it cannot be told from any other app, since most apps can show one. If that worries you, the install setting **Only apps on the allowlist** keeps every new app from running until you allow it.

## Support

**Status** values:

- **Supported:** tested on a phone. Configured and allowed in every build.
- **Candidate:** expected to work, not yet tested. It is configured in every build, but allowed without `browser_allowlist` only in dev builds (tester mode included), so it can be tested there first. A dev build outside tester mode goes further and suspends no browser at all ([Building](../dev/building.md)).
- **Unsupported:** suspended unless allowed.

### At a glance

| Browser | Status | In short |
|---|---|---|
| Chrome | <span class="ql-tag ok">Supported</span> | The reference browser. Refuses blocked sites, and shows QuitLock's settings on `chrome://policy` |
| Vivaldi | <span class="ql-tag ok">Supported</span> | Tested: honours every setting |
| Chrome Beta, Dev, Canary | <span class="ql-tag todo">Candidate</span> | Same code as Chrome |
| Brave (and Beta, Nightly) | <span class="ql-tag todo">Candidate</span> | Refuses blocked sites; its other settings are still to be tried |
| Microsoft Edge (and Beta, Dev, Canary) | <span class="ql-tag todo">Candidate</span> | Its built-in VPN is still to be checked |
| Vivaldi Snapshot | <span class="ql-tag todo">Candidate</span> | Same code as Vivaldi, ahead of it |
| Samsung Internet | <span class="ql-tag no">Unsupported</span> | Its policies exist only on Windows |
| Firefox (all channels), Focus, Klar | <span class="ql-tag no">Unsupported</span> | No managed configuration on Android |
| Tor Browser (and Alpha) | <span class="ql-tag no">Unsupported</span> | All traffic goes through Tor, around the DNS filter |
| OrNET | <span class="ql-tag no">Unsupported</span> | Its traffic goes through Tor or its own servers, around the DNS filter |
| Proxy Browser, Dark Web Browser: Secure, Dark Web, Dark Web Private, VPN + TOR Browser, Torry, Wnion Browser, Darkweb for TOR Onion Browser, Shadow Browser, Tor Private Web Browser, Staro | <span class="ql-tag no">Unsupported</span> | Their Play Store pages say they use Tor or a proxy of their own, around the DNS filter |
| Opera (and Beta), Opera GX | <span class="ql-tag no">Unsupported</span> | Its free "VPN" is a proxy that goes around the DNS filter |
| Opera Mini | <span class="ql-tag no">Unsupported</span> | No managed configuration |
| DuckDuckGo | <span class="ql-tag no">Unsupported</span> | No managed configuration |

### Test results

What a phone test found for each browser setting. "Untested" means no test yet.

| Browser | Site lists | Incognito off | SafeSearch | Adult-site filter | Secure DNS off | Own VPN or proxy |
|---|---|---|---|---|---|---|
| Chrome | yes | untested | untested | yes | untested | none |
| Vivaldi | yes | yes | yes | untested | yes | none on Android |
| Chrome Beta, Dev, Canary | untested | untested | untested | untested | untested | none |
| Brave | yes | untested | untested | untested | untested | Brave VPN, blocked by the VPN lock |
| Edge | untested | untested | untested | untested | untested | untested |
| Vivaldi Snapshot | untested | untested | untested | untested | untested | untested |

Unsupported browsers get none of the browser settings: only the DNS filter applies to them, and not even that to Tor Browser, OrNET and the other browsers with Tor or a proxy, Opera and Opera GX, which have their own way around it. Opera Mini's is untested; the others have none built in.

### Notes

- **Chrome:** `chrome://policy` shows QuitLock's settings, and blocked sites are refused (S20 FE, 2026-12-05). Its adult-site filter (`chrome.safe_sites`) refuses adult sites the DNS filter misses (S20 FE, 2026-12-14), but not every one: an AI chat site the DNS filter missed opened with this filter on too (2026-12-25). The other settings are still to be checked item by item ([manual checks](../dev/manual-checks.md)).
- **Vivaldi:** tested on the S20 FE (2026-12-05): `vivaldi://policy` shows every setting, and each is honoured. Its Proton VPN is desktop-only and an extension (a proxy inside the browser); if it comes to Android, Vivaldi must be checked again.
- **Brave:** blocked sites are refused (S20 FE, 2026-12-05). Android Brave has no `brave://policy` page, so each setting has to be checked by trying it. Brave VPN is an Android VPN, which the VPN lock blocks.
- **Edge:** Microsoft documents `URLBlocklist` and `DnsOverHttpsMode` for Android. Still to check: whether its built-in VPN (Secure Network) exists on Android, and whether it can be turned off.
- **Samsung Internet:** tested on a Galaxy S20 FE: blocked sites load.
- **Firefox:** its own secure DNS can be turned on in its settings, and QuitLock cannot turn it off.
- **Tor Browser:** found by its name and by its Custom Tabs, since it does not offer to open links. On the S20 FE it was left running until it was found by name.
- **OrNET** ("Dark Web Browser : OrNET" on the Play Store, not from the Tor Project): found by its name too, in versions after 1.0.0-rc4. It has not been tried on a phone with QuitLock yet. On an older version, add `com.ornet.torbrowser` to **Blocked apps**: that applies at once.
- **Other browsers with Tor or a proxy:** eleven more from the Play Store are found by their names, in versions after 1.0.0-rc4. Only their store pages were read; none was tried. Most should be found by what they contain too, and so should new ones like them, but [tell us](app-lists.md#tell-us-about-an-app) about one that runs.
- **Opera and Opera GX:** the free "VPN" is a proxy inside the browser, so neither the VPN lock nor the DNS filter applies to it.

### Package names

For `browser_allowlist`, and for checking a phone with adb.

| Browser | Packages |
|---|---|
| Chrome | `com.android.chrome` |
| Chrome Beta, Dev, Canary | `com.chrome.beta`, `com.chrome.dev`, `com.chrome.canary` |
| Microsoft Edge | `com.microsoft.emmx` (and `.beta`, `.dev`, `.canary`) |
| Brave | `com.brave.browser` (and `_beta`, `_nightly`) |
| Vivaldi | `com.vivaldi.browser` |
| Vivaldi Snapshot | `com.vivaldi.browser.snapshot` |
| Samsung Internet | `com.sec.android.app.sbrowser` (and `.beta`) |
| Firefox, Focus, Klar | `org.mozilla.firefox`, `org.mozilla.firefox_beta`, `org.mozilla.fenix`, `org.mozilla.focus`, `org.mozilla.klar` |
| Tor Browser | `org.torproject.torbrowser` (and `_alpha`) |
| OrNET | `com.ornet.torbrowser` |
| Proxy Browser | `com.deveem.private.browser` |
| Dark Web Browser: Secure | `com.darkwebstudio.browser` |
| Dark Web, Dark Web Private | `birapp.dark.web`, `birapp.dark.web.private` |
| VPN + TOR Browser | `com.pentaloop.torbrowser` |
| Torry | `com.torry` |
| Wnion Browser | `com.wnion.browser` |
| Darkweb for TOR Onion Browser | `cam.browser.privacy.web` |
| Shadow Browser | `dev.montzr.shadowbrowser` |
| Tor Private Web Browser | `tor.private.web.browser.app` |
| Staro | `com.staroweb.app` |
| Opera, Opera GX | `com.opera.browser` (and `.beta`), `com.opera.gx` |
| Opera Mini | `com.opera.mini.native` |
| DuckDuckGo | `com.duckduckgo.mobile.android` |

### History of the tests

**First phone test** (Galaxy S20 FE, Android 13, dev build, 2026-12-05): installed after arming, Firefox, Opera, Opera Mini, DuckDuckGo, Brave Beta and Brave Nightly were suspended (the two Brave channels because they were not in the table yet). Brave and Vivaldi ran, as candidates do in a dev build. Tor Browser ran too, which was a bug, fixed by matching known browsers by name.

**Second test** (same phone, 2026-12-05): Vivaldi honours every setting, and is now supported. Brave refuses blocked sites but has no policy page to show the rest. Chrome shows its settings on `chrome://policy` and refuses blocked sites.

The table is kept in the code too: `android/core/src/main/kotlin/org/quitlock/core/Browsers.kt` for the phone, and `desktop/core/src/browsers.rs` for the warnings on the computer. `scripts/check-invariants.sh` checks that the two match.

## VPNs and proxies

Browsers get around the DNS filter in three ways. Android stops only the first:

- **A VPN app** (Mozilla VPN, the Opera VPN app, any app using Android's VPN service, or a browser's own such as Brave VPN): stopped. QuitLock locks VPN settings (`DISALLOW_CONFIG_VPN`) and suspends [apps with a VPN](app-lists.md#apps-with-a-vpn). A supported browser with a VPN of its own runs, and the lock keeps that VPN off.
- **The browser's own secure DNS** (DNS over HTTPS): turned off by the `DnsOverHttpsMode` setting, but only in a browser that reads it. Firefox does not, which is one reason it is unsupported.
- **A proxy or VPN built into the browser** (Opera's and Opera GX's free VPN, Tor): Android cannot see it, so no Android setting stops it. Such a browser can be supported only if a managed setting turns the feature off.

## Testing a browser

On a spare phone, with a dev build armed (so candidates are allowed; tester mode is closest to a release):

1. Install the browser after arming. It should run, not be suspended.
2. Open its policy page (`chrome://policy`, `edge://policy` or `vivaldi://policy`; Brave on Android has none) and reload policies. `URLBlocklist`, `URLAllowlist`, `IncognitoModeAvailability`, `ForceGoogleSafeSearch`, `SafeSitesFilterBehavior`, `DnsOverHttpsMode` and `ProxyMode` should be listed with QuitLock's values.
3. Check each column:
   - **Site lists:** add a site to `chrome.url_blocklist` (for example `example.com`) and push the config. The site must be refused in this browser.
   - **Incognito off:** no way to open a private or incognito tab.
   - **SafeSearch:** a Google search shows SafeSearch locked on.
   - **Adult-site filter:** with `chrome.safe_sites` on, a few adult sites that the DNS filter misses are refused.
   - **Secure DNS off:** the browser's secure DNS setting is greyed out or off.
   - **Own VPN or proxy:** look through its settings and menus for a VPN, proxy or Tor mode. If there is one, check whether it can be switched on.
4. Record the results in the tables above. If every column passes and the browser has no VPN or proxy left on, change it to `VERIFIED` in both `Browsers.kt` and `browsers.rs`.
