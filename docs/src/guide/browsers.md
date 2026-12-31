---
title: "Browsers"
description: "How QuitLock filters browsing: the DNS filter covers every app, Chrome and Vivaldi are configured, and other browsers are suspended."
---

> [!TIP]
> **In short:** the DNS filter covers every app. Chrome and Vivaldi are also configured: SafeSearch on, private browsing off, your site lists applied, and [search engines that cannot be held to SafeSearch](#sites-quitlock-blocks) blocked. Other browsers are suspended, since they cannot be configured and some go around the filter. Save their bookmarks and passwords before you arm.

QuitLock filters browsing in two layers:

- **DNS** (Private DNS, locked): applies to every app, including every browser, unless the browser goes around the system's DNS.
- **Browser settings** (Android managed configuration): site lists, SafeSearch, incognito, Chrome's own adult-site filter, and the browser's own secure DNS. These apply only in a browser that reads Android managed configuration. In practice that means browsers built on Chromium that keep its policy support.

A browser QuitLock can configure is **supported**: it gets the settings and runs. Every other browser is **suspended**, including one that came with the phone or was installed before arming, unless you allow it (in Settings, **Allowed browsers**; `browser_allowlist` in the config file). Allowing an unsupported browser leaves it filtered by DNS only, and not even that if it has its own VPN or proxy.

QuitLock finds browsers by what they do and what they are made of. An app counts as a browser if it opens links to any web site, shows web pages inside other apps (Custom Tabs), or contains Firefox's engine. One that contains Tor counts if it also calls itself a browser or a dark web app. The last two, and Custom Tabs, are new in 1.0.0-rc5. Every app in the table below counts too, by its name. A browser missing from the table is unsupported.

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
| Opera (and Beta), Opera GX | <span class="ql-tag todo">Candidate</span> | Whether it obeys the settings, and whether its free VPN still connects, are to be checked |
| Samsung Internet | <span class="ql-tag no">Unsupported</span> | Its policies exist only on Windows |
| Firefox (all channels), Focus, Klar | <span class="ql-tag no">Unsupported</span> | No managed configuration on Android |
| Tor Browser (and Alpha) | <span class="ql-tag no">Unsupported</span> | All traffic goes through Tor, around the DNS filter |
| OrNET | <span class="ql-tag no">Unsupported</span> | Its traffic goes through Tor or its own servers, around the DNS filter |
| Proxy Browser, Dark Web Browser: Secure, Dark Web, Dark Web Private, VPN + TOR Browser, Torry, Wnion Browser, Darkweb for TOR Onion Browser, Shadow Browser, Tor Private Web Browser, Staro | <span class="ql-tag no">Unsupported</span> | Their Play Store pages say they use Tor or a proxy of their own, around the DNS filter |
| Opera Mini | <span class="ql-tag no">Unsupported</span> | No managed configuration |
| DuckDuckGo | <span class="ql-tag no">Unsupported</span> | No managed configuration |

### Test results

What a phone test found for each browser setting. "Untested" means no test yet.

| Browser | Site lists | Incognito off | SafeSearch | Adult-site filter | Secure DNS off | Own VPN or proxy |
|---|---|---|---|---|---|---|
| Chrome | yes | untested | untested | yes | untested | none |
| Vivaldi | yes | yes | yes | untested | yes | Proton VPN and Tor extensions, which did not connect |
| Chrome Beta, Dev, Canary | untested | untested | untested | untested | untested | none |
| Brave | yes | untested | untested | untested | untested | Brave VPN, blocked by the VPN lock |
| Edge | untested | untested | untested | untested | untested | untested |
| Vivaldi Snapshot | untested | untested | untested | untested | untested | untested |
| Opera, Opera GX | untested | untested | untested | untested | untested | Free VPN, untested |

Unsupported browsers get none of the browser settings: only the DNS filter applies to them, and not even that to Tor Browser, OrNET and the other browsers with Tor or a proxy, which have their own way around it. Opera Mini's is untested; the others have none built in.

### Notes

- **Chrome:** `chrome://policy` shows QuitLock's settings, and blocked sites are refused (S20 FE, 2026-12-05). Its adult-site filter (`chrome.safe_sites`) refuses adult sites the DNS filter misses (S20 FE, 2026-12-14), but not every one: an AI chat site the DNS filter missed opened with this filter on too (2026-12-25). The other settings are still to be checked item by item ([manual checks](../dev/manual-checks.md)).
- **Vivaldi:** tested on the S20 FE (2026-12-05): `vivaldi://policy` shows every setting, and each is honoured. It runs extensions on Android since version 8.2 (September 2026), VPN and Tor ones among them. The project owner tried Proton VPN and some Tor extensions on an armed phone, and none connected (reported 2026-12-31). Such an extension works by setting a proxy for the browser, and QuitLock's setting for a direct connection overrules that.
- **Brave:** blocked sites are refused (S20 FE, 2026-12-05). Android Brave has no `brave://policy` page, so each setting has to be checked by trying it. Brave VPN is an Android VPN, which the VPN lock blocks.
- **Edge:** Microsoft documents `URLBlocklist` and `DnsOverHttpsMode` for Android. Still to check: whether its built-in VPN (Secure Network) exists on Android, and whether it can be turned off.
- **Samsung Internet:** tested on a Galaxy S20 FE: blocked sites load.
- **Firefox:** its own secure DNS can be turned on in its settings, and QuitLock cannot turn it off.
- **Tor Browser:** found by its name and by its Custom Tabs, since it does not offer to open links. On the S20 FE it was left running until it was found by name.
- **OrNET** ("Dark Web Browser : OrNET" on the Play Store, not from the Tor Project): found by its name too, from version 1.0.0-rc5 on. It has not been tried on a phone with QuitLock yet. On an older version, add `com.ornet.torbrowser` to **Blocked apps**: that applies at once.
- **Other browsers with Tor or a proxy:** eleven more from the Play Store are found by their names, from version 1.0.0-rc5 on. Only their store pages were read; none was tried. Most should be found by what they contain too, and so should new ones like them, but [tell us](app-lists.md#tell-us-about-an-app) about one that runs.
- **Opera and Opera GX:** unsupported until 2026-12-31, for their free VPN alone, and candidates since, so that they can be tested. [Opera says](https://help.opera.com/en/android/vpn/) that this VPN is a proxy inside the browser, which carries its DNS too. So Android's VPN lock does not reach it, and what was seen in Vivaldi does not show that it is stopped here. Opera documents no managed settings for Android either. If it ignores them, or its VPN connects on an armed phone, it goes back to unsupported. VPN Pro, which Opera sells, covers the whole phone, so it is an Android VPN, which the lock stops.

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

**Vivaldi's extensions** (owner, reported 2026-12-31): with Proton VPN and some Tor extensions installed in Vivaldi on an armed phone, none could connect ([issue #47](https://github.com/T342guy/Quitlock/issues/47)).

The table is kept in the code too: `android/core/src/main/kotlin/org/quitlock/core/Browsers.kt` for the phone, and `desktop/core/src/browsers.rs` for the warnings on the computer. `scripts/check-invariants.sh` checks that the two match.

## VPNs and proxies

Browsers can get around the DNS filter in four ways. Android itself stops only the first:

- **A VPN app** (Mozilla VPN, the Opera VPN app, any app using Android's VPN service, or a browser's own such as Brave VPN): stopped. QuitLock locks VPN settings (`DISALLOW_CONFIG_VPN`) and suspends [apps with a VPN](app-lists.md#apps-with-a-vpn). A supported browser with a VPN of its own runs, and the lock keeps that VPN off.
- **The browser's own secure DNS** (DNS over HTTPS): turned off by the `DnsOverHttpsMode` setting, but only in a browser that reads it. Firefox does not, which is one reason it is unsupported.
- **A proxy or VPN built into the browser** (Opera's free VPN, Tor): Android cannot see it, so the VPN lock does not stop it. Such a browser can be supported only if a managed setting turns the feature off.
- **An extension that sets a proxy,** in a browser that runs extensions on Android, such as Vivaldi: `ProxyMode` set to `direct` overrules it, in a browser that reads that setting.

## Sites QuitLock blocks

The DNS filter goes by a site's address. Two kinds of site show adult content at an address of their own that has nothing adult about it, so the filter lets them through. From the version after 1.0.0-rc6, QuitLock blocks the well-known ones itself: in every supported browser, beside your own **Blocked sites**, and in web pages that open inside other apps.

It is a list of what is well known, not of everything ([Known limits](limits.md)). Each entry was checked, and approved by the project owner, before it was added.

**Inside other apps** only this list applies, not your own **Blocked sites**. Any app could read what it is given there, and which sites you block is nobody else's business. It works in apps that show pages with Android's own web view, which most do.

### Search engines

A search engine shows its results, pictures included, from its own address. The default DNS filter holds Google, Bing, DuckDuckGo and Yandex's main sites to their safe results, so those stay open. Nothing does that for the ones below, so they are blocked **while SafeSearch is on**:

| Search engine | Blocked |
|---|---|
| Brave Search | `search.brave.com` |
| Yahoo, AOL | `search.yahoo.com`, `search.yahoo.co.jp`, `search.aol.com` |
| Ecosia, Startpage, Qwant, Mojeek, Kagi, Presearch, Gibiru | `ecosia.org`, `startpage.com`, `qwant.com`, `mojeek.com`, `kagi.com`, `presearch.com`, `gibiru.com` |
| MetaGer, Dogpile, WebCrawler, Info.com, Disconnect Search, Lukol, Oscobo, eTools | `metager.org`, `metager.de`, `dogpile.com`, `webcrawler.com`, `info.com`, `search.disconnect.me`, `lukol.com`, `oscobo.com`, `etools.ch` |
| Stract, Yep, Andi, Lilo, ZapMeta, Entireweb, Search.com, 4get | `stract.com`, `yep.com`, `andisearch.com`, `lilo.org`, `zapmeta.com`, `entireweb.com`, `search.com`, `4get.ca` |
| The directory of public SearXNG servers | `searx.space` |
| DuckDuckGo's other addresses, which the filter does not lock | `html.duckduckgo.com`, `lite.duckduckgo.com`, `start.duckduckgo.com`, `noai.duckduckgo.com` |
| Yandex in Kazakhstan, Turkey and Georgia: the search, image and video pages | `yandex.kz/search`, `yandex.kz/images`, `yandex.kz/video`, `yandex.com.tr/search`, `yandex.com.tr/images`, `yandex.com.tr/gorsel`, `yandex.com.tr/video`, `yandex.com.ge/search`, `yandex.com.ge/images`, `yandex.com.ge/video` |

If your browser searches with one of these, choose another search engine in the browser's settings, such as Google, Bing or DuckDuckGo.

### Web proxies and copies of pages

These show any other site's pages under their own address, so the filter never sees which site it is. They are blocked whatever your settings:

| Kind | Blocked |
|---|---|
| Whole pages translated by Google or Yandex. Translating text still works, and so does the browser's own translation of a page | `translate.goog`, `translated.turbopages.org` |
| Web archives. The rest of the Internet Archive stays open | `web.archive.org`, `ghostarchive.org`, `archive.today`, `archive.ph`, `archive.is`, `archive.li`, `archive.md`, `archive.vn`, `archive.fo` |
| Web proxies: CroxyProxy, BlockAway, Proxyium, ProxySite | `croxyproxy.com`, `croxyproxy.net`, `croxyproxy.rocks`, `blockaway.net`, `proxyium.com`, `proxysite.com` |

### Allowing one anyway

Add the entry to **Allowed sites**, spelled as in the tables above, for example `web.archive.org`. That opens this one and no other. It counts as loosening, so on an armed phone it waits out the delay, and in partner mode it needs your partners first. Before arming it applies at once.

To suggest a site for the list, use the [A way around a block](https://github.com/T342guy/Quitlock/issues/new?template=4-way-around.yml) form.

The list is in the phone app's code: `StandardSites.kt`, in `android/core`. A change adds the entry there, with a comment, and to the table here, in the same commit.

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
   - **Own VPN or proxy:** look through its settings and menus for a VPN, proxy or Tor mode. If there is one, check whether it can be switched on, and with it on, whether an adult site or a blocked site opens. If the browser runs extensions, try one with a VPN too.
4. Record the results in the tables above. If every column passes and the browser has no VPN or proxy left on, change it to `VERIFIED` in both `Browsers.kt` and `browsers.rs`.
