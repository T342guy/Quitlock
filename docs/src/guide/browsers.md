# Browsers

QuitLock filters browsing in two layers:

- **DNS** (Private DNS, locked): applies to every app, including every browser, unless the browser goes around the system's DNS.
- **Browser settings** (Android managed configuration): site lists, SafeSearch, incognito, and the browser's own secure DNS. These apply only in a browser that reads Android managed configuration. In practice that means browsers built on Chromium that keep its policy support.

A browser QuitLock can configure is **supported**: it gets the settings and runs. Every other browser is **suspended**, including one that came with the phone or was installed before arming, unless you add it to `browser_allowlist`. Allowing an unsupported browser leaves it filtered by DNS only, and not even that if it has its own VPN or proxy.

QuitLock finds browsers by what they do: any app that opens links to any web site counts. Every app in the table below counts too, whatever it opens: Tor Browser, for one, does not offer to open links from other apps. A browser missing from the table is unsupported.

## Support

**Status** values:

- **Supported:** tested on a phone. Configured and allowed in every build.
- **Candidate:** expected to work, not yet tested. It is configured in every build, but allowed without `browser_allowlist` only in dev builds (tester mode included), so it can be tested there first.
- **Unsupported:** suspended unless allowed.

**Feature** columns: "yes" or "no" is what a phone test found; "untested" means no test yet.

| Browser | Package | Status | Site lists | Incognito off | SafeSearch | Secure DNS off | Own VPN or proxy | Notes |
|---|---|---|---|---|---|---|---|---|
| Chrome | `com.android.chrome` | Supported | untested | untested | untested | untested | none | The reference browser. Supported before the table existed; still to be checked item by item ([manual checks](../dev/manual-checks.md)) |
| Chrome Beta, Dev, Canary | `com.chrome.beta`, `com.chrome.dev`, `com.chrome.canary` | Candidate | untested | untested | untested | untested | none | Same code as Chrome |
| Microsoft Edge (and Beta, Dev, Canary) | `com.microsoft.emmx` (and `.beta`, `.dev`, `.canary`) | Candidate | untested | untested | untested | untested | untested | Microsoft documents `URLBlocklist` and `DnsOverHttpsMode` for Android. Check whether its built-in VPN (Secure Network) exists on Android, and whether it can be turned off |
| Brave (and Beta, Nightly) | `com.brave.browser` (and `_beta`, `_nightly`) | Candidate | untested | untested | untested | untested | Brave VPN is an Android VPN, which the VPN lock blocks | Brave says it supports Chromium's policies; Android is not documented |
| Vivaldi (and Snapshot) | `com.vivaldi.browser` (and `.snapshot`) | Candidate | untested | untested | untested | untested | untested | Built on Chromium; no policy docs found |
| Samsung Internet | `com.sec.android.app.sbrowser` (and `.beta`) | Unsupported | no | no | no | no | none | Its policies exist only on Windows. Tested on a Galaxy S20 FE: blocked sites load |
| Firefox (all channels), Firefox Focus and Klar | `org.mozilla.firefox`, `org.mozilla.firefox_beta`, `org.mozilla.fenix`, `org.mozilla.focus`, `org.mozilla.klar` | Unsupported | no | no | no | no | none built in | No managed configuration on Android. Its own secure DNS can be turned on in its settings |
| Tor Browser (and Alpha) | `org.torproject.torbrowser` (and `_alpha`) | Unsupported | no | no | no | no | yes (Tor) | All traffic goes through Tor, around the DNS filter. Found by its name: it does not offer to open links. On the S20 FE it was left running until it was |
| Opera (and Beta), Opera GX | `com.opera.browser` (and `.beta`), `com.opera.gx` | Unsupported | no | no | no | no | yes (proxy) | The free "VPN" is a proxy inside the browser, so neither the VPN lock nor the DNS filter applies to it |
| Opera Mini | `com.opera.mini.native` | Unsupported | no | no | no | no | untested | No managed configuration |
| DuckDuckGo | `com.duckduckgo.mobile.android` | Unsupported | no | no | no | no | none | No managed configuration |

**First phone test** (Galaxy S20 FE, Android 13, dev build, 2026-12-05): installed after arming, Firefox, Opera, Opera Mini, DuckDuckGo, Brave Beta and Brave Nightly were suspended (the two Brave channels because they were not in the table yet). Brave and Vivaldi ran, as candidates do in a dev build. Tor Browser ran too, which was a bug, fixed by matching known browsers by name. The feature columns are still to be checked.

The table is kept in the code too: `android/core/src/main/kotlin/org/quitlock/core/Browsers.kt` for the phone, and `desktop/core/src/browsers.rs` for the warnings on the computer. `scripts/check-invariants.sh` checks that the two match.

## VPNs and proxies

Browsers get around the DNS filter in three ways. Android stops only the first:

- **A VPN app** (Brave VPN, Mozilla VPN, the Opera VPN app, any app using Android's VPN service): stopped. QuitLock locks VPN settings (`DISALLOW_CONFIG_VPN`), so no VPN can be switched on.
- **The browser's own secure DNS** (DNS over HTTPS): turned off by the `DnsOverHttpsMode` setting, but only in a browser that reads it. Firefox does not, which is one reason it is unsupported.
- **A proxy or VPN built into the browser** (Opera's and Opera GX's free VPN, Tor): Android cannot see it, so no Android setting stops it. Such a browser can be supported only if a managed setting turns the feature off.

## Testing a browser

On a spare phone, with a dev build armed (so candidates are allowed; tester mode is closest to a release):

1. Install the browser after arming. It should run, not be suspended.
2. Open its policy page (`chrome://policy`, `edge://policy`, `brave://policy` or `vivaldi://policy`) and reload policies. `URLBlocklist`, `URLAllowlist`, `IncognitoModeAvailability`, `ForceGoogleSafeSearch` and `DnsOverHttpsMode` should be listed with QuitLock's values.
3. Check each column:
   - **Site lists:** add a site to `chrome.url_blocklist` (for example `example.com`) and push the config. The site must be refused in this browser.
   - **Incognito off:** no way to open a private or incognito tab.
   - **SafeSearch:** a Google search shows SafeSearch locked on.
   - **Secure DNS off:** the browser's secure DNS setting is greyed out or off.
   - **Own VPN or proxy:** look through its settings and menus for a VPN, proxy or Tor mode. If there is one, check whether it can be switched on.
4. Record the results in the table above. If every column passes and the browser has no VPN or proxy left on, change it to `VERIFIED` in both `Browsers.kt` and `browsers.rs`.
