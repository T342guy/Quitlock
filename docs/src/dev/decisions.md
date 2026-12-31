---
title: "Decisions"
description: "Every decision the design pages do not explain on their own, with its date and reason, including the open ones waiting for the owner."
---

Every decision the design pages do not explain on their own, with its date and reason. **Open** ones wait for the project owner; the rest are settled until someone reopens them. When a decision changes, its entry is updated, and the old reasoning is kept in a sentence.

## Package ID

Settled 2026-12-02: **`org.quitlock`** (dev builds `org.quitlock.dev`; until 2026-12-05 also tester builds, `org.quitlock.tester`), under the project's own domain `quitlock.org`. The Kotlin packages follow it (`org.quitlock`, `org.quitlock.core`).

It was `dev.t342.quitlock` from 2026-11-17, under the owner's domain `t342.dev`, because the earlier placeholder `org.quitlock.app` claimed `quitlock.org` before the project owned it, and someone else could have registered it first with Google or a store. Once the project held `quitlock.org`, the ID moved to it. No phone ran a release yet, so the move cost only reinstalling test phones.

It cannot change once phones run a release: Android treats another package ID as another app, and device owner cannot move to it, so every phone would need an exit and a fresh setup. The domain must stay renewed, so no one else can appear to own the name.

## Open

### ring or aws-lc-rs for the desktop's TLS (2026-12-07)

The desktop programs use rustls with ring for their two connections, the GitHub download and the DNS filter check. rustls 0.23.48 deprecates ring's provider, which has no post-quantum key exchange; ureq 3.6 switched its own default to aws-lc-rs, which has it but needs a C compiler and CMake to build, also on Windows. Kept on ring for now, with the deprecation allowed in one place (`tls_provider` in `desktop/core/src/dnscheck.rs`), since neither connection carries a long-lived secret. aws-lc-rs is banned in `desktop/deny.toml` until this is decided, so it cannot come back unnoticed. Left for a version after 1.0.0 (owner, 2026-12-16).

### Arming when the battery dialog is declined (milestone 10)

Arming goes ahead; the self-check then reports it on every check, and a tap asks again. Refusing to arm would be stricter, but would also block arming on a phone whose battery settings misbehave. No better option found; kept.

### Re-pairing replaces the config (milestone 5)

The enrolment after a re-pair carries a config, so it replaces the config as well as the keys. While armed it may only keep or tighten the config in force, so this cannot loosen anything. No better option found; kept.

### A partner far away and a change made on the phone (2026-12-17)

