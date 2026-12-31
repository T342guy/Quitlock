---
title: "Config"
description: "The config, which says what an armed phone enforces: each field and what it does. It is not secret, and the phone holds the copy in force."
---

The config says what the phone enforces. It is not secret. The phone is the source of truth: the desktop app's Settings page and `quitlock config pull` fetch the one in force, and the phone's Settings screen shows it.

```toml
schema = 1

[dns]
provider_host = "family.cloudflare-dns.com"
fallback_host = "adult-filter-dns.cleanbrowsing.org"

[delay]
tier = "long"                 # short | medium | long | very_long

[apps]
install_policy = "trusted_installers"
trusted_installers = ["com.android.vending", "org.fdroid.fdroid"]
blocklist = []
allowlist = []
browser_allowlist = []

[chrome]
force_safesearch = true
disable_incognito = true
safe_sites = true
url_blocklist = []
url_allowlist = []

[connect]
wifi = false
```

The desktop app's Settings page edits it, and its **Open file…** and **Save as file…** read and write the same `quitlock.toml` files as the CLI. In the CLI, `quitlock config init` writes this file with comments, and `quitlock setup` can adjust it as it goes.

## Fields

| Field | Values | Tightening when |
|---|---|---|
| `dns.provider_host` | A DNS-over-TLS host name (two or more labels, not an IP address) | Never: any change loosens |
| `dns.fallback_host` | Optional, none when absent. A second DNS-over-TLS host, run by another provider, that the phone switches to while `provider_host` does not answer, and back from as soon as it does ([Enforcement](enforcement.md#dns)) | Never: adding, changing or removing it loosens |
| `delay.tier` | `short` (3 h), `medium` (12 h), `long` (24 h), `very_long` (72 h) | Raised |
| `apps.install_policy` | `open`, `trusted_installers`, `approval_required` | Moved toward `approval_required` |
| `apps.trusted_installers` | Package names of app stores whose installs are trusted. A store QuitLock knows by its signing certificate (F-Droid) may also run itself, however it was installed | An entry removed |
| `apps.blocklist` | Package names always suspended | An entry added |
| `apps.allowlist` | Package names allowed whatever the install policy, and apps on QuitLock's standard blocklist or with a VPN allowed after all ([Apps QuitLock allows and blocks](../guide/app-lists.md)) | An entry removed |
| `apps.browser_allowlist` | Browsers QuitLock cannot configure that may run anyway ([Browsers](../guide/browsers.md)) | An entry removed |
| `chrome.force_safesearch` | `true` or `false`. While on, supported browsers also refuse the search engines that nothing holds to SafeSearch ([Sites QuitLock blocks](../guide/browsers.md#search-engines)) | Turned on |
| `chrome.disable_incognito` | `true` or `false` | Turned on |
| `chrome.safe_sites` | `true` or `false`; optional, off when absent. Chrome's own filter of adult sites, by Google's classification (`SafeSitesFilterBehavior`, Chrome 116 and later on Android). On in a new config; a config from before it existed has it off until it is turned on. Other browsers may ignore it | Turned on |
| `chrome.url_blocklist` | Chromium URL patterns, blocked in supported browsers | An entry added |
| `chrome.url_allowlist` | Chromium URL patterns, allowed in supported browsers. One spelled like an entry of [QuitLock's own list](../guide/browsers.md#sites-quitlock-blocks) opens that site | An entry removed |
| `connect.wifi` | `true` or `false`; optional, off when absent, and so is the whole `[connect]` section. Whether a computer set up for it may connect over the [Wi-Fi link](../protocol/wifi.md) while QuitLock is open on the phone. It moves the phone's own switch when it changes, and that switch decides ([Connecting](connecting.md#wi-fi)). Off in a new config | Turned off |

- Package names have at least two dot-separated parts, each starting with a letter (`com.example.app`).
- URL patterns follow Chrome's URLBlocklist format and contain no spaces. They apply inside supported browsers only (the `[chrome]` section keeps its name but covers every one; see [Browsers](../guide/browsers.md)), and an allowlist entry cannot unblock a domain the DNS provider blocks.
- Lists are sets: order and repetition mean nothing. Each holds at most 1000 entries.
- The fallback must be run by another provider than the primary, since one provider's outage would most likely take both down. Two hosts count as the same provider when they share their registered domain: the last two labels of the name (`cleanbrowsing.org`), or the last three under a country's generic second level (`example.co.uk`). Cloudflare's `one.one.one.one` counts as `cloudflare-dns.com`. The desktop programs refuse such a config, and so does the phone.
- A key the phone does not know is kept, but any change involving a config with one counts as loosening.

The rules for tightening are in [Authorisation](authorisation.md#what-counts-as-tightening); the wire form, in [Bundles](../protocol/bundles.md#config).
