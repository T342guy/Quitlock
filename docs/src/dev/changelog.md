---
title: "Changelog"
description: "What each milestone of QuitLock added, newest first, with links to the decisions behind it."
---

QuitLock was built in milestones. Each entry says what it added; the reasons for choices along the way are in [Decisions](decisions.md), and what is still unchecked in [Open items](open-items.md). The full record is in the git history.

## 49. Opera is a candidate (2026-12-31)

- **Opera, Opera Beta and Opera GX are candidates** instead of unsupported, so a dev build lets them run for testing ([Browsers](../guide/browsers.md#at-a-glance), [Decisions](decisions.md#opera-is-a-candidate-2026-12-31), issue #47). A release still suspends them.

## 48. Search engines and copies of pages are blocked (2026-12-31)

- **Search engines that cannot be held to SafeSearch are blocked** in Chrome and Vivaldi while SafeSearch is on, Brave Search, Yahoo, Ecosia and Startpage among them ([Sites QuitLock blocks](../guide/browsers.md#sites-quitlock-blocks), [Decisions](decisions.md#sites-quitlock-blocks-2026-12-31), issue #46). Google, Bing, DuckDuckGo and Yandex's main sites stay open. **If your browser searches with one that is blocked, choose another in its settings.**
- **So are well-known web proxies, web archives and whole-page translators,** which show any site under their own address.
- **The same list applies to web pages inside other apps,** where nothing but the DNS filter did before ([Enforcement](../design/enforcement.md#pages-inside-other-apps)). Apps are never given your own blocked sites, which they could read.
- **Allowed sites opens any of them,** after the delay. Someone who needs one should allow it before updating.
- **The history no longer says that a browser's configuration had changed** when a new version of QuitLock only asks more of the browsers.
- Checked on emulators with Android 10, 16 and 17; not yet in Chrome or Vivaldi, or on a phone ([manual checks](manual-checks.md#filtering)).

## 47. Version 1.0.0-rc6: Settings in three tabs, and the phone's own keyboard (2026-12-26)

- **Version 1.0.0-rc6,** the sixth release candidate. Phones running 1.0.0-rc2 or later install it at once with the owner's approval; phones still on 1.0.0-rc1 make it wait out their delay. Nothing an armed phone enforces changes from 1.0.0-rc5.
- **Settings on the phone has three tabs:** App, Protection and Extras, with much less to read ([The phone app](../guide/phone-app.md#settings), [Decisions](decisions.md#settings-in-three-tabs-2026-12-26)). Protection shows every setting and is where to change it, in place of **Propose a change**. Extras has Wi-Fi, approving with a fingerprint or the screen lock (until now at the end of People), the group and the weekly reminder.
- **Connecting over Wi-Fi is a switch on the phone,** on or off at once, with no approval and no delay ([Connecting](../design/connecting.md#wi-fi), [Decisions](decisions.md#wi-fi-is-a-switch-on-the-phone-2026-12-26)). A phone that had it on keeps it on. The desktop app and `quitlock status` show how it stands, and say where to turn it on. For a phone still on 1.0.0-rc5 they change the setting as before.
- **The PIN and password panel opens the keyboard in use on the phone,** Gboard from the Play Store included ([Decisions](decisions.md#the-pin-panel-uses-the-phones-keyboard-2026-12-26)). QuitLock's own keys, shown until now while a downloaded keyboard was turned on, are gone. A keyboard app sees what is typed on it ([Known limits](../guide/limits.md)).
- Checked on emulators, not yet on a phone.

## 46. Version 1.0.0-rc5: apps with a VPN are suspended (2026-12-26)

- **Version 1.0.0-rc5,** the fifth release candidate, with the changes below and those of the six entries before this one. Phones running 1.0.0-rc2 or later install it at once with the owner's approval; phones still on 1.0.0-rc1 make it wait out their delay. **To keep using an app with a VPN, add it to Allowed apps and let the delay run out before updating.**
- **An armed phone suspends every app with a VPN,** such as Cloudflare's 1.1.1.1, also one installed before arming, unless it is on **Allowed apps** ([Apps with a VPN](../guide/app-lists.md#apps-with-a-vpn), [Decisions](decisions.md#apps-with-a-vpn-and-browsers-that-hide-2026-12-26)). The lock on VPN settings alone left gaps ([platform facts](platform-facts.md), item 7). An armed phone suspends them at the first check after the update. Browsers have their own rule, and apps that came with the phone are left alone.
- **Browsers are found by more signs:** offering Custom Tabs, containing Firefox's engine, or containing Tor and calling themselves a browser. Before, one that opened no web links had to be known by name.
- **Eleven more browsers with Tor or a proxy, and InviZible Pro,** are suspended by name ([Browsers](../guide/browsers.md#at-a-glance), [the standard blocklist](../guide/app-lists.md#the-standard-blocklist)).
- **Nineteen more apps are on the standard blocklist:** comic readers and others with a secure DNS of their own, proxies without a VPN, and Linux desktops and a second Android inside an app ([the list](../guide/app-lists.md#the-standard-blocklist), [Decisions](decisions.md#the-standard-blocklist-2026-12-20)). Someone who uses one of the Linux apps for work should allow it before updating.
- **The Arm screen names every app it will suspend,** not only the first, and says that allowing one is free until then.
- **A weekly reminder to look for an update,** on the main screen and in the notifications, which can be turned off ([Phone app](../guide/phone-app.md#update-reminder), [Decisions](decisions.md#a-weekly-update-reminder-2026-12-26)). QuitLock still looks for none itself.
- **The owner can approve with a fingerprint, face, pattern or passcode,** in Android's own dialog, wherever the phone asks for their phone PIN or password ([Keys, PINs and passwords](../guide/keys.md#approving-with-your-screen-lock), [Decisions](decisions.md#approving-with-the-screen-lock-2026-12-26)). It is off until the owner turns it on with that PIN or password, and is worth exactly as much. It turns itself off when that changes, or when the phone's screen lock is removed. It needs one new permission, `USE_BIOMETRIC`, which Android grants without asking.
- The app rules were checked on emulators with Android 10, 16 and 17, with real apps from F-Droid and Tor Browser; not yet on a phone or with apps from the Play Store ([manual checks](manual-checks.md#app-rules)).

## 45. OrNET is suspended (2026-12-26)

- **OrNET,** a Tor browser on the Play Store, is in the browser table beside Tor Browser, so an armed phone suspends it, also when it was installed before ([Browsers](../guide/browsers.md)). The owner reported it: its traffic goes around the DNS filter, and it follows none of the browser settings. Not yet tried on a phone ([manual checks](manual-checks.md#app-rules)).

## 44. Connecting over Wi-Fi (2026-12-26)

- **A computer can reach the phone without a cable,** once it was set up for it over one ([Without a cable](../guide/desktop-app.md#without-a-cable), [Connecting](../design/connecting.md#wi-fi)). It is off until the owner turns on **Also connect over Wi-Fi**. The phone answers only while QuitLock is open, and only a computer whose certificate one of its keys signed. It is meant to spare Windows USB debugging on an armed phone.
- **On the phone:** the main screen says at which address it can be reached, and Settings has **Forget computers on Wi-Fi**. QuitLock listens on the local network for the first time, in one file, and `scripts/check-invariants.sh` holds that file to accepting connections.
- **One new permission, on Android 17 and later only:** the local network, asked for with Android's own dialog ([Decisions](decisions.md#wi-fi-2026-12-26)).
- **On the computer:** a Wi-Fi card on the desktop app's Phone page, the box in its Settings and in Set up, and `quitlock wifi` ([Command line](../guide/cli-reference.md#wi-fi)).
- **The protocol gains the [Wi-Fi link](../protocol/wifi.md),** with shared vectors. Nothing else changes for released phones: the setting is offered only to a phone that says it has Wi-Fi.
- **Countdowns show in the notifications,** with a way to cancel, if the user allows them ([Phone app](../guide/phone-app.md#notifications)).
- Checked on emulators with Android 10, 16 and, for the first time, 17, and with the real desktop programs over an emulator's network; not yet on a phone, on Windows or over a real Wi-Fi network ([manual checks](manual-checks.md#wi-fi-added-2026-12-26)).

## 43. A new look, and choosing apps by name (2026-12-25)

- **Both apps and this site follow the owner's second design system:** islands on a darker ground, violet for what holds, orange for what waits, rose for what lowers protection, Inter and JetBrains Mono, and a cube padlock as the logo ([Look and feel](look.md), [Decisions](decisions.md#made-for-the-islands-2026-12-25)).
- **Choose apps** lists the apps on the phone by name, to block or allow, instead of typing package IDs. It is on the phone ([The phone app](../guide/phone-app.md#choosing-apps)) and in the desktop app, with the apps' icons ([The desktop app](../guide/desktop-app.md#choosing-apps)). The choices go through the same review, approval and delay as any change.
- **A connected computer can read which apps are installed,** for that window ([The apps](../protocol/sessions.md#the-apps), [Decisions](decisions.md#what-monitoring-is-2026-12-25)). The requests are additions, and phones up to 1.0.0-rc4 are never sent them.
- **What monitoring means is written down** ([No monitoring](../design/invariants.md#no-monitoring)).
- **On the phone:** a review screen that says which changes tighten and which loosen, and that the stricter part can go first; arming on a screen of its own, whose padlock closes once the phone is armed; the time left in a ring; questions in sheets; and a choice of app icon, the padlock or a stop sign, never none.
- Checked on emulators and with made-up phones in the desktop app; not yet on a phone or on Windows ([manual checks](manual-checks.md#the-main-screen)). On some home screens QuitLock's icon may move once with this update ([platform facts](platform-facts.md), item 41).

## 42. Joining a group's own server (2026-12-25)

- **Join a group,** a beta feature. A group can run a server for itself, [QuitLock Circle](https://github.com/T342guy/Quitlock-circle), and the holder of a phone can join it. Leaders then see how the phone is doing, suggest changes, and approve from far away, also what was proposed on the phone itself. Everything waits for the holder's phone PIN or password, QuitLock's rules and delays are the same, and leaving works at once ([A group's own server](../guide/group.md), [Connecting](../design/connecting.md#a-groups-own-server), [Decisions](decisions.md#a-groups-own-server-2026-12-24)).
- **The app's first networking code in a release build,** in one file, for that server only. A phone in no group still opens no connection. There is no new permission ([No third-party services](../design/invariants.md#no-third-party-services)).
- **The messages are shared code,** in `android/circle`, which the server's project builds from here ([Group server](../protocol/group-server.md)).
- **The history** says when the phone asked, joined, left, accepted or declined, and never which group ([Event log](../protocol/event-log.md)).
- Checked on emulators, with a real server; not yet on a phone or over the internet ([manual checks](manual-checks.md#a-groups-own-server-added-2026-12-24)).

## 41. Block a service (2026-12-25)

- **Block a service** in Settings, on the phone and in the desktop app: X, Bluesky, Reddit, Tumblr or Pixiv, its app and its web sites together, in one step. It only tightens, so it applies at once ([Everyday use](../guide/everyday.md#blocking-a-service), [Decisions](decisions.md#ai-chat-sites-and-x-2026-12-25)).
- **The guide says what gets through:** X is not filtered, and the default DNS filter lets many AI role-play chat sites through, with ways to block them ([Content inside apps](../guide/content-in-apps.md)).
- Not yet seen on a phone ([manual checks](manual-checks.md#filtering)).

## 40. Kotlin 2.5.0 and Java 27 (2026-12-24)

- **The phone app is built with Kotlin 2.5.0 and Java 27,** the newest stable versions, instead of Kotlin 2.4.21 and Java 17 ([Building](building.md#kotlin-and-java), [Decisions](decisions.md#newest-kotlin-and-java-2026-12-24)). Nothing changes on the phone. Building it now needs JDK 27.
- Checked on API 29 and 36 emulators, not yet on a phone.

## 39. Version 1.0.0-rc4: logs that say more (2026-12-24)

- **Version 1.0.0-rc4,** the fourth release candidate, with the changes below and those of the two entries before this one. Phones running 1.0.0-rc2 or later install it at once with the owner's approval; phones still on 1.0.0-rc1 make it wait out their delay.
- **Tracemark 0.3.0.** A saved log named the wrong Tracemark version before.
- **Fuller log dumps:** QuitLock's own state, the phone's model and Android version, the error's stack trace and what every thread was doing. Settings says what the file holds ([Debugging](debugging.md#dumps)).
- **Metrics:** how often upkeep, self-checks, bundles, connections and DNS filter tests ran and how long they took, with counts of refusals and repairs. Numbers only, never a name ([Debugging](debugging.md#metrics)).
- **Easier to read:** each piece of work, such as arming or an upkeep run, marks its lines and times itself, and lines about dealing with a fault stand out with a bar beside them.
- **A guide to [adding logs](debugging.md#adding-logs),** which `CLAUDE.md` points to.
- **Tools and libraries updated:** Gradle, the Android plugin, the desktop programs' crates and Starlight.
- Seen on API 29 and 36 emulators, a crash dump on API 36 only. Not yet seen on a phone ([manual checks](manual-checks.md#logging-and-dumps-added-2026-12-14-see-debugging)).

## 38. Content inside apps (2026-12-23)

- **Two more apps on the standard blocklist:** Pix-EzViewer and Pixiv-MultiPlatform, which look names up through their own secure DNS, out of the filter's sight. A phone that has one suspends it after updating; **Allowed apps** overrides it after the delay ([Apps QuitLock allows and blocks](../guide/app-lists.md#the-standard-blocklist), [Decisions](decisions.md#the-standard-blocklist-2026-12-20)).
- **A page on what apps still show:** what has been seen on X (Twitter) and Bluesky, and a list of what is still to be found out ([Content inside apps](../guide/content-in-apps.md)).
- Not yet seen on a phone: the two apps being suspended ([manual checks](manual-checks.md#app-rules)).

## 37. QuitLock's name in Android's screens, and fixes (2026-12-22)

- **Android names QuitLock** where it said "your organization", and says "QuitLock has blocked this action." for a blocked setting or suspended app ([Enforcement](../design/enforcement.md#what-android-says)).
- **Joining a network no longer sets off the fallback DNS filter.** Android checks each network it joins, and until it has, the network looked like one where the filter does not answer. The phone now waits until that has lasted 30 seconds ([Enforcement](../design/enforcement.md#the-fallback-filter)).
- **An allowed app that Android refuses to unsuspend is tried again** at every check, and the self-check names it. Before, QuitLock recorded it as released and forgot it ([Enforcement](../design/enforcement.md#app-rules)).
- **An update that fails at its last step is in the history,** and its version is no longer expected, so installing that version by other means later is not recorded as QuitLock's own update.
- **The device tests in CI are quicker to fail and say why:** a limit on everything, a new emulator once when the first one fails, no more waits on a DNS setting that was still changing, and a repair for an API 29 emulator that starts with too little memory ([Testing](testing.md#in-ci), [Platform facts](platform-facts.md), items 36 and 37).
- Not yet seen on a phone: [manual checks](manual-checks.md#filtering) cover the first two.

## 36. Version 1.0.0-rc3: DNS filters and app lists (2026-12-20)

- **Version 1.0.0-rc3,** the third release candidate, with the changes below. Phones running 1.0.0-rc2 install it at once with the owner's approval; phones still on 1.0.0-rc1 make it wait out their delay.
- **New default DNS filters:** Cloudflare's filter for families, with CleanBrowsing's adult filter as the fallback. CleanBrowsing's Family filter, the default before, blocked Reddit and put YouTube in Restricted Mode ([Decisions](decisions.md#the-default-dns-filters-2026-12-20); [Platform facts](platform-facts.md), item 34).
- **A fallback DNS filter,** from another provider, which the phone uses while the first does not answer and leaves as soon as it answers again. The phone reads whether its network works to know when, with a new read-only permission, `ACCESS_NETWORK_STATE` ([Enforcement](../design/enforcement.md#the-fallback-filter); [Decisions](decisions.md#a-fallback-dns-filter-2026-12-20)). Both desktop programs and the phone's Propose a change can set it; phones on 1.0.0-rc1 and rc2 do not get it.
- **Phones move off the old filter once,** at the first start after updating, without a delay: an exception the owner made for this update only ([Decisions](decisions.md#moving-phones-to-the-new-filters-2026-12-20)).
- **A standard app blocklist,** QuitLock's own list of apps that get around the filter, which the config's Allowed apps can override after the delay. It starts with eight proxy and tunnel apps, among them Orbot, Psiphon and v2rayNG. A new page lists every app QuitLock knows by name ([Apps QuitLock allows and blocks](../guide/app-lists.md)).
- Not yet seen on a phone: [manual checks](manual-checks.md#filtering) cover the fallback and the move.

## 35. Version 1.0.0-rc2 (2026-12-19)

- **Version 1.0.0-rc2,** the second release candidate, with the two changes below. A phone running 1.0.0-rc1 still makes this update wait out its delay, and in partner mode asks the partners; updates after it install at once.
- **App updates apply at once,** with the owner's approval alone: no delay and no partners, armed or not. The phone still installs only its own app, signed with the same certificate and not older. Phones running 1.0.0-rc1 keep making an update wait until they are updated, and the desktop programs say which applies before signing ([Decisions](decisions.md#app-updates-apply-at-once-2026-12-19), [Loosening waits, tightening is immediate](../design/invariants.md#loosening-waits-tightening-is-immediate)).
- **Essential apps run however they were installed:** on a One UI 9 phone, pairing a Galaxy Watch7 and Galaxy Buds after arming got their plugins suspended, since Samsung's apps install them themselves and are not trusted installers. A list of such apps, each matched with its signing certificate, now passes the install policy, and so does an app signed with Samsung's certificate that another app signed with it installed, for plugins not yet listed; the blocklist and the browser rule still apply ([Enforcement](../design/enforcement.md#app-rules), [Platform facts](platform-facts.md), item 32).

## 34. Version 1.0.0-rc1 (2026-12-17)

- **The release key exists,** and its certificate hash is at the top of [Releasing](releasing.md). It was made on the development computer by the owner's choice ([Decisions](decisions.md#the-release-key-2026-12-17)).
- **Release candidates:** the release workflow builds tags like `v1.0.0-rc1`, and the app's `versionCode` leaves room below each release for its candidates, so a phone goes from a candidate to its release but never back ([Releasing](releasing.md#making-a-release)). The desktop programs order versions the same way when they check an update.
- **Version 1.0.0-rc1:** the first signed release will be this candidate, not 1.0.0 ([Decisions](decisions.md#made-for-the-first-release-2026-12-15)).
- **CI checks every commit on `dev` not yet on `main`,** so a commit whose check failed in a cancelled run cannot slip through, as one did ([Contributing](contributing.md#commits)).

## 33. Smoother partners (2026-12-17)

- **The phone's PIN panel shows dots:** on the phone's own keyboard it showed a password in clear, because making the field one line replaced its dots ([Platform facts](platform-facts.md), item 30). A device test now types into it and checks that only dots are drawn.
- **A partner's phone PIN in the same step:** joining in person in the desktop app sends the first partner's key PIN or password as their phone PIN once the owner has confirmed their key, so they can approve on the phone without a step of their own ([Partners](../guide/partner.md#adding-a-partner), [Decisions](decisions.md#made-for-partners-2026-12-17)). While the key waits, the desktop app says so instead of offering to join again.
- **Confirming and approving where you are:** the phone's People screen shows the waiting change too; a new partner key is always confirmed by its fingerprint first; and the waiting card says how someone without a phone PIN approves instead ([The phone app](../guide/phone-app.md)).
- **Far away:** **Open my partner's reply…** sits beside **Add a partner** in People, and the phone's directions name the real steps.
- **One Approvals card for change files,** which offers whatever can be done with the file: approve it, send it, or both. Its signature marks are now drawn; they were empty boxes ([The desktop app](../guide/desktop-app.md#approvals)).
- **Proposing on the phone** says up front when the owner's phone PIN is missing, says how the partners approve a change that waits for them, and returns to the main screen. The Leave screen says why Request exit is missing.
- **Setup always leaves the owner's phone PIN:** setting up a phone that already has the key now sends it too, and the desktop app's People says whether each phone PIN is on the phone.
- Not yet seen on a phone: a [manual check](manual-checks.md#partners-added-2026-12-16-release-build-or-tester-mode) covers it. A partner far away still cannot approve a change made on the phone ([open question](decisions.md#a-partner-far-away-and-a-change-made-on-the-phone-2026-12-17)).

## 32. CI that fails for real reasons (2026-12-16)

- **Downloads:** Gradle keeps a cache for `dev`, where work is pushed, not only for `main`; the first Gradle step of each job and the advisory database fetch are tried again, at most twice, when the network failed, and only then. cargo-deny runs from its release binary with a pinned checksum, not a Docker image built on each run ([Testing](testing.md#downloads)).
- **Advisories in their own job,** Security advisories, still failing; releases check them too ([Decisions](decisions.md#made-for-ci-2026-12-16)).
- **Device tests:** a class that fails runs once more, and passing then is flagged **Flaky**; failures and flaky passes are annotations anyone can read on the run page, the job summary lists every class, and a failed job keeps each failed try's output, logcat, device policy state and screenshot. The script waits for the emulator to finish starting, tries device owner three times, checks the network first, stops when the emulator stops answering and gives each class 8 minutes; the emulator gets more cores and memory ([Testing](testing.md#in-ci)).
- **The PIN panel test** lets the phone's keyboard label its own keys for screen readers, and checks that the keyboard opens by itself and that none opens over QuitLock's own keys. On the API 36 emulator the keyboard did not open, so from API 30 the panel, and the dialogs that open with the keyboard, ask the window's insets controller, as Android recommends ([Platform facts](platform-facts.md), item 28).
- **The release-notes preview** never fails a run.

## 31. Partners easy to find, the PIN panel (2026-12-16)

- **Add a partner everywhere it is looked for:** on the phone's main screen until there is one, first among People's buttons; in the desktop app at the top of People (and on the Phone page, and when setup is done), opening a short guide for in person or far away. **Be someone's partner** does the same for whoever helps, from People and from the first page of setup ([Partners](../guide/partner.md#adding-a-partner)).
- **Phone PINs and passwords in a panel with the keyboard open:** the phone's own keyboard while every keyboard turned on came with the phone, QuitLock's own keys (now full width) when a downloaded one is on. Screen capture is blocked while the panel is open, and it closes when its screen is left ([Authorisation](../design/authorisation.md#phone-secrets), [platform facts](platform-facts.md), item 28, [Decisions](decisions.md#the-phone)). Not yet seen on a phone: a [manual check](manual-checks.md#secrets-and-screens) covers it.
- **The type-ARM and address boxes open with the keyboard up.**
- **Partner mode on one computer:** the phone says it is waiting for a partner in each status, not only when a computer connects, so tapping **Add a partner** shows **Join as the partner** on a computer that stayed connected ([Sessions](../protocol/sessions.md#status-response)). An invite opened on the owner's computer shows, with a warning, and the guide explains trying partner mode with a second key ([Partners](../guide/partner.md#trying-it-yourself-first)).
- **Device tests fixed for CI:** the network check uses a TCP connection, since the emulators there get no reply to ping, and the app-rule tests allow for a browser that comes with the system image ([Testing](testing.md#in-ci)).

## 30. A new look, the approval bar (2026-12-16)

- **Both apps follow the owner's design system:** petrol for armed, amber for waiting, brick for lowering protection, grey for not armed; Atkinson Hyperlegible Next and Mono built in, the same files in both apps; line icons drawn for QuitLock; outlines rather than shadows; sentence case ([Look and feel](look.md), [Decisions](decisions.md#made-for-the-new-look-2026-12-16)).
- **The desktop app:** a rail with icons and a connection pill; centred pages with titles; the Phone page's state header, countdown and cards; a stepper for Set up.
- **The phone app:** the main screen's state header, a countdown card with a mono timer and an amber bar, icons beside the computer card and the list of screens, a PIN pad with round keys, and dialogs styled by a theme. The PIN pad keeps every protection. Not yet seen on a phone: a [manual check](manual-checks.md#the-main-screen) covers it.
- **The approval bar:** wherever a change waits for approval (the phone's main screen, the desktop Phone and Approvals pages), how many approvals it has of how many it needs, and a circle for the owner and each partner, ticked once they have approved. It is counted from what the phone already reports, the same way in `desktop/core` and `android/core`, so there is no protocol change.
- **The desktop app stops looking for the phone after 2 minutes,** and says why; it goes on while only Linux's USB access is missing, so a replug after writing the udev rule still connects ([The desktop app](../guide/desktop-app.md#connecting)).
- **A device test for several partners:** a loosening change signed by the owner waits for any one of two partners, and partners alone never loosen without the owner ([Testing](testing.md)).

## 29. Getting ready for 1.0.0 (2026-12-15)

- **Releases:** the signing key is used in a job of its own that runs no build, the tag must match the desktop programs' version, and Gradle checks the checksums of the libraries the APK ships ([Releasing](releasing.md), [Decisions](decisions.md#made-for-the-first-release-2026-12-15)).
- **Clock changes:** setting the phone's clock saves every countdown's progress at once, so a clock set forward is not credited as switched-off time at the next restart ([Delays](../design/delays.md#clock-changes)).
- **The debugging window has an alarm as well as its job,** so it still ends if a shell inside it cancels the job ([Connecting](../design/connecting.md)).
- **Configured browsers never use a proxy** (`ProxyMode: direct`), which could get round the DNS filter ([Known limits](../guide/limits.md)).
- **QuitLock's state stays out of transfers to a new phone,** which `allowBackup="false"` does not stop on every phone from Android 12 ([platform facts](platform-facts.md), item 25).
- **An app replaced outside QuitLock's own update,** with `adb install -r` in a debugging window for example, is recorded in the history and shown in red ([Event log](../protocol/event-log.md)).
- **Updates from the desktop app:** the Phone page's QuitLock app card updates from GitHub or from a file. Both programs read the APK's version and refuse an update the phone would refuse before anything is signed; `quitlock update` shows the versions and takes `--reinstall` to send the same one again.
- **Setup installs the app release of the same version as the desktop program,** or the latest with a warning.
- **Suspended apps on the computer:** while armed, `quitlock status` and the desktop app's Phone page list them, and **Allow…** opens Settings with the app allowed, to review and send.
- **The desktop app asks before closing** while it sends to the phone, sets one up or downloads an update.
- **The udev rule from the desktop app** on Linux: when a connection fails for want of it, the Phone page shows the rule and writes it with `pkexec` after asking ([USB access on Linux](../guide/desktop-app.md#usb-access-on-linux)).
- **The desktop programs log with `tracing`**, to stderr with `QUITLOCK_LOG`, and the desktop app to a file too ([Debugging](debugging.md#desktop-programs)).
- **Device tests in CI:** a workflow runs the instrumented tests on emulators at API 29 and 36 ([Testing](testing.md#in-ci)).
- **Compatibility code for things that never shipped is gone,** and from 1.0.0 released phones must stay reachable ([Compatibility](../protocol/compatibility.md#compatibility-with-released-phones)).
- **Large files split** by concern, with no change in behaviour: the CLI's arguments, the desktop app's pages, the event log's words, and the phone's bundle processor and enforcer.
- **The book:** "ready for use, but may have issues" replaces the preview notices; the security policy, leaving with a lost key from the desktop app, a DNS provider outage, and the release rehearsal.

## 28. Upkeep (2026-12-15)

- **Safe mode and a factory reset are not blocked.** Arming no longer sets `DISALLOW_SAFE_BOOT` or `DISALLOW_FACTORY_RESET`, and the arming screen, the guide and the threat model no longer say an armed phone blocks them; QuitLock was never meant to ([Decisions](decisions.md#not-blocking-safe-mode-or-a-factory-reset-2026-12-15)). What the filter does in safe mode is a new manual check.
- **The book caught up with phone PINs from keys and Chrome's adult-site filter:** the screen lock is gone from the phone app page, a phone secret is described as coming from the key, and the browser and enforcement pages list the adult-site filter.
- **The CLI's `main.rs` is split** into a module per command, with no change to what any command does.
- **More of the app's failures are logged:** the history file, AppGuard's system queries, the main screen's own checks and the direct Private DNS write no longer fail silently ([Debugging](debugging.md)).

## 27. Logging, Chrome's filter, one PIN or password per person (2026-12-14)

- **Logging with Tracemark:** a log in every build, dumps on a crash, on a contained failure and from Settings, and in dev builds a live stream to a computer ([Debugging](debugging.md)). From Tracemark 0.2.0, bundles, requests and connections are logged in spans, upkeep and self-check steps as attempts, and the live stream sends heartbeats and keeps the app in the foreground so Android does not freeze it.
- **Chrome's adult-site filter,** `chrome.safe_sites`, on in a new config. Checked working in Chrome on a Galaxy S20 FE.
- **Breaking: a phone PIN or password is the PIN or password of that person's key.** The computer sends its hash in a new bundle, `phone_secret`, signed by that key; setting up the phone sends the owner's, and `quitlock phone-secret send` (or People, Send, in the desktop app) sends it again or sends a partner's. The phone no longer sets one, the owner can no longer approve with the phone's screen lock, and a partner can no longer be added with only a phone PIN. `phone_secret_allow` and `quitlock phone-secret allow` are gone. A key's PIN or password must now be one the phone can type: 8 to 32 digits, or 10 to 128 printable ASCII characters.

## 26. A guide for everyone, Conventional Commits (2026-12-14)

- **The user guide is split for two readers.** New pages: [Getting started](../guide/getting-started.md), in plain words, and [Words explained](../guide/glossary.md). The sidebar starts with "Start here"; the technical groups are marked and start collapsed. Installing, Setting up, Everyday use, Leaving, Partners and Keys open with a short summary and give the desktop app's way before the commands, and Setting up walks through the desktop app step by step.
- **Conventional Commits** for commit subjects, checked by `scripts/check-commits.sh` in CI and by an optional commit-msg hook ([Contributing](contributing.md#commits)).
- **Generated release notes:** the release workflow writes them from the commits with git-cliff (`cliff.toml`); CI shows the unreleased ones on each push.
- **`CLAUDE.md`:** guidance for AI coding agents.
- **The book moved to quitlock.org,** from docs.quitlock.org; links in the repository point there.

## 25. Docs site on Starlight, issue forms (2026-12-08)

- **The book is built with Starlight** instead of mdBook, for Cloudflare at docs.quitlock.org ([Decisions](decisions.md#made-for-the-documentation-site-2026-12-08)). The pages stay where they were; each has its title in front matter. Search, dark mode and a preview of each branch come with it. `scripts/check-docs.sh` builds it and now also checks every link in the built pages.
- **Issue forms:** phone app, desktop app and CLI bugs, ways around a block, features, tested phones and the docs, and a pull request checklist. Security reports go to GitHub's private advisories.
- **The book moved to docs.quitlock.org;** quitlock.t342.dev redirects there, paths kept.

## 24. Upkeep (2026-12-07)

A check of the whole repository after the move of the desktop workspace to Rust 2024, which had left CI failing.

- **Rust 2024 finished:** the code is formatted in the 2024 style and passes the 2024 lints. `cargo fix --edition` found three changes in drop order, none touching a lock. The workspace declares Rust 1.95, the oldest that builds egui 0.38.
- **Dependencies updated** within their versions, including serde_json 1.0.157 for RUSTSEC-2026-0649 (QuitLock never used the affected `RawValue`). ureq 3.6 would have brought aws-lc-rs, a C library; ring is now handed to it explicitly, and aws-lc-rs is banned in `deny.toml` (open decision in [Decisions](decisions.md#ring-or-aws-lc-rs-for-the-desktops-tls-2026-12-07)).
- **Docs:** Vivaldi is named beside Chrome where arming needs a supported browser; the build commands no longer name the removed tester build; SECURITY.md gained a Terms section.

## 23. Dev disarm, tester mode while armed, F-Droid, Vivaldi supported (2026-12-05)

From the owner's tests of section 22.

- **Vivaldi is supported** (verified): tested on the S20 FE, it shows and honours every browser setting. A release build now allows it, and arms with it as the only browser. Brave refuses blocked sites but has no policy page on Android, so it stays a candidate until each setting is tried; Chrome refuses blocked sites and shows its settings.
- **Tester mode can be switched while armed.** USB debugging follows at once: turned off when tester mode goes on, allowed again when it goes off (an open debugging window is closed first). The history records each switch (`tester_mode`).
- **Disarm now (dev build)**, in Settings under Developer tools: undoes every setting at once and keeps the keys, config and device owner, so the phone can be armed again without setup. A pending exit is cancelled. Before, a dev build could only be removed (which clears the keys and config, as an exit does) or exited through the countdown. An exit still removes QuitLock in every build: it is how QuitLock leaves a phone.
- **F-Droid is no longer suspended** when installed while armed. It comes from its web site, so the install policy took it for an untrusted source. A store in `trusted_installers` whose signing certificate matches the one QuitLock knows (`Stores.kt`: F-Droid's, from f-droid.org) now runs however it was installed; a look-alike with the same name does not.

## 22. Tester mode, browsers found by name (2026-12-05)

From the owner's first test of section 21 on the S20 FE (dev build), and their request to fold the tester build into the dev build.

- **Tester mode replaces the tester build.** A dev build has a **Tester mode** switch in Settings, under Developer tools, which could at first be changed only while QuitLock was not armed (see 23). In tester mode it behaves as a release: adb is kept off while armed, arming needs a finished setup and a supported browser, and the Leave screen offers what a release offers. **Remove now (dev build)**, beside it in Settings, removes QuitLock at once in either mode. The tester build (`org.quitlock.tester`, build type `qa`), its override code, `tester-code.txt` and `scripts/build.sh apk --tester` are gone; the desktop programs no longer look for that package. Unlike the tester build, a dev build cannot update itself, so updates are tested with a release build ([Building](building.md#tester-mode)).
- **Tor Browser is suspended.** On the phone it was left running: it does not offer to open links from other apps, so it was not found as a browser. Every package in the browser table now counts as a browser whatever links it opens, including on phones already armed.
- **More browsers in the table:** Brave Beta and Nightly, Edge Beta, Dev and Canary, and Vivaldi Snapshot as candidates; Tor Browser Alpha, Opera Beta and Firefox Klar as unsupported. Brave Beta and Nightly were suspended in the test because they were missing from it.

## 21. Browsers (2026-12-05)

Issue #15: Samsung Internet came with the phone and ran unfiltered, since browsers installed before arming were left alone and only Chrome was configured.

- **A browser table** (`Browsers.kt`, mirrored in `desktop/core/src/browsers.rs`): Chrome verified; Chrome Beta, Dev and Canary, Edge, Brave and Vivaldi candidates; Samsung Internet, Firefox, Tor, Opera, Opera GX and others unsupported, each with the reason. A new guide page, [Browsers](../guide/browsers.md), lists what each honours and how to test one.
- **Every verified and candidate browser gets the browser settings,** installed or not. Candidates are exempt from the browser rule in dev and tester builds only, until a phone test verifies them.
- **Browsers in the arming baseline are judged too:** an unsupported one is suspended unless on `browser_allowlist`, on already-armed phones as well.
- **A release build arms with any managed browser** installed, not only Chrome.
- **Setup warns about browsers that will be suspended** (`Finding::UnmanagedBrowsers`, never a blocker) and asks you to save their data first: a tick box in the desktop app, a question in `quitlock setup`.
- **The phone names why** a known browser is unsupported; the computer warns when `browser_allowlist` names one, and the change list says "browser" instead of "Chrome".

## 20. Review fixes (2026-12-04)

A review of the whole repository, asked for by the owner.

- **A partner's phone PIN can no longer be cleared without a partner key.** With a partner known only by a phone PIN, `phone_secret_allow` for the partner (approved with that PIN on the phone) cleared it, which ended partner mode at once, with no owner signature and no delay. The phone now refuses it unless there is exactly one partner key; one shared vector added.
- **Damaged storage that lost every owner key** no longer hides **Pair a new key**: Leave or recover shows it while QuitLock is device owner. The re-pair dialogs say the real wait (72 hours or more when armed with a partner or damaged settings; at once otherwise), on Recovery too.
- **The self-check runs each check on its own,** so one that throws can no longer skip turning USB debugging off or rescheduling the periodic check. "Automatic time was off (re-applied)" is no longer said while it is still off.
- **Arming holds the bundle processor's lock,** so a change judged while the phone was not armed cannot be applied at once to a phone that has just armed.
- **Reading damaged settings no longer fails on a full disk;** the reading stands and is made again next time.
- **The Leave or recover screen no longer reads the phone's state over and over** while it is open (or left in the background).
- **The tamper watch is taken down after it reports,** instead of leaving its observer, receivers and thread running.
- **An update is no longer lost** when the app's process dies between writing it and installing it: the installer session is kept on disk, and the next start installs it (or says why it could not).
- **A torn last line in the event log** (a power cut during a write) no longer starts the numbering again at 0.
- **History names a waiting change dropped by a re-pair** ("a new key was paired") instead of showing `re_pair`.
- **Builds other than the tester build** no longer make or read `tester-code.txt`.
- **One damaged key file no longer hides every key on the computer.** A key write cut short (a crash, a full disk) left a half file that made `key list`, key picking and the desktop app fail, or show no keys at all and refuse every name. A failed write now removes what it wrote; unreadable key files are left out, and both programs name them.
- **Files replaced in place** (`config pull`, `partner sign`, quitlock.toml) are flushed before the swap, a `.partial` left by an interrupted run no longer blocks the next, and Windows says when the file is open in another program.
- **The desktop app keeps no copies of PINs, passwords or recovery phrases in its fields' undo history,** and the three typed check words are wiped like the rest. It warns when it cannot find the folder for keys.
- **Windows:** the desktop app no longer opens a console window for every adb call; if its window cannot open (no OpenGL 2, as in some virtual machines and Remote Desktop), it says so in a message box instead of doing nothing; the file browser lists drives without touching each one, so an offline network drive no longer freezes it. `config edit` passes `EDITOR` to cmd correctly, and waits when Notepad returns before the file is edited. The recovery phrase check clears the screen on every console. Setup no longer says an armed phone talks over USB without USB debugging on Windows, where only adb works.
- **An adb call can no longer hang** past its time limit waiting for output held open by an adb server it started.
- **Bundles as files with no connection at all.** `exit request`, `config push` and `update` take `--device-id` with `--to-file`, and then write the signed file without connecting; before, every command but `enrol` connected first, so `--to-file` did not help when no connection worked. Leave or recover now always shows the phone's device ID.
- **CLI fixes:** the "Approving it" instructions after a change that waits for a partner were never shown (they looked for `partner_key`, which the phone no longer sends); `--draft --to-file` on a partnered phone sent the change and wrote no file; enrolling again with `--partner` or `--rule` on a phone that already has your key said it worked and set neither, and now says how to; `--transport` help said the accessory comes first. An empty `GH_TOKEN` no longer hides `GITHUB_TOKEN`.
- **Partner approvals:** a partner key being added now reads as needing a partner's approval (the new partner's own, and on a phone with partners, theirs), in `partner review` and the desktop app.
- **Desktop app:** **Save it for my partners to sign** checks the DNS filter first, as sending does; a failed read of a waiting change can be tried again; after a setup that failed, the phone can be given back to the Phone page, and Connect elsewhere no longer uses the phone while setup has it; closing the window waits at most 2 seconds for the connection; a Disconnect pressed just before a retry is no longer lost; a waiting rule change is named.
- **The desktop programs read config entries as the phone does** (its whitespace, and lengths in UTF-16 units), so the phone can never hold a config they cannot read; oversized bundles and frames are errors, not crashes.
- **Checks:** CI runs on pushes to `dev` too, builds the tester APK, uses the release workflow's Rust toolchain and pins third-party actions to commits. The check that a release APK has no dev-only code could pass when it found some (a pipe under `pipefail`); it now reads the code whole, and checks tester APKs too. The release workflow checks the certificate hash in the Windows programs as well. The book check fails on a page missing from the summary.
- **Docs:** `--to-file` and `--device-id`; the desktop app in the overview, releases and installing; several partners and the real button names in the desktop and phone app guides; Recovery in the phone app guide; the DNS filter check as network use; the USB accessory recorded as working on the S20 FE with an armed tester build; protocol pages without the old section numbers, with sixteen signatures and connection protocol 2; testing commands that can be pasted together.

## 19. Several partners and their rule (2026-12-03)

Asked for by the owner, for a church youth group with two leaders as partners for each member ([Decisions](decisions.md#made-for-groups-2026-12-03)).

- **Up to ten partners** per phone, each with a key of their own. Enrolment takes `partner_keys`; another partner joins in person or by invite as the first did, approved by the partners already there, and waits out the delay. A partner phone PIN or password stays possible with one partner only.
- **The partners' rule:** how many partners, with the member, a loosening change needs (then the delay); how many make it apply at once; and how many may tighten without the member. The default is partner mode as before. A weaker rule always waits; a damaged one reads as the strictest. **Invariant 1 is amended** to allow at once, off by default.
- **Protocol:** a `rule` bundle; `partner_remove` names a key; 16 signatures per envelope; status reports `partner_keys`, `rule`, and for a waiting change `approved_partners` and `partners_needed`; the log has `partner_key_ids`, a `rule` entry and `at_once`. 28 new shared vectors, run by both the phone and the desktop.
- **Phone:** People lists every partner and says the rule in words; **Add another partner**; the waiting change says how many partners still need to approve.
- **CLI:** `quitlock partner list`, `quitlock partner rule`, `partner remove --partner`; `--partner` (repeatable) and `--rule` when enrolling.
- **Desktop app:** People lists every partner with **Remove…** for each, says the rule in words and edits it; wherever enough partners could make a change apply at once, **Save it for my partners to sign** writes the signed file for them first, since sending starts the delay.

## 18. The desktop app does the rest (2026-12-03)

- **Partners in the desktop app.** Found by the owner: the app held the phone's connection, so a partner could not run `quitlock partner join` beside it, and the app itself had no way to add a partner. A new **People** page joins as the partner in person (with a key on that computer, or a new one), writes an invite, joins from one and accepts the reply, removes the partner, adds and removes owner keys, and clears a forgotten phone PIN or password ([The desktop app](../guide/desktop-app.md#people)). The phone's own partner messages now mention the app.
- **Keys in the desktop app:** make, restore, show a recovery phrase again, save a copy and import one. Making a key is one widget, shared by Set up, People and joining, and refuses a taken name before anything is typed.
- **Request exit** on the Phone page, signed or to approve on the phone; **Send a change from a file** in Approvals, for a change the partner approved and sent back, which before could only be sent with the CLI.
- **The file browser** takes a typed folder and, on Windows, every drive.
- **Fixes:** the Settings page lost what was being typed into a list's field at every read of the phone (every 5 seconds); a bug in a job or while reading the phone ended the connection's thread and left the window waiting for ever (now it is reported and the connection made again); a background task that stopped on a bug left a spinner for ever; several fields had no name for screen readers.
- **Tests that drive the window:** egui_kittest clicks and types through making a key and checking its phrase, restoring one, setup's first step, showing a phrase, joining from an invite, joining in person, request exit, a refresh while typing, and copying a key out and in; and draws every page in both themes, which fails on a character missing from the fonts or a field with no name.

## 17. The desktop app (2026-12-02 to 03)

- **`quitlock-gui`, a desktop app for Windows and Linux** ([The desktop app](../guide/desktop-app.md)): connect in one click (it reconnects by itself), the phone's state with any countdown or waiting change, a settings editor with a live review of what tightens and what loosens, approvals on the phone and from a file, the history, and the five setup steps. Releases carry it for both systems.
- **One library for both programs.** The CLI's code moved into `desktop/`: `core` (`quitlock-core`) does every operation, `cli` (`quitlock`) and `gui` (`quitlock-gui`) only ask and show. The CLI's commands and output are unchanged ([Repository](repository.md)).
- **cargo-deny** checks the dependencies on every push: advisories, licences, banned crates and sources ([Building](building.md#dependencies)). Its first run moved curve25519-dalek to 5.1.0 (RUSTSEC-2026-0620, in a part QuitLock never built).
- **Smaller programs:** release builds use link-time optimisation and leave out symbols.
- **The USB accessory no longer refuses a fast answer.** Found by the owner on the first armed tester build: the phone often answers the sync in the same moment the computer's write of it reports done, and the program took the not-yet-collected write for one not yet sent ("the sync was answered before it was sent"). The answer carries the sync's fresh nonce, so the phone had read it; the program now collects the write and goes on. Never seen before because the accessory had not been used on a real phone.
- **Replugging should no longer lose the phone to adb.** Found by the owner with the desktop app: after a replug, adb did not show the phone again until `adb kill-server`. Just after a replug the adb server lists the phone a moment late, and the program then switched the phone to the USB accessory under it. A phone with USB debugging on is now never switched while adb runs; the program waits up to 10 seconds for adb instead, and for a phone adb reports offline for a moment ([Connecting](../design/connecting.md)).
- **The app cannot trap anyone by failing** ([When the app fails](../design/enforcement.md#when-the-app-fails)). Asked for by the owner after the accessory bugs: a fault in a connection now ends only that connection, crashes are recorded (no messages), and a main screen that fails or keeps crashing opens **Recovery**, also on the icon's long-press, with the ways out on a screen of its own. Random and damaged input tests cover every parser and the bundle processor.
- **Re-pairing from a file.** `quitlock enrol --to-file --device-id <ID>` makes a re-pair bundle without a connection; the phone shows its ID during a re-pair. Before, a file enrolment always carried a new device ID, which a phone that already had one refused.
- **Setup recommends the owner phone PIN,** so Request exit on the phone works without the computer.
- **Desktop app: no more empty boxes.** Some marks were missing from the app's fonts; they are replaced, and a test checks every character the window can show.

## 16. Own domain, tester builds (2026-12-02)

- **Tester builds** (`scripts/build.sh apk --tester`, package `org.quitlock.tester`): a release build in every way, signed with the local debug key, plus an override code made on the computer that built it, which removes QuitLock at once. For testing what a release does without dev-build shortcuts in the way (replaced by tester mode, section 22: [Building](building.md#tester-mode)).
- **Package ID `org.quitlock`** (dev builds `org.quitlock.dev`), now that the project owns `quitlock.org` ([Decisions](decisions.md#package-id)). A phone with an older build must remove it first; `quitlock provision --check` says so.
- **A security policy** (`SECURITY.md`): report privately through GitHub's vulnerability reporting; what counts, and what the documented limits leave out.
- **CodeQL:** `quitlock status` was reported as logging sensitive data. It prints only which kind of phone lock each person has (PIN, password, screen lock), never the PIN itself; the helper was renamed to say so.
- **The book and README** have a logo, badges, callouts for warnings and a new [Tested devices](../guide/tested-devices.md) page.

## 15. Fixes from the first phone test (2026-12-01)

The first armed test on a real phone (Android 13) went badly; these are the fixes. [Decisions](decisions.md) has the reasons.

- **No more sessions, and no tap.** A command plugs in, connects, works and disconnects. The phone answers while it is unlocked, and says so when it is locked. Over adb the CLI wakes the app with a broadcast only the shell can send; over the USB accessory a screenless activity takes the accessory. Connection protocol 2: the phone ends a connection with a `BYE` that says why.
- **The CLI no longer hangs.** It used to wait 5 minutes for Connect to PC. It now answers at once or says what to do: an unauthorised, offline or unpermitted phone stops setup at once, adb calls time out, and only an unlock and Android's accessory chooser are waited for (a minute each).
- **Allow USB debugging (5 min)** replaces Connect with USB debugging, for armed phones on computers without the accessory. New events `debug_window_open` and `debug_window_close`; old session entries still show.
- **Setup's settings reach the phone, or are kept.** They are saved to `quitlock.toml` first, sent, read back and compared. `enrol` and `provision` take `--config`. Running setup again on an enrolled phone sends them as a config change. An unfinished removal no longer wipes a new enrolment (new event `removal_abandoned`). The phone no longer shows default settings as if they were in force, and status no longer runs a self-check.
- **A short main screen.** One setup stage (not set up, almost set up, not armed, armed) drives every message. The screen keeps the state, the settings once they exist, one self-check line, any countdown or approval, and the computer line; People, Checks and apps, History, and Leave or recover are now their own screens.
- **`quitlock dash`** reconnects by itself and reads only new log entries.
- **The DNS filter host is checked before the phone uses it.** Setup, `config validate`, `config push` and `enrol`/`provision --config` try it from the computer (DNS over TLS on port 853, as Android does). Before, a wrong host showed up only when arming failed.
- **`quitlock config edit`** opens the phone's settings in your editor and sends the change. `config pull` replaces an existing file after asking; it used to refuse, though setup told you to run it on the file setup wrote.
- **Tested** 2026-12-01 by the owner on a Samsung Galaxy S20 FE on Android 13, with a dev build: `quitlock setup` from start to end, the chosen settings on the phone, arming, the policies in effect, and CLI commands over adb with nothing tapped (`quitlock status` answered in 0.4 seconds). Not covered there, because a dev build leaves adb on: the USB accessory and Allow USB debugging, which need a release build armed.

## 14. Review fixes (2026-11-18)

Fixes from a review of the whole project, safety first.

- **What the phone needs is never suspended,** whatever the blocklist or install policy: core system apps (Settings, the system UI, the phone and emergency apps, the permission controller, the package installer), and the keyboard, home screen, dialer and SMS app in use when they are system apps or were there at arming. If every app in one of those roles would be suspended, the one in use is kept. The self-check names what was kept. The CLI warns when a blocklist names a well-known one.
- **Removal can no longer get stuck.** Teardown tries every step even when one fails. It keeps device owner until all of them have taken, and upkeep finishes a removal left half-done. A Private DNS that will not go back to automatic no longer stops it; the screen names the host instead. After a removal that finished while the app was closed, the screen says so and offers Uninstall. New event: `teardown_failed`.
- **A failing step no longer stops the background check.** Applying a due change, finishing a removal, the self-check and starting an update each run on their own. A failure is shown on the status screen and logged once (`upkeep_error`). Boot and the periodic job no longer crash the app.
- **Arming is all or nothing.** If a step fails after Private DNS was set, every policy applied so far is undone, so a phone is never left restricted while it shows as not armed.
- **Damaged state no longer stops the app.** The stored state is read whole, under one lock shared by every writer, and kept in two copies. If both are damaged, each unreadable value is replaced by the strict one and a partner is assumed until a new key is paired; the screen and the log say so. Teardown takes the bundle processor's lock first, so a bundle cannot save its keys back after a removal.
- **A session that fails while opening is closed at once,** rather than left open with adb on until its time limit. Closing a session turns adb off even if logging or stopping the tamper watch fails.
- **The phone no longer claims USB debugging is off when QuitLock leaves it alone.** A dev build never controls adb, and neither does an unarmed phone. The arm dialog, the Computer section and the session notification said it was off outside sessions anyway. They now say what is true for that build and state.
- **Builds use `--locked` again** in `scripts/build.sh`, and say how to fix a lockfile that fell behind `Cargo.toml`.

## 13. Usability (2026-11-17)

- **CLI:** `quitlock setup`, a guided first run (key, phone, app, a first config, provisioning), and `setup --udev`. A new key's recovery phrase is checked back. Keys are unlocked before a session opens, and typos are asked again. `provision` gets its APK before changing the phone and enrols over adb. `enrol --key` is optional; several keys give a menu. "Send it?" before loosening (`--yes` skips). Questions in every command use arrow-key menus, yes/no toggles and hidden PIN fields that collapse to one line once answered, drawn with crossterm, which the CLI already used; a plain fallback for scripts and `NO_COLOR`. Clearer errors throughout; `--out` as an alias of `--to-file`; the udev rule covers Pixel phones.
- **Phone:** Settings (theme, history, keep the screen on, notification settings, the protection in force, saving the history and a status report, About). Config changes proposed on the phone, and Allow for a suspended app. Developer tools in dev builds. The session notification opens the app and has Disconnect.
- **Fixes:** the main screen no longer reads the phone's state on the main thread every second; no crash when work finishes after the screen closes; rotation keeps an arm or approval in progress; buttons are disabled while a phone secret is checked; plain-language refusals; the USB accessory's session hand-offs (a claimed session that never started, a sync sent twice, a dead CLI blocking the next one).
- **Sessions over the accessory last 15 minutes;** with adb, still 5.
- **The package ID is `dev.t342.quitlock`,** under the owner's domain, in place of the placeholder `org.quitlock.app`.
- **Docs:** this book replaces the build specification, the protocol specification and the docs folder; the README is short and for users.
- Not run: the device suite and every UI check, because neither emulator image would boot on the development computer.

## 12. Sessions over the USB accessory (2026-11-17)

Android Open Accessory is the default session transport on Linux, with no adb; adb stays for Windows and as the fallback. A new **Connect with USB debugging** button turns adb on for one session. The phone's link stays open between sessions; the CLI finds phones by their USB interfaces and nothing else. Unit-tested on both sides; not yet run on a phone.

## 11. Release pipeline (2026-11-16)

Signed releases from CI on version tags, `SHA256SUMS`, provenance attestations, `scripts/verify-release.sh` to rebuild a release and compare it, the README, the threat model, the uninstall guide and the manual checklist for real phones.

## 10. Updates, the event log, the tamper watch (2026-11-16)

The session's tamper watch (a proxy, an install over USB, a released app, cancelled jobs, background restrictions, the battery exemption) ends a session on any of them. A foreground service keeps the app alive during a session; boot and periodic self-checks. QuitLock asks to leave battery optimization before arming.

## 9. People and approvals (2026-11-15)

Phone PINs and passwords for both people, on QuitLock's own keypad; the owner may use the screen lock. Waiting changes on the phone, drafts, Request exit on the phone, three ways for a partner to join and to approve, `partner_remove`, `phone_secret_allow`, recovery phrases.

## 8. Partner mode (2026-11-15)

Two signatures for loosening changes, `partner sign`, plain-language summaries in `inspect`, `replaces` in config bundles.

## 7. Provisioning assistant (2026-11-15)

`quitlock provision --check` and `provision`: preflight for accounts, users, profiles and other owners, guided removal, the dpm error messages explained, manufacturer notes.

## Between 6 and 7: re-pairing, history, looks (2026-11-15)

"Pair a new key" replaced the keyless exit; the signed exit works in solo mode. The event log, `log pull` and `log verify`. The app restyled with a dark theme; colour in the CLI and `quitlock dash`.

## 6. App rules (2026-11-15)

Install policies, trusted installers, block and allow lists, browser detection, suspension, a periodic job.

## Between 5 and 6: builds and updates (2026-11-15)

`scripts/build.sh`; `update` bundles, checked and installed silently after the delay; `quitlock update` and `update --github`.

## 5. Delays (2026-11-14)

The delay engine and its clock rules, pending actions with Cancel, and the keyless exit (later replaced by re-pairing).

## 4. Config and enforcement (2026-11-14)

Config apply, the user restrictions, Chrome's managed configuration, teardown, `config push` and `config pull`. The `INTERNET` permission was allowed for the Private DNS call.

## 3. Sessions and file import (2026-11-14)

Connect to PC over adb, the hello, `status`, `send`, `enrol`; Import bundle from file as the second transport; adb switched off outside sessions.

## 2. Keys and bundles (2026-11-14)

CLI keys and encrypted key files, bundle creation and signing, `inspect`; the Kotlin verifier passing the shared vectors.

## 1. Device owner (2026-11-14)

The admin receiver, device owner on an emulator, the three lifecycle states, the DNS lock, dev-build removal.

## 0. Scaffold (2026-11-14)

Repository, licence, CI, the protocol specification and the first shared test vectors.