A change proposed on the phone waits as an unsigned draft, with the owner's approval recorded by the phone. A partner far away has no way to approve it: the desktop app offers a copy for a far-away partner only when the owner sends a change from the computer, and its Approvals refuse to approve an unsigned file. Such a change can be approved on the phone with the partner's phone PIN, or in person on their computer. One way to close the gap: on the owner's computer, offer the waiting change as a file, and let a partner approve a draft that is waiting on the phone with the owner's approval already given there. The phone would check it as it does every approval. [A group's own server](#a-groups-own-server-2026-12-24) closes the gap for those who join one, since the server passes on the waiting change and the partner's signature. Whether to close it by file as well is left for the owner to decide.

### Android backup on a QuitLock phone (2026-12-18)

Android turns its backup service off on a phone with a device owner, and QuitLock leaves it off ([Platform facts](platform-facts.md), item 31), so the phone's own cloud backup presumably stops at setup and stays off until QuitLock is removed. As device owner, QuitLock could turn it back on at setup (`setBackupServiceEnabled(true)`); its own data would still stay out of backups (item 25). Before it does, someone should check on a phone that a backup, or restoring one, cannot bring anything around the protection. Until the owner decides, the guide asks for a full backup before setup ([When something goes badly wrong](../guide/emergencies.md#save-what-you-can-first)).

### `looks_like_android` matches cameras (milestone 12)

The CLI looks for a phone by its MTP, PTP or adb interface. A PTP camera matches too, and is then sent AOA request 51, which it should stall. Harmless as far as is known; narrowing the match would miss phones in PTP mode.

## The PIN panel uses the phone's keyboard (2026-12-26)

Owner decision: a phone PIN or password is typed on the keyboard in use on the phone, Gboard from the Play Store included. Since 2026-12-16 the panel had used QuitLock's own keys while any keyboard that did not come with the phone was turned on, so that a keyboard app could not record a partner's PIN or password. On a phone with a downloaded Gboard that meant always, and those keys were hard to type on.

- **What it costs:** QuitLock blocks no keyboard apps, and Android does not let it switch off one that is turned on ([platform facts](platform-facts.md), item 28). So an owner who installs a keyboard that records typing could learn a partner's PIN or password when it is typed on their phone. [Known limits](../guide/limits.md) says so, and a partner can approve from their own computer instead.
- **QuitLock's own keyboard is gone,** not kept as a choice.
- **What a PIN or password may contain stays as it was,** plain letters, digits, spaces and symbols, so that any keyboard can type them.

## Wi-Fi is a switch on the phone (2026-12-26)

Owner decision. In 1.0.0-rc5 connecting over Wi-Fi was a setting of the config, so turning it on took a key or the phone PIN, and on an armed phone the whole delay. The reason given was that it lets more reach the phone. But the delay is there for changes that lower protection, and this lowers none: a stranger gets no answer, a computer that was set up only reads, and every change it sends still waits as it would over a cable.

- **It is on or off at once, with nothing to approve,** in Settings, under **Extras**. The phone reports it, and each change is in the history.
- **The switch is kept beside the config, not in it** (`WifiStore`). Writing it into the config in force would change what a waiting or counting change was made against, and make it fail.
- **A config that changes `connect.wifi` still moves the switch,** so a phone keeps what it had on 1.0.0-rc5, setup can turn Wi-Fi on, and older desktop programs still work. The rules and the shared test vectors for that change stay as they were: on loosens.

## Sites QuitLock blocks (2026-12-31)

The owner found adult content on Brave Search and other search engines with every filter on ([issue #46](https://github.com/T342guy/Quitlock/issues/46)). Settled by the owner: QuitLock keeps its own list of sites that supported browsers refuse ([Sites QuitLock blocks](../guide/browsers.md#sites-quitlock-blocks)), which changes [No list of sites in QuitLock](#ai-chat-sites-and-x-2026-12-25) for two kinds of site.

- **Why these and not adult sites.** Which sites are adult is for the DNS providers to say, and their lists are long and always changing. Here the provider cannot help: the address is a search engine's or an archive's, and blocking it is not a judgement about the site. There are few well-known ones, so the upkeep is small.
- **Every search engine found that nothing locks,** not only the best-known, since the next one is a search away. Those the default filter locks stay open: Google, Bing, DuckDuckGo and Yandex's main sites. Swisscows stays open too, since it says it has no unfiltered results.
- **They follow SafeSearch.** Someone who turns SafeSearch off has said that unfiltered results are fine, so the engines open with it. It needs no new config key, so nothing changes for released desktop programs, and the update brings the list to armed phones.
- **Web proxies, web archives and whole-page translators are always blocked.** They show any site, whatever it is, out of the DNS filter's sight. The Wayback Machine and Google's page translation are useful for much else, which the owner accepted; Chrome's own translation of a page still works.
- **`url_allowlist` overrides an entry,** as `allowlist` does for [the standard blocklist](#the-standard-blocklist-2026-12-20), and for the same reasons.
- **Pages inside other apps are covered too,** by the same list ([Enforcement](../design/enforcement.md#pages-inside-other-apps)). The user's own blocked sites are not: every app could read them there. The owner chose this over covering more.
- **Each entry is approved by the owner,** and was checked against both default filters on the day it was added ([Platform facts](platform-facts.md), item 48).

## Opera is a candidate (2026-12-31)

Settled by the owner ([issue #47](https://github.com/T342guy/Quitlock/issues/47)): a browser is not unsupported for a built-in VPN alone, since VPN extensions in Vivaldi could not connect on an armed phone. Opera, Opera Beta and Opera GX were the only ones listed for that reason, and are candidates now.

- **It changes nothing in a release build,** which suspends candidates until a phone test has passed. A dev build lets them run, so they can be tested.
- **They may still fail that test.** Opera's free VPN is a proxy inside the browser and not an extension, and Opera documents no managed settings ([Browsers](../guide/browsers.md#notes)).
- **Browsers with Tor stay unsupported,** as do those that ignore managed settings: a VPN is not the reason they are.

## Settings in three tabs (2026-12-26)

Owner decision: Settings had become one long page with too much to read, and a feature such as approving with a fingerprint was hard to find in it. It has three tabs: **App**, **Protection** and **Extras**. The main screen stays as it is.

- **Protection is where settings are seen and changed.** Before, a table showed them, and **Propose a change** showed them again on a screen of its own.
- **On or off there is a word, not a switch.** A switch looks done as soon as it moves, and such a change waits for its review and approval. Switches are only for what takes effect at once.
- **Every extra is listed, also one that cannot be turned on yet.** Tapping it says what is missing.

## Approving with the screen lock (2026-12-26)

Settled by the owner: Android's own dialog, for a fingerprint, face, pattern or passcode, can stand in for the owner's phone PIN or password ([Authorisation](../design/authorisation.md#the-screen-lock)).

- **It is another way to give the PIN, with the same power in both modes.** Asking for the PIN itself when a change loosens protection was proposed and rejected: the dialog only says that the owner is there, so it should not change which changes they may approve.
- **This brings back what 2026-12-14 removed** ([Settled defaults](#settled-defaults)). The reason then was that anyone holding a phone without a phone PIN could choose how its owner approves, the screen lock included. Now turning it on takes the phone PIN, so only the owner can.
- **It ends with the screen lock it was turned on with.** Otherwise, someone holding an unlocked phone without a screen lock could set one and approve as the owner. A key in Android's keystore marks the lock and guards nothing: approvals do not need a cryptographic proof from it, since the dialog and what it approves are in the same app.
- **`USE_BIOMETRIC` is the one new permission,** for `BiometricPrompt`. It is granted at install and shows no question. Android's older call for the screen lock needs none, but is deprecated since Android 10. It is used on Android 10 alone, where `BiometricPrompt` loses the answer ([Platform facts](platform-facts.md), item 47).
- **Only what Android rates as strong counts** beside the pattern or passcode, so face unlock may not be offered on some phones.

## A weekly update reminder (2026-12-26)

Settled by the owner: the phone reminds its holder every week to look for an update ([Phone app](../guide/phone-app.md#update-reminder)). Updates that a phone fetches by itself, for the app or for the [standard blocklist](#the-standard-blocklist-2026-12-20) alone, were talked over first and are not built. What speaks against them today:

- **App updates over the air** would go against [One way in](../design/invariants.md#one-way-in), which rules out an automatic or silent update, and need an exception to [No third-party services](../design/invariants.md#no-third-party-services). A bad release would reach every phone by itself, and no phone can go back a version.
- **A blocklist over the air** could be limited to adding names, but a wrong name would suspend an app someone needs, on every phone, and getting it back waits out the delay. App updates already apply at once with the owner's approval, so it would gain little. It can be looked at again if the list keeps changing often and phones stay behind.

About the reminder:

- **It goes by the calendar.** Releases come days or months apart, and the phone cannot know of one, so the reminder never says that there is one. A week counts from the last update or answer.
- **The release page opens in the browser,** only when tapped. QuitLock itself still opens no connection for it.
- **It can be turned off,** since it protects nothing by itself. A dev build, which cannot update itself, shows it only in [tester mode](building.md#tester-mode).

## Apps with a VPN, and browsers that hide (2026-12-26)

Settled by the owner: an armed phone suspends every app with a VPN, and finds browsers by more than the links they open ([Enforcement](../design/enforcement.md#app-rules)). A list of names is always behind the store, and the lock on VPN settings has gaps ([Platform facts](platform-facts.md), item 7).

- **`allowlist` is the way out for an app with a VPN,** as for the standard blocklist, so allowing one waits out the delay. Some useful apps have a VPN beside what they are for, such as security apps and password managers. That is the price, so the Arm screen names every app it will suspend, while allowing one is still free.
- **It covers armed phones at the update.** An app with a VPN is suspended at the first check after it, as with the standard blocklist.
- **Browsers are judged by the browser rule alone.** A supported browser with a VPN of its own, such as Brave once it is verified, would otherwise need an entry on another list, and an allowed one two.
- **Apps that came with the phone are left alone** by the VPN rule and by the new signs of a browser. What each maker's apps declare cannot be checked from here, and suspending the wrong one could break the phone ([The phone stays usable](../design/invariants.md#the-phone-stays-usable)). What is left is a maker's own VPN app on Android 10 and 11 ([Open items](open-items.md)).
- **Tor alone does not make an app a browser.** That was the first idea. Of 23 apps found with Tor inside, 18 were neither browsers nor VPN apps, but mostly wallets and messengers ([Platform facts](platform-facts.md), item 45), and keeping someone from their money for days is worse than missing a browser. So the app must also call itself a browser or a dark web app. Handling web searches was dropped as a sign for the same reason.
- **Twelve apps from the Play Store are named as well,** as a backup, approved by the owner the same day: eleven browsers with Tor or a proxy in the [browser table](../guide/browsers.md#at-a-glance), and InviZible Pro on the [standard blocklist](../guide/app-lists.md#the-standard-blocklist). Only their store pages were read.

## Wi-Fi (2026-12-26)

The first peer connection: a computer that was set up can reach the phone over the local network ([Connecting](../design/connecting.md#wi-fi), [Wi-Fi link](../protocol/wifi.md)). The owner decided these on 2026-12-18 and 2026-12-19, and on 2026-12-26 to finish it:

- **Off by default.** Setup offers it, with the box not ticked. In 1.0.0-rc5 it was only a setting of the config, `connect.wifi`; now the phone has [a switch](#wi-fi-is-a-switch-on-the-phone-2026-12-26).
- **The phone listens only while QuitLock is open,** and for 3 minutes afterwards, so that someone at the computer has time to finish. A service listening all day would be more convenient and leave a port open all day.
- **The phone is found by its device ID** and announces nothing. A service name on the network (mDNS) would tell every device there that this phone runs QuitLock.
- **`ACCESS_LOCAL_NETWORK` is the one new permission.** Android 17 needs it to listen. The user is asked with Android's own dialog, once, when QuitLock is open with Wi-Fi on. A device owner could grant it to itself; that was rejected, as it would hide something the user should know ([No stealth](../design/invariants.md#no-stealth)). Refused, the phone says that Wi-Fi needs it, and a cable works as before.

Settled while building it:

- **A link certificate, not a paired list on the phone.** The person's key signs the computer's link key, and the phone checks that signature. So the phone keeps no list of computers and nobody types a code, and removing a key shuts out its computers. **Forget computers on Wi-Fi** is one time after which older certificates stop working, not a list to pick from.
- **Setting a computer up needs a cable,** once. The computer learns the phone's Wi-Fi key there and refuses any other from then on, so nobody on the network can pose as the phone.
- **Noise XX by `snow` on the computer, and by hand on the phone.** The phone's side is short, uses X25519 and ChaCha20-Poly1305 from the library it already has, and is held to test vectors made by an implementation apart from it. TLS would need certificates that nobody could check.
- **The computer tries a cable first.** A phone that is plugged in is answered at once, and Wi-Fi is tried when no cable reaches one.
- **`if-addrs` on the computer** lists its networks, which the standard library cannot. It is small and has no dependencies on Linux but `libc`.
- **Port 45617,** or a free one when another app has it: the reply to the probe carries the port. An address can be typed for networks that do not pass broadcasts on.

Left for later: IPv6, and a list of the computers that were set up on the phone.

## What monitoring is (2026-12-25)

Owner decision. [No monitoring](../design/invariants.md#no-monitoring) said that QuitLock never records, stores or sends "what the user browses or which apps they use", and left open what else counts, such as the list of installed apps. It now defines the word: **recording, keeping or sending what someone does with their phone**. The definition allows nothing new by itself.

**Which apps are installed is not monitoring,** and not private from a computer the phone is connected to (owner, the same day). Having an app is not using it. The desktop app needs the list to offer apps by name rather than by package ID. The other choices were to keep the list on the phone, or to ask on the phone each time. It goes only to a computer that asks over USB ([The apps](../protocol/sessions.md#the-apps)): a group's own server is never told, since nothing there needs it.

## A group's own server (2026-12-24)

Owner decision: a group may host a server for itself, and the holder of a phone may join it. It becomes a named exception in [No third-party services](../design/invariants.md#no-third-party-services).

The rule was written against depending on a controlling or paid service, run by someone else. A group's own server is neither: it is optional, the holder joins it from the phone, and the phone keeps full control. So it is allowed on these terms:

- **Off by default, and never needed.** Everything QuitLock does works without one.
- **The server decides nothing.** It carries signed changes and shows what the phone reports. The phone checks every bundle as it always does, and shows a change to the holder before it reaches the acceptance path. The one thing added without asking is a partner's signature on the exact change already waiting on the phone.
- **It learns what a connected computer can read:** the status, the config, the waiting change and the event log, with the names of apps QuitLock acted on. It also learns the phone's model, Android version and condition, such as its battery and free storage. The app log goes only when the holder sends it. [No monitoring](../design/invariants.md#no-monitoring) is unchanged.
- **Leaving is instant, and needs nobody.** Partners stay partners, since removing one is loosening.
- **Private keys stay with the partners,** never on the server.
- **No alerts and no remote cancel,** as before.

The server is a project of its own, QuitLock Circle. The app's side was built the same day ([Connecting](../design/connecting.md#a-groups-own-server)), with these choices:

- **The shared code lives in this repository,** in `android/circle`, and the server's project builds it from here (owner decision). The app must build from its own source alone, and a format kept in two places drifts apart.
- **One file may use the network,** `CircleTransport.kt`, and `scripts/check-invariants.sh` names it. It uses Android's own `HttpURLConnection`: an HTTP library would be the app's largest dependency, for one kind of request.
- **No new permission.** So a server only on the home network should not work on Android 17, which wants `ACCESS_LOCAL_NETWORK` for that. (Since 2026-12-26 QuitLock asks for it for [Wi-Fi](#wi-fi-2026-12-26), so there it depends on the user's answer.) A group's server needs a public address anyway for leaders who are far away.
- **No notification for new items.** Nothing in the inbox is urgent, and the main screen counts them. The app holds `POST_NOTIFICATIONS` for [countdowns](#countdowns-in-the-notifications-2026-12-18) only.
- **It is a beta** (owner, 2026-12-25): it is merged and in every build, with a **Beta** tag on the phone and in the book, since it is still being worked on. The tag also says that its format is not yet part of the promise to released phones ([Versions and compatibility](../protocol/compatibility.md#a-groups-own-server)). It loosens no invariant. What has to happen before the tag goes is in the [roadmap](roadmap.md#planned).
- **The history names no group and nobody in it,** only the steps: the desktop programs and every partner can read it, and so can the next group.

## Newest Kotlin and Java (2026-12-24)

Owner decision: the phone app stays on the newest stable Kotlin and Java, not only Java's long-term versions. It moved from Kotlin 2.4.21 to 2.5.0, and from Java 17 class files, built with Java 21 in CI, to Java 27 for both ([Building](building.md#kotlin-and-java)).

- **What it costs:** a version that is not long-term gets fixes only until the next one is out, so Java has to move every six months. Java 27 is due to be replaced about March 2027.
- **What was checked:** the release APK refers to no Android or Java method missing on Android 10 that it did not refer to before, and the device tests pass on API 29 and 36.
- **Tracemark** is built with Kotlin 2.4.21, which a newer Kotlin can use.
- **CodeQL** may take a while to read a new Kotlin. Its scan failed from the day of the move, so since 2026-12-25 it scans a build with the newest versions it reads ([Building](building.md#codeqls-kotlin-and-java)). Leaving it to fail until GitHub catches up, as first decided, left the app unscanned.

## Registering with Google for developer verification (2026-12-24)

Owner decision: register, rather than count on an exemption. From 2027 Android will refuse to install or update apps whose developer has not registered with Google, on certified phones, unless the phone is managed. QuitLock's phones have a device owner, but Google describes managed phones as enrolled through a management service, which these are not, and has not said whether one set over adb counts ([Platform facts](platform-facts.md), item 27). If it does not, an armed phone running an unregistered QuitLock could be updated only over adb, in a debugging window, or after an exit.

The owner signed up the same day; Google's identity check is pending, and `org.quitlock` is registered after it ([Releasing](releasing.md#registering-with-google-once)). It has to be full distribution: the free kind of account covers 50 devices, too few for a public app. Nothing in QuitLock changes, and it is still published on GitHub, not Google Play.

## AI chat sites and X (2026-12-25)

The owner found that an AI role-play chat site gets past the default DNS filter, and that X shows explicit images ([Content inside apps](../guide/content-in-apps.md)). Settled by the owner:

- **The default DNS filters stay as they are,** and the sites Cloudflare misses are reported to Cloudflare. The owner did so the same day: Cloudflare had them as "Adult themes", and the owner asked for "Pornography". CleanBrowsing's adult filter first, with Cloudflare as the fallback, would refuse most of these sites today and is about as fast, but it also refuses a sex education site ([Platform facts](platform-facts.md), item 40). Until Cloudflare acts, the guide says how to block such a site and how to change the filter.
- **No list of adult sites in QuitLock.** It would work only in supported browsers and would need constant upkeep, and the classification stays the providers' job, as with Chrome's adult-site filter. Until 2026-12-31 this said no list of sites at all; [search engines and copies of pages](#sites-quitlock-blocks-2026-12-31) are now the exception.
- **Block a service** in Settings, on the phone and in the desktop app, adds a service's app and web sites to the config's own blocked lists in one step. X, Bluesky, Reddit, Tumblr and Pixiv are offered, each approved by the owner. It is a shortcut, not a rule: nothing is blocked until someone chooses it. It needs no new config key, so it works with every released phone.
- **X is not on the [standard blocklist](#the-standard-blocklist-2026-12-20).** Having adult content among other things is still not a reason by itself to suspend an app on every phone.

## The name and message Android shows (2026-12-22)

Android said the phone belonged to "your organization", and showed its stock text for a blocked action. The owner chose the name **QuitLock** and the message "QuitLock has blocked this action.": short, and not overbearing. Both are set before arming too, since they block nothing and say which app manages the phone ([Enforcement](../design/enforcement.md#what-android-says)).

## The standard blocklist (2026-12-20)

Settled by the owner: QuitLock keeps its own list of apps to suspend, beside the config's, so an app found to get around the filter can be blocked on every phone by a new release ([Apps QuitLock allows and blocks](../guide/app-lists.md)).

- **The config's `allowlist` overrides it**, and adding a name there is loosening, so it waits out the delay and needs the partners. A list that nothing could override would make QuitLock's mistakes permanent on a phone; one the owner could override at once would block nothing.
- **It covers apps installed before arming**, like the config's blocklist, since such an app gets around the filter however it arrived.
- **Each entry is approved by the owner.** Candidates are researched first and shown to the owner before they are added. The first ones, approved the same day, are eight proxy and tunnel apps: Orbot, Psiphon, v2rayNG (both its builds), Shadowsocks, Clash Meta, sing-box, Hiddify and NekoBox. Their VPN modes are already locked, so they matter for the proxies they can run without one.
- **Two apps with their own DNS** (approved 2026-12-23): Pix-EzViewer (both its package names) and Pixiv-MultiPlatform, two Pixiv apps on F-Droid, which is trusted by default. Their source shows they can look names up over DNS over HTTPS, out of the filter's sight; Pix-EzViewer does so by default. Neither DNS filter blocks Pixiv today ([Platform facts](platform-facts.md), item 38), so the entries matter for what the filter could no longer do if it did. Being an app for a site with adult content is not a reason by itself: other Pixiv apps are not listed.
- **Nineteen more** (approved 2026-12-26), found by looking for ways around the filter. Seven have DNS over HTTPS as a setting and load from sites with adult content among others: five comic readers, a torrent search and a Pixiv app. Two are proxies without a VPN, which the [rule for VPN apps](#apps-with-a-vpn-and-browsers-that-hide-2026-12-26) does not find. Ten hold a whole other system, Linux or a second Android, with a browser and DNS that QuitLock has no hold on. Most come from F-Droid, which is trusted by default.
- **Names, not a rule, for these.** Having DNS over HTTPS in the code would also catch a password manager, a weather app and music players, and the library for running Linux is in code editors too ([Platform facts](platform-facts.md), item 46). A general terminal app that can be made into a Linux desktop, with some work, is left alone for now, since many people need theirs for their job.

## Moving phones to the new filters (2026-12-20)

Settled by the owner, for this one update: a phone whose config uses CleanBrowsing's Family filter is moved, at the first start of the new app, to Cloudflare's filter for families, with CleanBrowsing's adult filter as the fallback unless it has a fallback already ([The default DNS filters](#the-default-dns-filters-2026-12-20)). Otherwise every phone set up with the old default would have to send a change and wait out the delay to have Reddit and YouTube back, which the owner wanted to spare its users.

- **An exception** to [One way in](../design/invariants.md#one-way-in) and [Loosening waits, tightening is immediate](../design/invariants.md#loosening-waits-tightening-is-immediate): the config changes without a bundle and without the delay, and a move to a filter that blocks less counts as loosening by the rules. The owner approved it for this update only. It runs once; a flag on the phone remembers that it has (`DnsMigration`, `Core.migrateDnsOnce`).
- **Only that one host.** A phone on any other filter, or set up after the update, is left alone. So is a config change counting down that moves to the old filter from another one, which is the owner's own choice. A countdown that keeps the old filter is moved too, or it would bring the old filter back when it applies; its time left does not change.
- **A change waiting for approval** cannot be moved, since it is signed as it is. If it applies later with the old filter, moving off it is an ordinary change.
- The history shows a `dns_migration` entry, then the new config.

## The default DNS filters (2026-12-20)

Settled by the owner: Cloudflare's filter for families (`family.cloudflare-dns.com`) by default, with CleanBrowsing's adult filter (`adult-filter-dns.cleanbrowsing.org`) as the fallback. CleanBrowsing's Family filter, the default before, blocked Reddit and put YouTube in Restricted Mode, which is more than QuitLock sets out to block ([Overview](../design/overview.md)). Both new filters block adult sites and leave those open ([Platform facts](platform-facts.md), item 34). Cloudflare's still forces SafeSearch on Google, Bing and DuckDuckGo, as Chrome's own setting (`chrome.force_safesearch`) does in Chrome. CleanBrowsing's adult filter was the fallback found on another provider that serves DNS over TLS and blocks the same kind of thing; Mullvad's public DNS had closed.

## A fallback DNS filter (2026-12-20)

Settled by the owner: the config may name a second DNS filter, from another provider, used only while the first does not answer, and the phone may read whether its network works to know when ([Enforcement](../design/enforcement.md#the-fallback-filter)).

- **Why:** with one filter, an outage at the provider leaves the phone with no name resolution at all, since it fails closed. That is a way to be locked out of the phone's ordinary use, which [The phone stays usable](../design/invariants.md#the-phone-stays-usable) is against.
- **Another provider:** one provider's outage would most likely take both of its hosts down. Both sides refuse a fallback whose registered domain is the primary's ([Config](../design/config.md)).
- **`ACCESS_NETWORK_STATE`** (owner, 2026-12-20). A permission to read network state, not to connect. Without it the phone cannot tell a filter that does not answer from no network at all, which only shows in Android's own judgment of the network ([Platform facts](platform-facts.md), item 33). Kept to one file, `NetworkState.kt`, which `scripts/check-invariants.sh` holds to reading.
- **Changing the fallback loosens**, like the primary: adding one gives Android a second host that may filter differently.
- **The numbers:** two minutes for a move to settle, long enough for Android to judge the network again; an hour before trying a fallback that did not help, so a network with no internet costs two history entries an hour, not one every few minutes.
- **Not done:** a local DNS proxy or a VPN that would switch between filters per lookup. Either means networking code on the phone, against [No third-party services](../design/invariants.md#no-third-party-services)' check, for a gain only in the minutes before a switch.

## App updates apply at once (2026-12-19)

Until now an app update was a loosening change: on an armed phone it waited out the delay, and in partner mode it needed the partners. The owner decided updates apply at once, with the owner's approval alone, while QuitLock is in its release preview and fixes have to reach phones: a fix for Galaxy Watch and Galaxy Buds plugins suspended on a One UI 9 phone would otherwise have waited days. The phone still installs only its own app, signed with the same certificate, at a version no lower than its own, so for anyone without the release key only a genuine later release gets in. The owner accepted the cost: whoever holds the release key could replace QuitLock at once on a phone whose owner signs the update, their own included ([Threat model](../design/threat-model.md#supply-chain)). Phones running 1.0.0-rc1 or earlier keep counting an update as loosening until they are updated, and the desktop programs tell the two apart by the phone's version. This changes [Loosening waits, tightening is immediate](../design/invariants.md#loosening-waits-tightening-is-immediate).

## Essential apps (2026-12-19)

On the same phone, Galaxy Wearable and Samsung's Buds manager installed their plugins themselves, and the install policy suspended them, since neither is a trusted installer. The owner asked for a list of apps QuitLock never suspends. It passes the install policy only, never the blocklist or the browser rule, and goes by signing certificates, not names: a list of the two plugins with their certificate, and, also approved by the owner, any app signed with Samsung's certificate that another app signed with it installed, so the next watch's plugin is covered too ([Enforcement](../design/enforcement.md#app-rules)).

## Countdowns in the notifications (2026-12-18)

Owner decision. The app holds `POST_NOTIFICATIONS`, so that a running countdown can show in the notifications with a way to cancel it ([Phone app](../guide/phone-app.md#notifications)). Until now QuitLock asked for no notification permission, and on Android 13 and later its connection notice reached only the Task Manager.

- **Asked once, after arming,** with a card on the main screen, because Android 13 and later only lets an app ask in a dialog. Settings opens the system's notification settings from then on, since Android does not say whether its dialog keeps showing after refusals ([platform facts](platform-facts.md), item 42). Rejected: granting the permission to itself as the device owner, which would show notifications nobody chose to see.
- **The countdown never depends on it.** The delay engine tells the notification of every save through `WatchedPendingStore`, which drops whatever the notification code throws, so a countdown always starts, applies and can be cancelled ([Cancel always works](../design/invariants.md#cancel-always-works)).
- **Cancel opens the main screen's confirmation** rather than cancelling from the notification, so a stray tap in the notification shade does not drop a change.
- **It names nothing on the lock screen,** and its text names no app or site anywhere ([No monitoring](../design/invariants.md#no-monitoring)).

## The invariants regrouped and named (2026-12-18)

Owner decision. The [invariants](../design/invariants.md) were a list of 13, numbered in the order they were written, and cited by number in pages and code that no check could follow. They are now 17, in five groups, each with a name. Pages and code cite them by name, so `scripts/check-docs.sh` catches a citation to one that was renamed. No behaviour changed.

| Before | Now |
|---|---|
| 1, Loosening is delayed unless the owner and enough partners agree | Loosening waits, tightening is immediate |
| 2, The holder of the phone can always get out | Always a way out |
| 3, No stealth | No stealth |
| 4, No monitoring | No monitoring, and No third-party services |
| 5, Release builds contain no instant-removal code | No instant removal in release builds |
| 6, Nothing is enforced until the user arms it | Nothing is enforced until it is armed |
| 7, Shortening the delay is itself a loosening change | Loosening waits, tightening is immediate |
| 8, Signatures are checked over the exact bytes received | Signatures cover the exact bytes received |
| 9, Every signed command is bound to one device | Bound to one phone, numbered, and expiring |
| 10, App updates are a loosening change | Loosening waits, tightening is immediate, and One way in |
| 11, Teardown reverses everything | Teardown is complete |
| 12, Security never depends on the transport | One way in |
| 13, While armed, adb is on only during a debugging window | adb is off while armed |

- **Five promises became invariants.** QuitLock already kept them, but only a design page said so: Cancel always works, The phone stays usable (the never-suspend rule of milestone 14), Released phones stay reachable (until now a rule in [Contributing](contributing.md)), When unsure, it loosens (the classifier's default), and Partners need the owner. Each one guards against loosening early or trapping the user.
- **No third-party services, peers allowed.** Invariant 4 said the app's own code opens no network connection, apart from the dev build's log stream. The owner replaced that with a wider rule: QuitLock relies on no server, account, relay or cloud service, but its own devices may talk to each other directly, for example over a local network. Today's uses of a network are named exceptions: the DNS filter, the desktop's GitHub download and its DNS check, and the dev build's log stream. The app still contains no networking code, and `scripts/check-invariants.sh` still checks that. The first peer connection will change the check in the same change, under an owner decision. So a connection for Windows over the local network no longer needs an invariant changed, only that decision.

## Social media (2026-12-18)

Owner decision. QuitLock's one social media account is on Bluesky, with the project's domain as its handle: [@quitlock.org](https://bsky.app/profile/quitlock.org), tied to quitlock.org by the DNS record `_atproto`. QuitLock has no account on X (Twitter), and the pages say that an account there, or anywhere else, that claims to be QuitLock is not official.

- [Official accounts](../socials/official-accounts.md) is the full list. A new account is added there, and to the header links in `docs/astro.config.mjs`, when it opens.
- The README, the home page and Questions and answers point to it, as does the Bluesky icon in the site's header.

## How QuitLock describes itself (2026-12-18)

Owner decision. QuitLock is described by what it does, not by who it is for or what they are leaving behind: it gets in the way of adult content and stays out of the way of everything else. It is not a perfect blocker and does not claim to be. The pages had said it was "for people quitting porn" and spoke of relapses, urges and moments of weakness; the owner asked for a less sensitive framing.

- The person the [threat model](../design/threat-model.md) guards against is the user **acting on impulse**, not "during an urge". The meaning is unchanged: the holder of both devices, who knows every secret and wants a quick way out now.
- No recovery-programme words: a partner is "a friend or family member", not a sponsor or group leader.
- **Partner mode is recommended,** with at least one partner, and more than one is better still (owner, 2026-12-18): with several, a change does not wait on one person, and one who is gone can be removed by another. It stays optional. Before this, the pages called a partner optional and nothing more.
- The pages still say once that QuitLock is for your own phone. Its design (the holder can always leave, nothing hidden) does not suit watching someone else's.
- The wording rules are in [Contributing](contributing.md#writing). The changelog and older decisions keep their words as history.

## The release key (2026-12-17)

Owner decision. The release signing key was made on the development computer, not on a clean live system as [Releasing](releasing.md#making-the-release-key-once) says, and kept on an encrypted portable drive from then on. While it was there, it sat in an ignored file in the repository folder (never committed) on a btrfs drive, where deleting a file does not reliably erase it, on a computer that runs builds with third-party code. No release had been signed yet. The owner accepted that rather than make the key again; the steps in Releasing stay the way for any later key.

Its certificate SHA-256 is `30560cadc73805cf463e45e444bcafc8ba6895991c8789aa8b548ae36c63f7f5`.

## Made for partners (2026-12-17)

- **A first partner's phone PIN goes with their key** (owner decision). Joining in person in the desktop app has **Also approve on the phone itself**, ticked by default, for a phone with no partner yet. Before, the partner had to find **Send the partner's…** afterwards, and on the owner's first test nobody did, so the phone offered no Approve as the partner. The phone takes a partner `phone_secret` only from its one enrolled partner key, so the app seals it while the key is unlocked, holds it in memory only (never on disk), and sends it once the phone reports the key enrolled. A day later, or once the key is cancelled or the phone gains another partner or a partner phone PIN, it is dropped with a message. The CLI prints the command for it instead of holding anything.
- **One Approvals card for change files.** Which of the two cards to use depended on the role and on how far the change had got. One card opens any change file and offers what applies: approve with a key that has not signed, send to the phone it was made for, or both. An unsigned file can be sent (it is a draft to approve on the phone) but not approved, as before: a partner approves only what the owner has signed.
- **The phone's People screen shows the waiting change,** so a partner key that arrives while the owner is there is confirmed without going back. A new partner key is always confirmed by its fingerprint first, then by a tap or the owner's phone PIN, as the phone allows.

## Device tests after an emulator fails (2026-12-22)

The API 29 job ran for 45 minutes and was cancelled, with nothing kept to show why. The owner asked for the device tests in CI to be overhauled.

- **A broken emulator is told apart from a failing test.** Losing the network used to fail each class in turn, slowly. Now the script stops at once, and the workflow starts over once on a new emulator. Failing tests keep the rule below: one more try, on the same emulator.
- **A class that fails twice for want of the DNS filter also gets the new emulator,** even if the filter answers again, since an outage and a fault in arming look the same from there. A fault fails on the second emulator too.
- **Rejected: a DNS filter of our own on the runner,** which would take the internet out of the tests. Android would have to trust its certificate, so the dev build would arm by rules a release does not have.

## Made for CI (2026-12-16)

- **A device test class that fails is run once more** (owner, 2026-12-16). Passing the second time counts, with a **Flaky** warning that names the first failure; failing twice fails the run. Emulators on shared runners stall for reasons of their own, and the retry keeps those from turning runs red, while the warning keeps an intermittent real failure in sight. Rejected: retrying only hangs and crashes, or never retrying. The removal tests are never tried twice ([Testing](testing.md#in-ci)).
- **A new RustSec advisory still fails CI** (owner, 2026-12-16), in a job of its own, **Security advisories**, so a red there plainly reports a dependency, not the commit. Releases wait for the same check, which they lacked. Rejected: only a warning on ordinary pushes.

## Made for the islands (2026-12-25)

The owner made a second design system, which replaces the petrol look of 2026-12-16 in both apps and on the site. It is in [Look and feel](look.md).

- **Colours are named by what they say,** not by what they look like: held, waiting, loosening. The code reads as the design is meant, and a third look would change values, not names.
- **Inter and JetBrains Mono replace Atkinson Hyperlegible.** Static TTF files from both projects' releases, under the SIL Open Font License 1.1 as before. egui has no font weights, so each weight is a family of its own.
- **The phone asks in sheets of its own, not in Android's dialogs.** On 2026-12-16 the platform's dialogs were kept, because they guard arming, cancelling and leaving, and a theme cannot change how they behave. But a theme does not reach all of them either: Android 16 and some makers draw them in their own type. Now one small class, `Sheet`, asks every question, so there is one thing to get right, and a device test checks that its buttons do what they say and that closing it does nothing. Recovery keeps Android's dialogs, so that it still works when QuitLock's own code does not.
- **The main screen no longer lists the mode, the delay and the DNS filter.** The sentence under the state says what they mean, such as "Loosening any of it needs a partner, and then waits 24 hours". Settings lists them all. While the phone uses the fallback filter, the main screen still says so.
- **The site serves its own fonts,** from the `@fontsource` packages, so a page still loads nothing from another host. The home page keeps all it said; the design's shorter texts were not taken over (owner).
- **The desktop app does not move.** egui cannot tell whether the system asks for less motion, so it could not be turned off for those who need that.

## Made for the new look (2026-12-16)

Replaced on 2026-12-25, above, apart from the way icons are drawn.

- **The owner's design system is the look of both apps** (owner, 2026-12-16): petrol for armed, amber for waiting, brick for lowering protection, grey for not armed, outlines rather than shadows, sentence case. It replaced a first proposal with a green accent. The tokens are in [Look and feel](look.md).
- **Atkinson Hyperlegible Next and Mono are built in** (owner chose the official files): static TTF files, one per weight, from the Braille Institute's repositories at pinned commits. egui has no font weights, so each weight is a family of its own. The fonts are under the SIL Open Font License 1.1, which allows bundling them with any software. Each file carries its copyright and licence in its own metadata, and the licence texts sit beside the files in the source.
- **Icons are drawn, not taken from a library.** The design system names Lucide. Its look is kept (a 24-unit grid, 1.75 strokes, round ends), but each icon is a short path of QuitLock's own, painted by a small reader in the desktop app, so no icon crate or icon font is added.
- **The phone's dialogs keep the platform's dialog,** given the look by a dialog theme. The plan was a dialog of QuitLock's own in place of every platform dialog, 22 of them in 8 files. Those dialogs guard arming, cancelling and leaving, and a theme changes how they look without touching how any of them behaves, so the theme was chosen.

## Not blocking safe mode or a factory reset (2026-12-15)

From milestone 4 the phone set `DISALLOW_SAFE_BOOT` and `DISALLOW_FACTORY_RESET` at arming, and the book and the arming screen said an armed phone blocked safe mode and the factory reset in Settings. The owner decided QuitLock blocks neither: it was never meant to, and the README already said it cannot stop a factory reset. Both restrictions are no longer set. A reset from Settings wipes the phone just as one from recovery mode does, which could never be blocked. No phone ran QuitLock yet, so nothing migrates. Whether the filter stays in force in safe mode was then a [manual check](manual-checks.md#filtering). The owner has since seen on a phone (2026-12-18) that safe mode does not affect QuitLock's protections and QuitLock keeps running normally, so not blocking safe mode costs nothing.

## Made for the first release (2026-12-15)

- **The first signed release is 1.0.0-rc1,** a release candidate: ready to try, with its stability not yet known (owner decision, 2026-12-17). The book and the README call it a **release preview**: ready for use on phones, a preview because its stability is not yet known and it may still have bugs (owner, 2026-12-18). Until then they said "ready for use, but may have issues" and advised a phone you could wipe. The owner added a guarantee the same day: QuitLock is stable enough to let its user out after the delay; it may have other bugs, and one that kept anyone from getting out would be fixed as soon as possible ([Release preview](../advisories/release-preview.md)). It was to be 1.0.0, described as ready for use but with issues still possible; the owner chose a candidate while QuitLock is still in development. Release candidates are built and published like any release ([Releasing](releasing.md#making-a-release)). The v0.1.0 tag of 2026-11-16 was a test of the workflow, signed with a test key and built when the package ID was still `org.quitlock.app`; its tag, draft and key are deleted, and the real key is made before 1.0.0 ([Releasing](releasing.md#making-the-release-key-once)).
- **Releases are never marked as GitHub pre-releases.** Setup and `quitlock update --github` take GitHub's latest release, which skips pre-releases. A release's notes say how far it is to be trusted instead.
- **The signing key is used in a job of its own** that checks out no code and runs no build. Until now the job that held the keystore also ran Gradle and the build's dependencies, any of which could have read it.
- **The tag must match the desktop programs' version** in `desktop/Cargo.toml`, checked before anything is built. Until now every build called itself 0.1.0, whatever its tag.
- **Gradle checks the checksums of the libraries the APK is built from** (`android/gradle/verification-metadata.xml`), most of all Tracemark, which JitPack builds from a Git tag on request. Build tools are trusted by rule rather than listed, so the file stays short enough to review; listing everything Gradle resolves would mean about 250 entries to refresh with every tool update.
- **Time spent switched off still counts towards a countdown** (owner decision, 2026-12-16). Across a reboot, a countdown is credited the wall-clock time since its last checkpoint, so someone whose phone was off waits no longer than the delay. Counting only time the phone is on would close the last gap, but a phone left off for a day would wait a day longer, which would frustrate people more than the gap is worth. The gap is narrow: date and time settings are locked while armed, a clock set while the phone is on is checkpointed at once ([Delays](../design/delays.md#clock-changes)), and what is left is a jump from a spoofed time server while the phone boots.
- **Configured browsers are told never to use a proxy** (`ProxyMode: direct`). A proxy resolves names itself, out of reach of the phone's Private DNS. Chromium lists the policy for Android from Chrome 30 but deprecates it in favour of `ProxySettings`, whose definition could not be read, so `ProxyMode` is used as it stands ([platform facts](platform-facts.md), item 2). The cost: a network that requires a proxy cannot be browsed in those browsers ([Known limits](../guide/limits.md)).
- **Compatibility code for things that never shipped is dropped** (owner choice): the old single `partner_key` in the status reply, the tester build's words in the event log, and the migration of a single stored partner key, which now counts as damaged state (assumed partnered) and is cleared on save. No phone runs QuitLock yet, so the first release, 1.0.0-rc1, is the baseline; from then on released phones are kept reachable ([Compatibility with released phones](../protocol/compatibility.md#compatibility-with-released-phones)).
- **The verifier keeps its "partner known only by a phone PIN" branches,** although they were planned to go with the rest. Damaged stored state, partner keys lost but the partner's phone PIN kept, still reaches them. Without them such a phone would count as solo, and the owner could enrol a second key of their own as the "partner". When unsure, a change loosens, so they stay.
- **Setup installs the app release of the same version as the desktop program** (tag `v<version>`), and falls back to the latest release with a warning if there is none. An app newer than the program might speak a protocol it does not. Updates (`update --github`, the desktop app's **Update from GitHub…**) still take the latest release.
- **An update is checked before anything is signed,** by the CLI and the desktop app alike (`desktop/core/src/update.rs`): the same package as the phone, release-signed for a release phone, and not older; the same version only when asked (`--reinstall`, **Send it again**). Otherwise a phone would refuse it only after the delay was over.
- **The status reply lists the suspended apps while armed,** so the computer can show them and allow one. It names only apps the event history already names. It is an added key that older readers ignore, so it is not a breaking change.
- **The desktop app writes the udev rule with `pkexec`** (owner decision), for that rule only, after showing it and asking. It is offered when a connection fails because Linux will not let the person open the phone over USB; without `pkexec` it shows the commands to type. One `pkexec` call writes the rule and reloads udev, so the password is asked once; the rule goes in as an argument, never as part of the script ([platform facts](platform-facts.md), item 26). Until now the app never ran anything as an administrator, and every Linux user of an armed phone needed the CLI for this one step. The CLI keeps `sudo`, which asks in its terminal.
- **The desktop programs log with `tracing`,** set up in `desktop/core/src/logging.rs` ([Debugging](debugging.md#desktop-programs)). The owner asked for logging in all new and changed code, as the phone has with Tracemark. `tracing` was already in the build through the window library, so only `tracing-subscriber` is new, with its `fmt` and registry parts and none of `env-filter`, which brings a regular-expression engine. `QUITLOCK_LOG` names a level, and the filter is fixed to QuitLock's own crates. The CLI logs only when asked, since the terminal is the person's own. The desktop app always keeps a small log file at Info, replaced at each start, because on Windows it has no terminal and asking people to set a variable before opening an app is too much.

## Made for contributors (2026-12-14)

- **Commit subjects follow Conventional Commits,** with the old area prefixes as scopes (`fix(gui): …`). The owner asked for it. The type lets release notes and the next version number come from the history (git-cliff, `cliff.toml`), and makes the history searchable by kind. `scripts/check-commits.sh` checks it in CI and, optionally, as a commit-msg hook. Earlier commits are left as they are.
- **Release notes are generated; the book's changelog is not.** The notes list commits, grouped by type, on each draft release. The [Changelog](changelog.md) keeps telling each milestone's story by hand.
- **git-cliff runs from npm at a pinned version, in a job with read access only,** so a compromised package could not touch the release or its signing secrets.
- **The user guide is split for two readers:** "Start here" pages in plain words, with the desktop app first, and the technical groups (How it works, Protocol, Development) marked and collapsed in the sidebar.
- **`CLAUDE.md`** at the root gives AI coding agents the project's rules, checks and limits, pointing into this book rather than repeating it.

## Made for the documentation site (2026-12-08)

- **The book is built with Starlight (Astro), not mdBook,** and served by Cloudflare at docs.quitlock.org. The owner asked for a builder suited to Cloudflare. Starlight brings search, a preview site for each branch on Cloudflare, and is maintained by Astro's team, now part of Cloudflare. mdBook was chosen on 2026-11-17 as a single Rust program with no Node.js; the book now needs Node.js to build, pinned by `docs/package-lock.json`.
- **The pages stay in `docs/src/`,** read by a glob loader, rather than in Starlight's `src/content/docs/`: code, scripts and workflows cite pages by that path, and `scripts/check-docs.sh` checks those citations.
- **The pages stay plain Markdown that reads well on GitHub:** links between pages are relative `.md` links, callouts are GitHub's `> [!NOTE]`, and `SUMMARY.md` gives the sidebar's order. Plugins in `docs/site/` turn them into site links, Starlight's asides and the sidebar. Only the title moved, from a `# Heading` into front matter, as Starlight needs.
- **Old addresses keep working.** Astro's `preserve` build format writes `guide/install.html`, the mdBook address, and links to `/guide/install`, which Cloudflare serves from that file; it redirects the `.html` form there.
- **The book is served at quitlock.org (2026-12-14),** the bare domain, instead of docs.quitlock.org, at the owner's request. Paths stay the same.
- **Cloudflare serves the book as a Worker with static assets, not on Cloudflare Pages (2026-12-14).** Workers Builds runs `wrangler deploy` for `main` and `wrangler preview` for other branches; `docs/wrangler.jsonc` holds the settings both need.

## Made for groups (2026-12-03)

Asked for so a church youth group could use QuitLock, with two leaders as partners for each member.

- **Up to ten partners** per phone, each with a key of their own. A partner phone PIN or password stays possible only with at most one partner key: it would not say whose it is.
- **The member is always needed to loosen.** Partners alone can never loosen protection; they can only approve, and, when the rule says so, tighten.
- **The partners' rule** sets how many partners a loosening change needs (then the delay), how many make it apply at once, and how many may tighten without the member. **This amends the invariant now called [Loosening waits, tightening is immediate](../design/invariants.md#loosening-waits-tightening-is-immediate):** at once is off by default, needs the owner too, and a weaker rule always waits.
- **Approvals are by key only** for several partners; the phone takes no per-partner PIN.
- **A change sent with enough approvals for the delay starts counting down at once;** the phone does not hold it for more. Signatures for at once are gathered in a file first.
- **Damaged rule:** all partners, never at once, no tightening by partners.

## Made for the desktop app (2026-12-02)

- **One library, two programs.** `desktop/core` (`quitlock-core`) holds every operation; `desktop/cli` (`quitlock`) and the desktop app only ask questions and show answers. The library prints nothing and depends on no terminal or window library, which `scripts/check-invariants.sh` checks. Emphasis in the library's text goes through a painter each program installs (`style.rs`), so the CLI keeps its colours and the app gets plain text.
- **The desktop app is a second program, `quitlock-gui`,** rather than a window inside `quitlock`. On Windows a program is either a console program or a window program; one that is both opens a console window behind the app, or loses its output in a terminal. Two programs keep each simple, at the cost of a second download.
- **egui with OpenGL (glow),** for one look on Windows and Linux, a single file with nothing to install, and no web engine. Rejected: a web view (Tauri), which brings a browser engine and JavaScript to a program that holds signing keys; GTK or Qt, which Windows lacks. Native file dialogs (rfd) were left out too, since on Linux they need GTK or an async runtime that cargo-deny bans; the app has a small file chooser of its own.
- **On Linux the desktop app is a glibc program,** since a window needs the system's OpenGL and display libraries, which a static musl program cannot load. It is built on the oldest Ubuntu runner for an older glibc.
- **Cancelling stays on the phone.** The app shows a countdown or a waiting change and says to tap Cancel on the phone. Cancelling from a computer would need a new kind of bundle, and adds nothing: anyone holding the phone can already cancel.
- **What the app does that the CLI asks about, it asks about too:** it removes users and profiles only after a confirmation, sends a DNS filter that does not answer only when told to, and runs nothing as an administrator except to write the udev rule, after asking (2026-12-15, below).
- **Dependencies are checked with cargo-deny** (`desktop/deny.toml`): RustSec advisories, GPL-compatible licences, crates.io only, and bans on a second TLS or HTTP stack and on async runtimes, so the rule that only the GitHub download and the DNS filter check use the network stays checkable as the app adds crates. Its first run found RUSTSEC-2026-0620 in curve25519-dalek 5.0.0; QuitLock never builds the affected AVX-512 backend, and 5.1.0 is used now.

## Made after the first phone test (2026-12-01)

The owner's first armed test on a real phone (Android 13) found the CLI hanging, setup's settings never reaching the phone, and a main screen that contradicted itself. Decisions, each confirmed by the owner:

- **Sessions are gone; the phone answers while it is unlocked, with no tap.** A session had to be opened on the phone before every command; the CLI then waited up to 5 minutes for it, which looked like a hang, and each command used up the session. Unarmed and in dev builds the tap protected nothing, since adb was on anyway. Now a command connects, works and disconnects. Requiring the phone to be unlocked keeps an idle phone from answering whatever it is plugged into. Every change still needs a signature, so serving without a tap adds no way out.
- **The 5-minute USB debugging tap stays for armed phones** (renamed **Allow USB debugging**), with its limit, tamper watch, self-check and log entries, because an adb shell is still a shell. The invariant now called [adb is off while armed](../design/invariants.md#adb-is-off-while-armed) is unchanged in substance.
- **The CLI fails at once** when adb says the phone is unauthorised, offline or not permitted, with what to do, instead of waiting. It waits only for the phone to be unlocked and for Android's accessory chooser.
- **`--transport auto` uses adb first** when the phone has it on, and the USB accessory only otherwise, so a phone that adb reaches is never switched out of file transfer.
- **Running setup again on an enrolled phone sends the settings as a config change,** signed with the enrolled owner key, instead of stopping. Setup saves the settings to `quitlock.toml` before touching the phone and reads them back afterwards.
- **The phone shows no settings until some have arrived,** instead of the defaults it would enforce, so a failed enrolment is visible.

## Made in milestone 14 (2026-11-18)

- **A hard never-suspend rule, decided on the phone.** A blocklisted keyboard could leave a phone with a password screen lock impossible to unlock, and undoing it needs the CLI, which needs the unlocked phone: a lockout only a recovery wipe ends. The phone works out what it needs each time it applies the rules, rather than trusting a fixed list of names, because names differ between makers and an absent system app's name can be taken by a sideloaded app. Exempting every system app was the alternative; rejected, since some system apps are browsers. Role holders installed after arming are protected only when they are the last one left, which leaves a narrow, visible gap (a browser that is the only keyboard) in exchange for never locking the owner out.

## Made in milestone 13 (2026-11-17)

- **Sessions over the USB accessory last 15 minutes; with adb, 5.** The 5-minute limit exists because adb is a shell on the phone. An accessory session exposes only the session protocol, where every change needs a signature, so its length gives no extra way out, and 5 minutes was tight for `quitlock setup`, `dash` and a partner reading a review. Changed the invariant now called adb is off while armed. Superseded 2026-12-01: there are no sessions; the adb window keeps its 5 minutes.
- **Config changes can start on the phone** (Propose a change, and Allow for a suspended app), behind the owner phone secret. Replaces "no config editing on the phone". It adds no way out: a phone-made change is exactly a `config push --draft` approved with the owner phone secret, so loosening still waits and still needs the partner. Closes milestone 6's gap that allowing an app needed a computer.
- **Settings are display preferences only,** stored apart from enrolment (`quitlock_settings`), so nothing there can weaken protection. No adb default: adb stays a choice made on the phone each time.
- **The theme setting** applies through a configuration override in every QuitLock screen, rather than `UiModeManager.setApplicationNightMode` on API 31 and later: one way for every API level.
- **Screens keep their state across rotation** (`configChanges`), rather than saving and restoring each pending step: the screens are built in code, so nothing needs reloading, and a dialog's answer is not lost.
- **The developer tools change state directly** (finish a countdown, drop a waiting change). They exist only in dev builds, which can be removed instantly anyway.
- **The CLI asks "Send it?" before a loosening change** that will start a countdown, an exit, a key change and, on a phone running 1.0.0-rc1 or earlier, an update while armed. Tightening changes are sent without asking. `--yes` skips it for scripts.
- **The setup wizard checks the recovery phrase** by asking for three random words, which can be skipped by typing `skip`.
- **The spec is retired for this book.** It was a brief for building QuitLock; the book describes it as it is. Amendment notes moved out of the normative pages into this log.

## Owner amendments, earlier

- **The holder of the phone can always get out by re-pairing** (2026-11-15, the invariant now called [Always a way out](../design/invariants.md#always-a-way-out)). Originally a keyless exit started on the phone. Replaced by "Pair a new key" plus the CLI's signed exit, which in solo mode gives the same total delay with one way out instead of two. Partner mode keeps a 72-hour minimum on re-pairing, so the owner cannot drop the partner at once.
- **`INTERNET` is held for the Private DNS call** (2026-11-14, then part of No monitoring; since 2026-12-18 [No third-party services](../design/invariants.md#no-third-party-services)). Originally forbidden outright, which made the documented call impossible: it tests the resolver from inside the app. What this costs: "no monitoring" used to show in the manifest alone; it now rests on the source containing no networking code, which the build checks and a reader can confirm.
- **The CLI may download a release from GitHub** (2026-11-15). The only network code in the project, in the CLI; the phone stays offline, and a download goes through the signed update path. It trusts nothing it fetches: `SHA256SUMS` only catches a damaged download; the signer checks, the owner's signature and the delay protect the phone.
- **People and approvals** (2026-11-15, milestone 9): phone secrets for both people, waiting changes, three ways for a partner to join and to approve, recovery phrases. Before, approval meant a signature only.
- **`config` bundles may name the config they replace** (2026-11-15, milestone 8), so a partner is shown exactly what changes, and an approval cannot be reused once the config has moved on.
- **Sessions over the USB accessory** (2026-11-17, milestone 12), with adb kept as the fallback. Since 2026-12-01 adb comes first when the phone has it on, and there are no sessions. Windows keeps adb: its MTP driver blocks the switch, and the alternative (libusb with the UsbDk driver) would need every user to install a driver. Both transports were offered in every session, and are on every connection now. The accessory stays open between connections, because a closed accessory cannot be reopened while a read on it is blocked; while plugged in, the phone stays in accessory mode and file transfer is off.

## Protocol and keys

- **Canonical JSON payloads** (milestone 0): one encoding per value, anything else rejected. Two parsers that disagree (duplicate keys, say) would let a bundle show one thing and do another. Signatures are still verified over the received bytes.
- **A binary envelope** (`QLB1`) rather than a text format.
- **Every signature must be valid and from a known key;** one good and one bad is rejected.
- **`sequence_in_future`:** more than 24 hours ahead of the phone's clock is rejected, since one far-future bundle would otherwise block all later ones.
- **Enrolment is self-signed** by an owner key it lists.
- **Bundles last 24 hours;** those that need a partner, and drafts, 7 days.
- **Small-order keys are not rejected** (milestone 2); unreduced S is. The two libraries do not promise the same behaviour on small-order points, and such a key can only be enrolled by the person it would fool.
- **Key files:** Argon2id at 64 MiB, 3 iterations, 1 lane; names of 1 to 32 characters from `a-z 0-9 _ -`; kept in `QUITLOCK_KEY_DIR`, `--key-dir`, `~/.config/quitlock/keys` or `%APPDATA%\quitlock\keys`.
- **Phone secrets:** PIN 6 to 32 digits, password 8 to 128 printable ASCII characters; key files on the computer need 8 digits or 10 characters, since a copied file can be attacked offline without the phone's lockout. Argon2id 64 MiB and 3 iterations, stored with each secret so they can change.
- **Invite files are plain, unsigned JSON.** They only say which phone to make a `key_add` for; the phone checks the reply, and fingerprints are compared by voice.
- **`partner join` makes a key called `partner`** unless `--key` names one.
- **A partner-mode change is both sent and written to a file,** so a partner far away can approve it with no other step from the owner. `partner sign` replaces the file in place, atomically, unless `--out` is given.
- **The phone's status lists public keys,** which are not secret; the CLI needs the partner's to remove it.

## The phone

- **No UI library:** the screens are plain platform views, so the app depends on nothing but `:core` and Bouncy Castle. Smaller, easier to reproduce and audit.
- **Permissions added, each for one call:** `REQUEST_DELETE_PACKAGES` (the uninstall prompt), `RECEIVE_BOOT_COMPLETED` (countdowns after reboot), `QUERY_ALL_PACKAGES` (seeing new installs on API 30 and later), `FOREGROUND_SERVICE` and `FOREGROUND_SERVICE_SPECIAL_USE` (keeping the process alive while it serves a computer or USB debugging is allowed; the closer types need network permissions), `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` (asking out of Doze), `ACCESS_NETWORK_STATE` (reading whether the network works, for the fallback DNS filter; 2026-12-20). No notification permission: on Android 13 and later the notification may not show, and the service keeps the process alive regardless.
- **Phone PINs and passwords are typed in a panel with the phone's keyboard open** (2026-12-16, owner decision). The owner found QuitLock's own keyboard, squeezed into a dialog, hard to use, and asked for an in-app panel with the keyboard open. Which keyboard changed on 2026-12-26 ([The PIN panel uses the phone's keyboard](#the-pin-panel-uses-the-phones-keyboard-2026-12-26)). Screen capture is blocked while the panel is open, since `FLAG_SECURE` covers only the panel's window and not the keyboard's.
- **The typed confirmation is `ARM`**, in capitals; the field asks for them.
- **Cancel asks for confirmation:** one extra tap, no key, no delay.
- **A tightening change is accepted while something is pending;** only a second loosening action is refused.
- **A delayed action that cannot be fully enforced when it completes** is applied in the fail-closed way, and the self-check reports what is wrong.
- **The wall-clock credit across a reboot counts from the last checkpoint,** saved whenever the countdown is looked at.
- **Teardown leaves automatic time and adb as they are** and lifts only the locks on them.
- **A dev build arms without a managed browser and without enrolment,** since the test images have neither. It still stores the browsers' configuration.
- **`ForceYouTubeRestrict` is not set;** there is no config field for it.
- **A failed update install drops the update,** because a successful one restarts the app and must not repeat. The owner sends it again.

## App rules

- **`allowlist` does not exempt a browser;** only `browser_allowlist` does.
- **Browsers installed before arming are judged like new ones** (issue #15). Samsung Internet came with the phone and ran unfiltered. An unmanaged browser in the baseline is now suspended unless it is on `browser_allowlist`. Already-armed phones apply this on update, as tightening.
- **Managed browsers come from a table** (`Browsers.kt`, [Browsers](../guide/browsers.md)): verified, candidate or unsupported. Candidates get the configuration in every build, but are exempt from the browser rule only in dev builds until a phone test verifies them. Unknown browsers are unsupported.
- **A release build arms once any managed browser is installed,** not only Chrome. This replaces the open item "Arming without Chrome". Since 2026-12-05 Chrome and Vivaldi are verified.
- **Apps disabled at arm are dormant:** enabling one later counts as a new install.
- **Facts are kept, the verdict recomputed:** taking a browser off `browser_allowlist` later suspends it again.
- **The adb window** (an app first installed while USB debugging was allowed is untrusted) applies on API 29 only. On API 30 and later the system records the shell as the installer whatever adb claims. On API 29 any install during the window also closes it.
- **An app installed while QuitLock's process is dead may run for up to about 15 minutes,** the shortest period of a periodic job.
- **Package names are logged** when QuitLock suspends or releases an app: QuitLock's own action, not monitoring of use.

## Connecting

- **The hello reports `not_owner`,** so the CLI can talk to an app that is not yet device owner.
- **A dev build accepts a root peer,** for emulator images whose adbd runs as root.
- **A tamper closes the debugging window; it does not lock the button out.** Every tamper is in the log for a partner to see.
- **A background restriction already in place when the window opens does not close it,** since only an adb shell can lift it. The self-check reports it, with the command, until it is lifted.
- **The window runs the self-check as it opens,** which can take a few seconds if DNS has to be set again.
- **Status reports the last self-check, not a new one,** since a new one repairs and can take longer than the CLI waits.

## Setup and releases

- **`provision` removes users itself,** after a yes for each; accounts are left for the user to remove on the phone. User names are shown so the user knows what they agree to delete; account names never are.
- **One automatic retry** of `dpm set-device-owner` after `Not active admin`.
- **A dump that cannot be parsed does not block** provisioning; Android checks again when the owner is set.
- **Releases are drafts** until a maintainer publishes them after checking the files.
- **`versionCode` from the tag:** ((MAJOR×1,000 + MINOR)×1,000 + PATCH)×100 + the stage: a release candidate's number (1 to 98), or 99 for the release, so a candidate comes before its release. MAJOR is at most 20, for Android's limit of 2,100,000,000; MINOR and PATCH at most 999. Until 2026-12-17 it was MAJOR×1,000,000 + MINOR×1,000 + PATCH, which left no room for candidates; no phone ran a release, so it could change. Once phones run a release, no later code may be lower.
- **The signing key is made on a live system,** backed up offline on two encrypted drives; the secrets live in a `release` environment only `v*` tags may use.
- **APK signature schemes v2 and v3 only,** so the files inside a signed APK equal those of the unsigned build, which keeps `verify-release.sh` simple.
- **The Linux CLI is static (musl);** Windows uses MSVC; there is no macOS build.
- **Provenance attestations are skipped while the repository is private.**
- **The default repository for `--github` is compiled in,** overridable with `QUITLOCK_GITHUB_REPO` at build time or `--repo`.
- **Logging is Tracemark** (2026-12-14), the owner's own library, fetched from JitPack with that repository limited to its one group (`com.github.T342guy.tracemark`). It replaced log4k, which was added but never used. Every build logs to Logcat and writes a dump on a crash, on a contained failure and from Settings ([Debugging](debugging.md)). [No monitoring](../design/invariants.md#no-monitoring) is about what the user browses and which apps they use. Logs of what QuitLock did, including exception messages and stack traces, are not that, but they never name the user's sites or apps.
- **Chrome's adult-site filter is a config option, `chrome.safe_sites`** (2026-12-14). It sets Chrome's `SafeSitesFilterBehavior`, so Google maintains the classification and the project keeps no list of its own. Chrome has only off and on for it, so it is a plain on-or-off setting. It is on in a new config (owner's choice). The key is optional and written only when on: a config from before it reads as off, so phones already armed keep what they enforce until it is turned on, which is a tightening change. Whether it blocks on a phone is still a [manual check](manual-checks.md).
- **A dev build outside tester mode suspends no browser** (2026-12-14). Browsers QuitLock cannot configure run there, so a dev phone can be used for testing without them getting in the way; the blocklist and install policy still apply. Tester mode and release builds suspend them as before, and switching tester mode while armed applies the change at once.
- **A phone PIN or password is the key's own** (2026-12-14, owner decisions). The owner found that a key's PIN or password did not reach the phone, and that anyone holding an armed phone could add a phone PIN where there was none. Decided: the computer sends the key's PIN or password as an Argon2id hash (the same settings as key files) in a signed `phone_secret` bundle, for the owner and for each partner from their own key; setting one on the phone is removed, and so is the screen lock as the owner's approval (back since 2026-12-26, [turned on with the phone PIN](#approving-with-the-screen-lock-2026-12-26)). A `phone_secret` bundle counts only signatures by that role's keys, so a phone secret typed on the phone can never replace itself. There were no users yet, so phones that already held a secret set on the phone get no migration: the old bundle type is simply gone. A key's PIN or password is now limited to what any phone keyboard can type. The phone still honours a partner known only by a phone PIN, though none can be added any more.
- **A release build's log dump starts at Info** (2026-12-24). Tracemark 0.3.0 can put Debug lines in a dump while Logcat stays at Info, which would show more after a fault. But Debug holds the whole config, with its app and site lists, and every button tapped, and people attach dumps to public issues. A release keeps more records instead: 1000, up from 500.
- **Dev builds may stream their log over the network** (2026-12-14, owner decision), with Tracemark's `tracemark-otlp` to `tracemark-server` on a developer's computer. It is the one exception to "no networking code in the app", for dev builds only. The library is `debugImplementation`, its caller is in `src/debug`, and `scripts/check-invariants.sh` keeps both out of release builds ([Debugging](debugging.md#how-it-is-kept-out-of-release-builds)).

## Settled defaults

| Question | Answer |
|---|---|
| Length of the `short` tier | 3 hours |
| USB debugging window on an armed phone | 5 minutes |
| A limit on how often it can be opened | None; each one is logged |
| Whether partner approval shortens or skips the delay | Only when the phone's rule allows it (off by default); see [Made for groups](#made-for-groups-2026-12-03) |
| Whether arming needs a signature | No: a button on the phone with a typed confirmation, or the owner phone secret |
