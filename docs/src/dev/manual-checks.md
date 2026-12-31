---
title: "Manual checks"
description: "What the emulators cannot show: checks to run on a real phone, how to run each one, and what should happen."
---

What the emulators cannot show ([Testing](testing.md)). Each item says how to check it and what should happen. When one is done, record the phone, its Android version and the result under the matching item in [Platform facts](platform-facts.md).

Use a phone you can wipe. Where an item says "release build", a dev build in [tester mode](building.md#tester-mode) will do for most items: it behaves as a release, and **Remove now (dev build)** in Settings removes it at once if something goes wrong. It cannot test updates: a dev build cannot update itself. Elsewhere a dev build will do (it can be removed instantly with **Remove now**). A real release build that is armed can only be removed by an exit that waits out the delay, so set the delay tier to `short` (3 hours) in its config first.

- [ ] **Tester mode.** In a dev build, turn tester mode on in Settings, set up and arm. Expected: the main screen shows Dev · tester mode; arming is refused without a finished setup; the Arm screen says USB debugging is kept off, and it is; Leave or recover offers no Remove now while armed. Turn tester mode off while armed: USB debugging can be turned on again; on again: it is turned off at once. The history shows each switch. **Remove now (dev build)** in Settings removes QuitLock at once, and the history (`quitlock log pull` before the uninstall) shows a dev removal.
- [ ] **Dev disarm.** In a dev build, arm with a config and a blocked app, then Settings, **Disarm now (dev build)**. Expected: the phone shows not armed; Private DNS, the restrictions and suspended apps are released; `quitlock status` shows the same keys and config; Arm works again without setup. With an exit pending first, the exit is cancelled.
- [ ] **F-Droid.** Armed with `trusted_installers` including `org.fdroid.fdroid` (the default), install F-Droid from f-droid.org through the browser. Expected: F-Droid runs; an app installed from F-Droid runs; another APK installed from the browser is suspended. *F-Droid itself runs (S20 FE, dev build, 2026-12-05); the other two are still to check.*

## Setting up

- [ ] **Provisioning on real phones** ([platform facts](platform-facts.md), item 11). Run `quitlock provision --check` on a phone with a Google account, a second user and, on a Samsung, Secure Folder. Expected: each is listed, accounts by type only, never by name. Then `quitlock provision` gets the phone to device owner. Note anything a manufacturer does differently, for Samsung, Xiaomi and OnePlus at least.
- [ ] **adb on Windows.** Run the Windows CLI against a phone through the Google USB driver, and the manufacturer's driver if there is one. Expected: `provision --check` and `quitlock status` work.
- [ ] **The battery dialog on manufacturer builds.** Tap Arm. Expected: Android's dialog asking to let QuitLock run in the background. After Allow, the self-check is clean. Some manufacturers add their own battery managers; note whether QuitLock shows up in them and whether they can restrict it.
- [ ] **Setup names browsers that will be suspended** (issue #15). On a phone with Samsung Internet, and another browser installed (Firefox, say), run `quitlock provision --check` and the desktop app's Set up. Expected: both are named and Chrome is not; the desktop app does not go on until the box is ticked; `quitlock setup` asks before going on. Also run `adb shell cmd package query-activities --components --query-flags 0x20000 -a android.intent.action.VIEW -c android.intent.category.BROWSABLE -d https://quitlock-browser-check.invalid/` and note whether this Android takes `--query-flags` and lists every browser, or only the default one without it ([platform facts](platform-facts.md), item 4).

## Connecting (any build unless noted)

- [x] **No tap.** (Galaxy S20 FE, Android 13, dev build, armed, 2026-12-01: `quitlock status` in 0.4 seconds.) On a phone set up with `quitlock setup` (not armed), run `quitlock status` with the phone unlocked. Expected: the answer within about 2 seconds, nothing tapped on the phone.
- [ ] **adb not authorised.** Revoke USB debugging authorisations in Developer options, replug, and dismiss the prompt. Run `quitlock setup` and `quitlock status`. Expected: both stop at once and say to accept "Allow USB debugging?".
- [ ] **Locked.** Lock the phone and run `quitlock status`. Expected: "The phone is locked" and a wait; unlocking within a minute lets it finish. Lock the phone during `quitlock dash`. Expected: it says the phone is locked, and reconnects after unlocking.
- [ ] **Setup twice.** Run `quitlock setup` again with a different setting. Expected: no "already has keys" stop; it sends a config change, reads it back and shows the settings match. The main screen shows the new settings.
- [ ] **Old app.** With an app from before 2026-12-01 on the phone, run `quitlock status`. Expected: it says the app did not answer and to update it.

## USB accessory (Linux computer, release build armed)

The accessory works in everyday use after setup (owner, 2026-12-24). The checks below are particular cases, not yet reported on one by one.

- [ ] **First connection** ([platform facts](platform-facts.md), item 22). With the phone in file transfer mode, run `quitlock status`. Expected: Android asks which app to open for the QuitLock CLI. Choose QuitLock and Always. Expected: the status appears with nothing else tapped; adb stays off throughout (`adb devices` lists nothing).
- [ ] **The other USB modes.** Repeat from charging only, and from photo transfer (PTP). Note whether the CLI finds the phone in each.
- [ ] **Later connections.** Run `quitlock status` twice more, unplugging between them and not. Expected: no dialog after Always; each works.
- [ ] **A large transfer.** `quitlock log pull` with a long history, and `quitlock update` with a release APK. Expected: no hang, no error.
- [ ] **Killed CLI.** Press Ctrl-C during `quitlock dash`, then run `quitlock status` with the cable still in. Expected: it works (the stale data is skipped).
- [ ] **Without permission.** On a Linux account without the udev rule, expected: the CLI prints the rule. After installing it and replugging, it works.

## The debugging window (release build, armed)

- [ ] **adb switched by the device owner** ([platform facts](platform-facts.md), item 13). Arm. Expected: the computer loses adb; `quitlock status --transport adb` says to tap Allow USB debugging. Tap it. Expected: adb comes back, with no developer-options step; several commands work in a row; the screen counts down from 5:00; at 0:00 adb goes, and the history shows it opened and closed.
- [x] **Developer options while armed** ([platform facts](platform-facts.md), item 13). With no window open, open Settings, Developer options, and try to turn on USB debugging and wireless debugging. Expected: the switches are blocked ("Blocked by your admin" or greyed out), or turn themselves off at once; adb stays off. *Android hides that part of the menu, so there is no switch to turn on (owner, 2026-12-24).*
- [ ] **Turn off.** Allow USB debugging, then tap Turn off USB debugging, on the screen and in the notification. Expected: adb goes at once.
- [ ] **adb authorisation survives** ([platform facts](platform-facts.md), item 14). Open a second window. Expected: no new "Allow USB debugging?" prompt on the phone.
- [ ] **Wireless debugging** ([platform facts](platform-facts.md), item 16). If the phone offers it: try to turn it on during a window. Expected: the window closes, and wireless debugging is off afterwards.
- [ ] **A reinstall over adb is recorded** (added 2026-12-15). With a release build armed (version code 1), open a window and run `adb install -r` with a release APK of version code 2 signed with the same key. Note whether Android allows it. If it does, expected: the window ends as the app restarts, and the history shows "Replaced by version … outside QuitLock's own update", in red in the desktop app. An update sent with `quitlock update` shows "Updated to version …" instead. Record the result in [platform facts](platform-facts.md), item 16.
- [ ] **The window's alarm** (added 2026-12-15). Open a window, then run `adb shell dumpsys alarm | grep -A3 org.quitlock`. Expected: one alarm for `WindowAlarmReceiver`, about six minutes ahead. Look through `adb shell cmd alarm help` for anything that removes another app's alarm, and try it. Expected: none does; if one does, the window closes or the alarm is still listed. Tap Turn off: the alarm is gone. Record the result in [platform facts](platform-facts.md), item 16.
- [ ] **Shell commands the emulators lack.** During a window, look at `adb shell cmd -l` for manufacturer services, and try any that look as if they could change networking, apps or policy. Expected: either refused, or the window closes. Add what is found to [platform facts](platform-facts.md), item 16.

## The main screen

- [ ] **Each stage says one thing.** Not set up (app installed, not device owner), almost set up (device owner, before enrolment: stop `quitlock setup` after the device-owner step), not armed, armed. Expected: the main screen and Settings agree each time; no settings are shown before enrolment.
- [ ] **The new look** (added 2026-12-25; seen on emulators only). Go through the main screen, People, Settings, Choose apps, the review and the Arm screen, and compare them with [Look and feel](look.md): in light and dark (Settings, **App icon and theme**), not armed and armed, with a countdown, and with a change waiting for two partners. Expected: Inter for text and JetBrains Mono for titles, states and numbers, in the sheets too; the time left inside a ring; an approval bar with a check for each person who approved. On a Samsung, none of it is in One UI's own type or shapes. At the largest font and display size: nothing is cut off, the state's name wraps rather than overflowing, and the approval bar's circles go on to a second row.
- [ ] **Movement** (added 2026-12-25). Expected: opening a screen, a sheet and the ring are smooth, also on an older phone. With **Remove animations** on in the phone's accessibility settings, nothing moves, and arming still shows the closed padlock.
- [ ] **TalkBack on the new screens** (added 2026-12-25). Expected: the state is read as a heading; the approval bar as one sentence ("1 of 2 approvals. Approved by: the owner. Still needs: the partner."); a sheet's question is read when it opens, and nothing behind it can be reached; an app to choose is read with its name, where it came from and whether it is ticked; icons are skipped. The PIN panel's keys and what is typed are still not read, and a screenshot of it is still refused.
- [ ] **The desktop app's new look on Windows** (added 2026-12-25), and on a screen scaled to 125% or 150%. Expected: the fonts and the rail are sharp; Choose apps fits the smallest window; the theme follows Windows.
- [ ] **The update reminder** (added 2026-12-26; [Phone app](../guide/phone-app.md#update-reminder)). On an armed release build, a week after its last update, with notifications allowed. Expected: a silent notification within about 15 minutes of the phone being in use, and a card on the main screen; **See the newest version** opens the release page in Chrome or Vivaldi; **Remind me in a week** removes both.
- [ ] **Changing the app icon** (added 2026-12-25; [platform facts](platform-facts.md), item 41). With QuitLock's icon placed on the home screen, on One UI and on a Pixel: update from 1.0.0-rc4, then Settings, **App icon and theme**, choose the stop sign, restart the phone, and choose the padlock again. Expected: after each step exactly one QuitLock icon in the list of apps, which opens QuitLock and offers Recovery when long-pressed. Note whether the one on the home screen keeps its place, moves or goes. With themed icons on, both show in one colour.
- [ ] **Choosing apps** (added 2026-12-25; [The phone app](../guide/phone-app.md#choosing-apps)). On a phone in daily use, open **Choose apps…**. Expected: it opens within a second or two and scrolls smoothly; every app has its name and icon; nothing the phone needs is offered under Block. Block one app, and allow one, then send each. The same from the desktop app, on Linux over the USB accessory and on Windows during a debugging window: the icons come in as you scroll, and connecting, reading the status and sending still work afterwards.
- [ ] **Arming from its own screen** (added 2026-12-25). Expected: the browser that came with the phone is named among the apps to be suspended; the padlock closes only once the phone is armed, with the screen back at its top so that you see it, and the main screen then says **Armed** from the first moment. Offline, the padlock stays open and the screen says why.

## Filtering

- [ ] **Chrome obeys its managed settings** ([platform facts](platform-facts.md), item 2). With real Chrome, after arming: incognito is unavailable; a Google search shows SafeSearch locked on; Chrome's secure DNS setting is off and managed; a domain from `url_blocklist` is blocked; a domain from `url_allowlist` opens if the DNS provider allows it.
- [x] **Chrome's adult-site filter** (`chrome.safe_sites`, [platform facts](platform-facts.md), item 2). It is on in a new config; on an older config, turn it on and push it (it applies at once). Expected: `chrome://policy` shows `SafeSitesFilterBehavior` = 1; a few adult sites that the DNS filter misses are refused by Chrome; ordinary sites still open. *Works in Chrome (Galaxy S20 FE, Android 13, dev build, 2026-12-14, owner's test). Vivaldi is still to check.*
- [x] **An AI chat site that Chrome's adult-site filter let through** (2026-12-25, Chrome and Vivaldi). *The filter was on (owner, 2026-12-25), so Google's classification misses the site too ([platform facts](platform-facts.md), item 40).*
- [ ] **Block a service** (added 2026-12-25; [Everyday use](../guide/everyday.md#blocking-a-service)). Armed, in Settings, Protection, choose X and approve; then the same with another service from the desktop app. Expected: the review shows only tightening, it applies at once, the app is suspended if it is installed, and the site and its subdomains are refused in Chrome and Vivaldi. Removing the entries waits out the delay.
- [ ] **Sites QuitLock blocks** (added 2026-12-31; [Browsers](../guide/browsers.md#sites-quitlock-blocks)). Armed, in Chrome and in Vivaldi: open two search engines from the table, a page in the Wayback Machine and a web proxy. Expected: each is refused. Google, Bing and DuckDuckGo work. Add one of the refused sites to **Allowed sites** and let the delay run out. Expected: it opens, and the others stay refused. Then make a refused engine the browser's search engine, and note what a search from the address bar shows.
- [ ] **DNS fails closed.** On a network that blocks port 853 (DNS over TLS), or with a firewall rule doing so, expected: no names resolve, and nothing falls back to unfiltered DNS. Back on a normal network, browsing works again.
- [x] **Safe mode while armed.** QuitLock does not block safe mode ([Decisions](decisions.md#not-blocking-safe-mode-or-a-factory-reset-2026-12-15)). Arm, then restart into safe mode (long-press Power off in the power menu, or the phone's own key combination). Expected, and to record either way: Private DNS stays on the filter host and locked; apps QuitLock suspended stay suspended; Chrome still has incognito off and SafeSearch on. After a normal restart, the self-check is clean. **Seen** (owner, 2026-12-18): QuitLock's protections are not affected in safe mode, and QuitLock keeps running normally.
- [ ] **The fallback filter** (added 2026-12-20; [platform facts](platform-facts.md), item 33). Armed, with a config that has a fallback, on Wi-Fi you control: block TCP port 853 to the DNS filter's addresses at the router. Expected: Private DNS moves to the fallback, the main screen says so, the history has a `dns_fallback` entry, and sites open; note how long it took, and whether opening the app made it sooner. Unblock: within about 15 minutes it moves back. Then block port 853 entirely: it moves to the fallback, back about two minutes later with "the fallback did not answer either", and stays on the DNS filter for an hour. A sign-in page on public Wi-Fi moves nothing.
- [ ] **Joining a network does not move the filter** (added 2026-12-22). Armed, with a config that has a fallback and mobile data off, turn Wi-Fi off and on a few times, a minute apart. Expected: the history gets no `dns_fallback` entry.
- [ ] **The move off the old filter** (added 2026-12-20; release build). Armed with 1.0.0-rc2 and its default config (CleanBrowsing's Family filter), start a change that lowers the delay, then update the app to the next release. Expected: at the first start, the history has a `dns_migration` entry and the new config; Settings and the main screen show `family.cloudflare-dns.com` with the fallback `adult-filter-dns.cleanbrowsing.org`; Reddit opens and YouTube is not in Restricted Mode; an adult site is still blocked; the countdown keeps its time left, and when it applies the DNS filter stays the new one. Restart the phone: nothing moves again.
- [ ] **QuitLock's name in Android's screens** (added 2026-12-22; [platform facts](platform-facts.md), item 35). Armed, look at the lock screen and the top of Settings, tap a blocked setting (Private DNS, say) and open a suspended app. Expected: QuitLock where Android said "your organization", and "QuitLock has blocked this action." in the dialogs; note any screen that still shows Android's own text. Remove QuitLock. Expected: neither is left.
- [ ] **A VPN app** ([platform facts](platform-facts.md), item 7). Install a VPN app before arming, connect it, then arm. Expected: it is disconnected and cannot connect again. *So on an Android 17 emulator (2026-12-26). On Android 10 and 11 expect it to stay usable, with the DNS filter still applied; whether a full VPN gets around anything there is to be seen.*
- [ ] **No proxy in browsers** (added 2026-12-15). Armed, open `chrome://policy` and `vivaldi://policy`: `ProxyMode` is listed as `direct`. During a debugging window, `adb shell settings put global http_proxy 127.0.0.1:9`, then load a page in each browser. Expected: it loads (the browser ignores the proxy), and once the window closes the self-check reports the stored proxy. Clean up with `adb shell settings delete global http_proxy` in another window. Record it in [Platform facts](platform-facts.md), item 2.

## App rules

- [ ] **Installs from stores** ([platform facts](platform-facts.md), item 5). After arming, install an app from the Play Store and one from F-Droid. Expected: both run. Install one from a browser download. Expected: suspended, and listed on the status screen. Also note what is recorded for F-Droid's privileged extension, if present.
- [ ] **A new browser** from the Play Store that is not supported (Firefox, Opera GX). Expected: suspended, and the status screen says why.
- [ ] **A browser that came with the phone** (issue #15). On a Samsung phone, arm with Samsung Internet installed and enabled. Expected: Samsung Internet is suspended, links open in Chrome, and nothing the phone needs is suspended with it (note any other app suspended as a browser). Add it to `browser_allowlist`: after the delay it runs. Also update an already-armed phone from a build before this change. Expected: Samsung Internet is suspended at the first check.
- [ ] **Candidate browsers** ([Browsers](../guide/browsers.md), "Testing a browser"). With a dev build, for each of Edge, Brave and Chrome Beta (Vivaldi done 2026-12-05): install it after arming, check each column, and record the results in the table. Then, with a release build: the browser is suspended until it is marked verified.
- [ ] **What the phone needs is kept** (milestone 14). With a password screen lock, blocklist the keyboard in use, the home screen, the dialer and `com.android.settings`, then push the config. Expected: none of them is suspended, the status screen names them as kept, and after a reboot the password can be typed. Note which packages the maker uses for each.
- [ ] **How late the periodic check runs** ([platform facts](platform-facts.md), item 3). With QuitLock's process stopped (reboot, don't open it), install an app from a browser download and leave the phone idle. Note how long until it is suspended, with the battery exemption allowed.
- [ ] **Suspended apps on the computer** (added 2026-12-15). Armed, with a sideloaded app and an unsupported browser suspended, run `quitlock status` and open the desktop app's Phone page. Expected: both listed with their reasons, as on the phone's Checks and apps screen. **Allow…** next to the browser opens Settings with it under Allowed browsers; sending it starts a delayed change, and once it applies the browser runs.
- [ ] **OrNET** (added 2026-12-26). Armed (release build or tester mode), install "Dark Web Browser : OrNET" from the Play Store. Expected: suspended within seconds, and the checks screen names it and says why. Also with it installed before the update that knows it. It need not be opened.
- [ ] **An app with a VPN** (added 2026-12-26). With Cloudflare's 1.1.1.1 installed and connected, open **Arm**. Expected: it is named among the apps that will be suspended. Arm. Expected: it is disconnected and suspended, and **Checks and apps** says it has a VPN. Allow it, wait out the delay and open it. Expected: it opens, and cannot connect. Also note every other app suspended for a VPN, what it is for, and whether any of them came with the phone.
- [ ] **Nothing suspended by mistake** (added 2026-12-26). On a phone in everyday use, with the update that brings the VPN rule: go through **Checks and apps** and note each app that is not a browser and has no VPN. Expected: none. Note too how long **Choose apps** takes to open the first time on a phone with many apps.
- [ ] **Browsers with Tor from the Play Store** (added 2026-12-26; [Browsers](../guide/browsers.md#at-a-glance)). Armed (release build or tester mode), install one or two from the table. Expected: suspended within seconds, and the checks screen says why. In the app log, `browser_by` says whether it would have been found without its name (`custom_tabs` or `contents`); note it. It need not be opened.
- [ ] **The apps named in 1.0.0-rc5** (added 2026-12-26; [the standard blocklist](../guide/app-lists.md#the-standard-blocklist)). Armed, install a comic reader from the list from F-Droid, and UserLAnd or Virtual Master from the Play Store. Expected: suspended, and **Checks and apps** says they are on QuitLock's own list. They need not be opened.
- [ ] **An app with its own DNS on the standard blocklist** (added 2026-12-23). Armed, install Pix-EzViewer or Pixiv-MultiPlatform from F-Droid. Expected: suspended, and the status screen says it is on QuitLock's own list. No account is needed, and it need not be opened.

## Content inside apps (added 2026-12-23)

What apps still show on an armed phone. These are questions, not checks with an expected result: record the answer in [Content inside apps](../guide/content-in-apps.md), with the phone, the QuitLock version, the DNS filter and the date. Nobody needs to go looking for adult content: an app's settings, and content already known to be marked, answer most of them.

For each app, the same five questions:

1. Does content the app marks as adult load? Images, videos and previews can differ.
2. Does content nobody marked load?
3. Is there a switch for adult content, what is it set to on a new account, and can it be turned back on in the app?
4. Does the web site, in Chrome and Vivaldi, behave like the app?
5. Does the app read managed configuration (`android.content.APP_RESTRICTIONS` in its manifest), and is there a setting for adult content in it?

### X (Twitter) and Bluesky

- [x] **X's marked images.** *Not filtered: explicit images load, in the app and on the web site (owner, 2026-12-25). On 2026-12-23 marked ones showed a loading error; why is not known, and the DNS filters block none of X's known addresses ([platform facts](platform-facts.md), items 38 and 40).*
- [ ] **Where X's result holds:** signed out, where X is thought to show no explicit content (owner, 2026-12-23, not confirmed), and with an account that has no birth date, for which X's [rules](https://help.x.com/en/rules-and-policies/adult-content) hide marked posts.
- [x] **Bluesky's web site.** *Not filtered: images marked as explicit load, as in the app (owner, 2026-12-23).*
- [ ] **The rest of Bluesky:** videos, custom feeds, and other apps for the same network.
- [ ] **Bluesky's managed configuration:** watch [issue 12854](https://github.com/bluesky-social/social-app/issues/12854). If it is added, QuitLock setting it is a new feature, for the owner to decide.

### Other apps

- [ ] **Reddit:** communities and posts marked NSFW, and clips embedded from Redgifs, which both filters block.
- [ ] **Photo and video apps:** Instagram, Threads, Facebook, TikTok, Snapchat, YouTube, Twitch and Tumblr. Pinterest too, though its rules do not allow adult content, so it can come last.
- [ ] **Mastodon and other federated networks,** where each server has its own rules and address.
- [ ] **Messaging apps:** Telegram (public channels and bots), Discord (age-restricted channels), WhatsApp channels, and Google Messages.
- [ ] **AI chat sites** (added 2026-12-25). *The default DNS filter lets many through ([platform facts](platform-facts.md), item 40).* The owner reported the sites to Cloudflare on 2026-12-25. Once it has had time to act, ask its filter again, from a computer.
- [ ] **AI chat and image apps:** whether they produce adult content, and whether they have a switch for it.
- [ ] **Streaming, reading and game apps:** films, web comics, e-books, audio, and games with adult content.
- [ ] **App stores:** F-Droid first, since it is trusted by default. It has no label for adult content (its index of 2026-12-23 has none), but carries apps for sites that host some, such as Pixiv, which neither DNS filter blocks ([platform facts](platform-facts.md), item 38). Note what those apps show on an armed phone. The Play Store's rules do not allow adult apps; note what its parental controls add.

### Ways round that any app could have

- [ ] **Pages opened inside an app** (its built-in browser): whether the DNS filter blocks an adult site there, and whether SafeSearch holds. Some apps open Chrome's own tabs, where Chrome's settings should apply, and others show the page themselves, where they do not. Note which app does which.
- [ ] **Search inside apps:** image results in the Google app, the home screen's search bar and Google Lens, which are not a configured browser.
- [x] **Search engines the default filter does not force SafeSearch on:** what their image results show in Chrome and Vivaldi. *Adult content, on Brave Search and others (owner, 2026-12-31, issue #46). They are [blocked](../guide/browsers.md#sites-quitlock-blocks) since.*
- [ ] **Apps that look names up themselves,** by their own secure DNS or fixed addresses. The phone's DNS filter never sees those lookups. Two Pixiv apps on F-Droid do, by their source, and are on the standard blocklist since 2026-12-23. Find out whether any common app does too; one that does could be a case for the standard blocklist ([Apps QuitLock allows and blocks](../guide/app-lists.md#tell-us-about-an-app)).
- [ ] **Apps that carry other sites' content,** such as translators, web archives, news readers and cloud storage.

## Secrets and screens

- [ ] **Argon2id timing** ([platform facts](platform-facts.md), item 21). On a low-end phone, check a phone PIN (approve a draft). Expected: a few seconds at most.
- [ ] **The phone PIN or password comes from the key** (added 2026-12-14). Set up a phone with the desktop app and a new key. Expected: setup says the key's PIN or password is the phone's too; People on the phone shows it set; approving a draft on the phone takes the key's PIN or password and refuses another. On the phone, People offers no way to set one, only to remove it, and its button explains how to send one. Then in the desktop app, People, **Send the owner's…**: the phone says it changed. With a partner joined in person and the phone PIN box unticked, **Send the partner's…** on their computer: the partner can approve on the phone. Repeat setup with `quitlock setup` and with `quitlock phone-secret send`.
- [ ] **The PIN and password panel** (added 2026-12-16; [platform facts](platform-facts.md), item 28). Approve a draft on the phone with a PIN, then with a password. Expected: a panel rises from the bottom with the phone's keyboard already open, a number pad for the PIN; the panel sits on top of the keyboard, with Cancel and OK reachable; the keyboard's Done key is OK; dots show for every character as it is typed, never the character itself (on 2026-12-17 the password showed in clear here; [platform facts](platform-facts.md), item 30). Then:
  - Start a screen recording first and type. Expected: the recording shows nothing of the panel or of the keyboard while the panel is open, and screenshots are refused; both work again once it closes.
  - Do it with Samsung Keyboard, then with Gboard from the Play Store chosen as the phone's keyboard (changed 2026-12-26). Expected: the panel opens with the one chosen, each time.
  - Go home while the panel is open, then come back. Expected: the panel is gone.
  - With TalkBack on, open the panel and type. Expected: nothing typed is read out.
- [ ] **Approving with the screen lock** (added 2026-12-26; [platform facts](platform-facts.md), item 47). The emulator had a made-up fingerprint sensor and only AOSP's dialog. On a real phone with a fingerprint and a pattern, turn on **Approve with fingerprint or screen lock** in Settings, Extras, then approve a draft. Expected: the phone's own dialog, and the finger approves. Then:
  - Choose the pattern or passcode in the dialog instead of the finger. Expected: it approves.
  - Cancel the dialog. Expected: QuitLock's own panel opens, and takes the phone PIN or password.
  - On One UI, the same. Note what its dialog looks like, and on any phone with face unlock whether a face is offered.
  - Change the phone's pattern in Android's Settings. Expected: still on. Set the screen lock to None or Swipe, then set a new one. Expected: People shows it off, and the history says why.
  - Restart the phone and unlock it. Expected: still on, and the finger approves.
  - Repeat the first on a phone with Android 10.
- [ ] **An accessibility service's screenshot** ([platform facts](platform-facts.md), item 18). With a test accessibility service using `takeScreenshot` (API 30 and later), capture the PIN screen. Expected: the panel is black.

## Changes over time (release build)

Self-updates work (owner, 2026-12-24). Which of the update cases below were seen was not recorded, so they stay open.

- [ ] **An update from 1.0.0-rc1.** With 1.0.0-rc1 armed on the `short` tier, send `quitlock update` with a newer release APK. Expected: the CLI says the phone's version makes it wait; a 3-hour countdown, then the app updates itself without a prompt and restarts, still armed.
- [ ] **An update at once** (added 2026-12-19). With a later release armed, in partner mode, send `quitlock update` with a newer release APK signed by the owner alone. Expected: no "Send it?", no countdown and no wait for the partner; the app updates itself without a prompt and restarts, still armed, and an exit already counting down carries on. An older APK is refused before signing.
- [ ] **A countdown across a reboot and a clock change.** Start an exit, reboot partway, and try to change the time. Expected: the time is locked, and the countdown carries on from where it was.
- [ ] **The clock receiver** (dev build, not armed; added 2026-12-15). Run `adb logcat -s ClockReceiver`, then in the phone's Settings turn automatic time off and set the time a day ahead. Expected: "the wall clock was set; countdown checkpointed" at once, with `pending=none`. Then turn automatic time back on: the line comes again (at most once a minute). Record the result in [Platform facts](platform-facts.md), item 24. The checkpoint itself is covered by `PendingTest` and `DelayTest`.
- [ ] **An update from the desktop app** (added 2026-12-15). With a release build armed at version code 1, on the Phone page use **Update from a file…** with a release APK of version code 2 signed with the same key. Expected: the QuitLock app card shows the old and new versions, asks, then asks for the key; the update counts down and installs as above, and the history says "Updated to version …". An APK of the same version is refused unless **Send it again** is chosen; an older one, or a dev build's, is refused before anything is signed. **Update from GitHub…** downloads the latest release and checks it against its `SHA256SUMS`.
- [ ] **The exit.** Let an exit finish. Expected: teardown, then Android's uninstall prompt; all settings back as [Leaving](../guide/leaving.md) says.

## Added in milestone 13 (any build unless noted)

None of these could be run on 2026-11-17: neither emulator image would boot on the development computer. Those ticked were done on a Samsung Galaxy S20 FE, Android 13, dev build, on 2026-12-01.

- [x] **`quitlock setup` end to end.** On a fresh phone (or emulator) with USB debugging on, run `quitlock setup` and take each default. Expected: a key is made and its phrase checked back, the app is installed and made device owner, and the phone shows Not armed with the chosen config. Run it again with a config adjusted in the wizard; `quitlock config pull` shows exactly those settings.
- [ ] **`quitlock setup --udev`** (Linux). Expected: the rule is shown, written with sudo after asking, and after replugging, `quitlock status` reaches the phone over the accessory.
- [ ] **Theme.** Settings, Theme: Light, then Dark, then Follow the system. Expected: every screen and dialog follows at once, including the main screen behind Settings, and the choice survives a restart.
- [ ] **Dark mode or language changing mid-flow.** Settings, Theme: Follow the system. Start arming with the owner phone PIN; on the confirmation screen, switch the system's dark mode (from the quick settings). Expected: arming still goes ahead, and QuitLock takes the new colours the next time it is shown. With Developer options, Don't keep activities on, do the same: Expected: a message says the step did not go ahead.
- [ ] **Proposing while a change counts down** (armed). Start a loosening change, then Settings, Protection. Expected: a note at the top says loosening is refused until it ends; a loosening edit cannot be sent; a tightening one can, and applies at once.
- [ ] **Rotation mid-flow.** Start arming with the owner phone PIN and rotate the phone on the confirmation screen. Expected: arming still goes ahead after confirming.
- [ ] **Propose a tightening change on the phone.** With an owner phone PIN, Settings, Protection: add an app to the blocklist, review, Approve and send. Expected: it applies at once; the history shows it.
- [ ] **Propose a loosening change on the phone** (armed, solo). Turn SafeSearch off. Expected: the review says it waits the delay; after approving, the countdown appears on the main screen and Cancel drops it. In partner mode it waits for the partner instead.
- [ ] **Allow a suspended app.** Install an app from a browser download while armed. Expected: it is listed with an Allow button that opens the editor with the app added to the allowlist.
- [ ] **Save the history.** Settings, App, **History** under **Save a copy**, to Downloads. Copy it to the computer and run `quitlock log verify <file>`. Expected: the chain is unbroken.
- [ ] **The notification.** While a computer is connected or USB debugging is allowed, tap the notification: QuitLock opens.
- [ ] **Live logs keep flowing** (dev build, added 2026-12-14). Start Live logs, leave QuitLock in the background with the screen off for 15 minutes, then look at tracemark-server. Expected: a notification "Sending the developer log to your computer" stays while it streams; records (at least the heartbeat every 5 seconds) keep arriving without touching the phone; after Stop the notification goes, unless a connection is open. Before this fix the stream stopped until the app was opened (S20 FE, 2026-12-14).
- [ ] **Developer tools** (dev build). Settings, Developer tools. With an exit counting down, "Finish the countdown now". Expected: teardown runs. In a release build there is no Developer tools row.

## When the app fails (added 2026-12-03; any build unless noted)

- [ ] **Recovery from the icon.** Long-press QuitLock's icon and tap Recovery. Expected: the Recovery screen, with the state and, after Pair a new key, the device ID; Try the main screen again opens the main screen.
- [ ] **Recovery when the main screen keeps crashing** (dev build). With Developer tools, or `adb shell am crash org.quitlock.dev` twice while the main screen is open, then open QuitLock. Expected: Recovery opens instead, and lists the two crashes under Recent problems.
- [ ] **A broken connection is only that.** Pull the cable mid-command (adb, then the USB accessory). Expected: the CLI reports the lost connection; QuitLock keeps running, and the next command works.
- [ ] **Re-pair from a file** (armed). Pair a new key on the phone, then on the computer `quitlock key new spare` and `quitlock enrol --key spare --to-file pair.qlb --device-id <ID shown> --config <the phone's settings>`. Import it in Recovery. Expected: accepted, and `quitlock status` with the new key shows it as the owner key.

## Logging and dumps (added 2026-12-14; see [Debugging](debugging.md))

- [ ] **Crash dump** (dev build). Developer tools, **Crash the app now**, then reopen QuitLock. Expected: `adb pull /sdcard/Android/data/org.quitlock.dev/files/Documents/tracemark/` gets a `QuitLock-dump-*.log` whose reason names `dev-crash` and which holds the stack trace; Recovery's Recent problems lists the crash; the main screen opens as usual (one crash, not a loop). Note whether `adb pull` could read `Android/data` on this Android version.
- [ ] **Crash dump, release build.** `adb shell am crash org.quitlock` while armed (in a debugging window). Expected: a dump as above, and the app's state unchanged after it restarts.
- [ ] **Save the app log.** Settings, App, **App log**, into Downloads. Expected: "Saved."; the file starts with `Tracemark dump`, names the phone's model and Android version, has a `state` section that matches the main screen, and ends with the crash dumps on the phone; nothing in it names a site, and the only apps it names are ones QuitLock checked or suspended.
- [ ] **Before the first unlock.** Reboot and leave the phone locked for a minute, then unlock. Expected: QuitLock ran at boot as before (the self-check in the history); no crash record from logging.
- [ ] **Live logs over Wi-Fi** (dev build, armed). Start `tracemark-server --host 0.0.0.0 --token t` on a computer on the same network, enter its address and token under Developer tools, Live logs, and Start. Expected: records appear on the computer within a few seconds, with Private DNS set to the filtering resolver; Status counts batches sent. Stop: records stop. Restart the app with the stream on: it resumes.
- [ ] **Live logs over USB** (dev build). `adb reverse tcp:4318 tcp:4318`, then `http://127.0.0.1:4318`. Expected: as above.

## Moving to a new phone (added 2026-12-15)

- [ ] **No transfer of QuitLock's state** ([platform facts](platform-facts.md), item 25). With a dev build armed on one phone, set up a second phone (wiped) with the maker's transfer tool (Google's "Copy apps & data", Samsung Smart Switch) from the first. Expected: QuitLock is not on the new phone, or opens as if new: not armed, no keys, no history.

## Backups (added 2026-12-18)

- [ ] **Android's backup with QuitLock as the device owner** ([platform facts](platform-facts.md), item 31). Before setup, note what the phone's Settings say about backup (Google's, and the maker's own, such as Samsung Cloud), and run a backup. Set QuitLock up, then arm it. Expected, from the documentation: backup is off, or cannot be started, while QuitLock is the device owner. Note what Settings shows at each step, and whether backup is on again after QuitLock is removed.

## Countdown notification (added 2026-12-19)

Seen on an emulator with Android 17, except the lock screen, the restart and allowing it later ([platform facts](platform-facts.md), item 42). Any build, armed (tester mode for a dev build), on Android 13 or later unless noted.

- [ ] **The question.** After arming, the main screen shows **Show countdowns in your notifications?** **Allow notifications** opens Android's dialog. Either answer hides the card for good. On Android 12 or earlier the card never shows.
- [ ] **The countdown.** With notifications allowed, send a loosening change. Expected: a notification at once, naming the change and counting down to the same time as the main screen, without being updated every second. It goes away when the countdown ends or is cancelled.
- [ ] **Cancel.** **Cancel this change** in the notification opens the main screen with the confirmation; **Keep it** keeps the countdown, the other button cancels it.
- [ ] **Lock screen.** With the phone locked, the notification says only "QuitLock: a change is counting down".
- [ ] **After a reboot.** With a countdown running, restart the phone. Expected: the notification comes back once the phone has started, with the same end time.
- [ ] **Allowed later.** Answer **Not now**, start a countdown, then turn notifications on from **Settings**, **App**, **Countdowns**. Expected: the notification appears within a few seconds of opening QuitLock again.
- [ ] **Dismissing it.** Swipe the notification away on Android 14 or later, and note whether Android lets it go (a device owner may count as a device policy controller).
- [ ] **The connection notice.** With notifications allowed, connect a computer. Expected: "Connected to your computer" shows in the notifications, not only in the Task Manager.

## Wi-Fi (added 2026-12-26)

An emulator has no real Wi-Fi, and was reached through a forwarded port. On a phone and a computer on the same Wi-Fi network, any build unless noted ([Connecting](../design/connecting.md#wi-fi)):

- [ ] **Turning it on.** On the armed phone, turn on **Connect over Wi-Fi** in Settings, Extras. Expected: it is on at once, and on Android 17 the phone asks about the local network. Then, over a cable, **Set up this computer…** on the Phone page, unplug, and open QuitLock on the phone. Expected: the desktop app connects by itself within about 10 seconds, and says **Connected over Wi-Fi**.
- [ ] **Finding the phone.** As above, after the phone got another address (turn its Wi-Fi off and on, or restart the router). Expected: still found, which shows that broadcasts pass both ways. If not, note the phone and router, and whether typing the address works.
- [ ] **Windows.** The same on Windows. Expected: the phone is found with the firewall on, on a network marked private and on one marked public; note any question the firewall asks. Then on an armed phone in a release build: status, a change and an app update, with USB debugging never turned on.
- [ ] **Android 17's question.** On Android 17 or later, open QuitLock with Wi-Fi on. Expected: Android's dialog, once. Refused: the main screen says Wi-Fi needs it, and its button asks again or opens the settings.
- [ ] **Only while open.** Leave QuitLock. Expected: with notifications allowed, the notice **Ready for your computer**; after 3 minutes it goes, and the desktop app says it did not find the phone. A computer that is connected then keeps its connection.
- [ ] **Locked.** Lock the phone while connected. Expected: the desktop app says the phone is locked, and goes on after it is unlocked.
- [ ] **Mobile data and VPNs** ([platform facts](platform-facts.md), item 43). With Wi-Fi off and mobile data on, open QuitLock. Expected: the main screen says there is no local network. The same with a VPN on over mobile data.
- [ ] **A hotspot.** Turn on the phone's own hotspot and join the computer to it. Expected: it connects.
- [ ] **Forgetting.** With a computer connected, tap **Forget computers on Wi-Fi** in Settings, Extras. Expected: it is cut off at once, and says to set up Wi-Fi again over a cable.
- [ ] **Battery managers.** On One UI and other manufacturer builds, leave QuitLock with the desktop app connected and turn the screen off for a minute. Note whether the connection comes back when the phone is unlocked.

## Review fixes (added 2026-12-04)

Fixed in code and unit-tested where a unit test can reach; these need a phone.

- [ ] **The Leave screen at rest.** Open Leave or recover and leave it for a minute. Expected: it does not flicker or reload by itself; after Pair a new key or Request exit, it shows the new state once.
- [ ] **The tamper watch after it trips** (release build or tester mode, armed). During a debugging window, do something the watch catches (as in [The debugging window](#the-debugging-window-release-build-armed)), then open another window and catch it again. Expected: both trips are logged and each window closes; no second watch keeps running after a window closes.
- [ ] **An update across a process kill.** Send an update while USB debugging is allowed, then kill QuitLock (`adb shell am force-stop`, or reboot) before the window closes. Expected: when the window closes, or at the next start, the update installs, or the main screen shows why it did not; it is never silently lost.
- [ ] **A partner phone PIN reset refused without a key.** On a phone whose partner has a phone PIN or password and no key, send a reset of the partner's phone PIN signed by the owner alone. Expected: refused as not permitted; with one partner key, the partner's signature resets it.
- [ ] **The desktop app's error box** (Windows, in a virtual machine or over Remote Desktop with no OpenGL 2). Start `quitlock-gui`. Expected: a message box says the window could not open and points to the CLI.
- [ ] **Closing the desktop app while it works** (added 2026-12-15; Linux on X11 and on Wayland, and Windows). Start an update download from GitHub on the Phone page, and close the window with its close button. Expected: the window stays open and asks **Close QuitLock now?**; **Cancel** keeps it, **Close anyway** closes it. The same during setup's last step.
- [ ] **USB access from the desktop app** (added 2026-12-15; Linux). Remove `/etc/udev/rules.d/70-quitlock.rules` if present, run `sudo udevadm control --reload-rules`, and connect an armed phone with the desktop app. Expected: the Phone page says this computer does not let you use the phone over USB and shows the Allow USB access card with the rule. **Allow USB access…**, then the desktop's password window: the rule is written; after plugging the phone in again the app connects. Also: closing the password window says nothing was changed; on a desktop with no polkit agent (a bare window manager), the app says pkexec could not get permission instead of waiting. Record what happened in [platform facts](platform-facts.md), item 26.

## Partners (added 2026-12-16; release build or tester mode)

Several partners have not been tried at all, and one partner only with two key folders on one computer. Do each first with separate key folders on one computer, then with each partner on a computer of their own.

- [ ] **Add a partner is easy to find** (added 2026-12-16). Set up a phone with no partner. Expected: the main screen lists **Add a partner** (a person with a plus) once setup is finished; it opens People straight at the choice of in person or far away; in People the button is filled and first. Once a partner has joined, the main screen's row is gone and People says **Add another partner**, outlined. In the desktop app: **Add a partner** at the top of People's Partners card (and on the Phone page, and after setup) opens a guide with both ways; on a computer without the owner's key, **Be someone's partner** explains both and leads to Join.
- [ ] **Partner flows** (added 2026-12-17). With the desktop app, owner key on one computer and a partner key on another (or a second key, as in [Trying it yourself first](../guide/partner.md#trying-it-yourself-first)):
  - Join in person with **Also approve on the phone itself** ticked. Expected: the desktop app shows the key waiting on the phone, not the join form; the phone shows the waiting card on People as well as the main screen, with **Confirm the new partner**, which shows the fingerprint first. After confirming, the desktop app says the phone PIN or password went; `quitlock status` shows `partner: password` (or `pin`), and the phone's People says the partner's is set.
  - Propose a loosening change on the phone. Expected: it says how the partner approves (on this phone), OK opens the main screen, and **Approve as the partner** takes the partner key's PIN or password. Remove the partner's phone PIN and propose again: the waiting card says the partner approves on their computer.
  - On an armed phone without an owner phone PIN (remove it on People), open Settings, Protection and Leave. Expected: both say why, before anything is edited.
  - Approvals, **Open a change file…**: as the partner, a file the owner saved for partners offers **Approve with**; as the owner, the approved file offers **Send it to the phone** only once that phone is connected. Each signature is marked ✔ valid, or × for one that fails.
  - Set the phone up again with the same key (Set up, after the phone took the key). Expected: setup says the key's PIN or password is the phone's too, and People shows it on the phone.
- [ ] **Partner mode on one computer** (added 2026-12-16). With the phone plugged into the owner's computer, make a second key ([Trying it yourself first](../guide/partner.md#trying-it-yourself-first)). Expected: tapping **Add a partner**, then in person, on the phone makes **Join as the partner** appear in People within about 5 seconds, without reconnecting; joining with the second key shows the same fingerprint on the phone. Far away: an invite written and opened on the same computer shows, with the warning, and its reply opens as **Your partner's reply** for this phone.
- [ ] **One partner.** Invite a partner far away (invite file and reply) and join one in person; the phone asks for the partner's approval when the partner-ready window is open. Expected: the phone shows partner mode; a loosening change waits for the partner's approval on their computer, then the delay; a tightening change applies at once with the owner alone; the partner's phone PIN or password approves on the phone; requesting an exit waits for the partner and the delay.
- [ ] **Several partners and the rule.** Add a second and a third partner, then set the rule to `{delayed: 2, at_once: 3, tighten: 1}`. Expected: a loosening change with the owner and one partner keeps waiting; with two it waits out the delay; with all three it applies at once; one partner alone can tighten; a rule that asks less of the partners waits out the delay. Remove a partner: it waits, and the rule's numbers come down to the partners left ([The partners' rule](../protocol/verification.md#the-partners-rule)).
- [ ] **A partner's key lost.** With two partners, pair a new key for one of them. Expected: the phone keeps partner mode and the other partner can still approve.

## A group's own server (added 2026-12-24)

These need a QuitLock Circle server with a public address and a certificate, and two people. On emulators, all but the first and the last two were seen with a server on the same computer.

- [ ] **Join over the internet.** On a phone on mobile data, tap **Join a group**, type the address and a name. Expected: the phone and the leader's screen show the same code; once accepted, the phone asks about the new partner within about 15 seconds while the screen is open.
- [ ] **Approve from far away.** On the armed phone, request an exit. Expected: the website shows it within a few seconds; after the leader approves, opening QuitLock starts the countdown; the history says who approved. Cancel it.
- [ ] **The keyboard.** On the join form, type in both fields. Expected: the field in use stays above the keyboard, in portrait and landscape, with large text too.
- [ ] **A bad network.** With the phone in the group, turn on airplane mode, open **Your group** and tap **Sync now**. Expected: it says the server could not be reached and that protection does not depend on it; everything else stays usable. **Leave the group** works at once and says that the server could not be told.
- [ ] **While the phone sleeps.** Leave an armed phone in a group alone overnight. Expected: the website's "heard from" shows syncs through the night, if only every few hours; the battery use of QuitLock is about what it was before joining.
- [ ] **A server on the home network only** (Android 17). Try to join one by its local name or address. Expected: the phone says there was no usable answer. Record what Android does in [platform facts](platform-facts.md).

## Release rehearsal (before the first release)

- [x] **What only a release build shows, on the spare phone, with a throwaway key** (added 2026-12-15). Tester mode on the S20 FE already showed changes applying after their delay, removal and teardown, adb turned off at arming and the desktop program reconnecting over the USB accessory (owner, 2026-12-16). Still to see with a release build: make a throwaway keystore; build two unsigned release APKs (`scripts/build.sh apk --release --version-code 1`, then `2`) and sign both with it; build the CLI and the desktop app with its certificate hash (`QUITLOCK_RELEASE_CERT_SHA256`). Expected: setup accepts the release APK and refuses one signed otherwise; armed, the USB debugging switch cannot be turned on in Settings; `adb install -r` of version 2 during a debugging window is recorded as outside QuitLock's own update; an update to version 2 from the desktop app counts down and installs; safe mode while armed (note whether the DNS filter stays on). Record each result here and in [Tested devices](../guide/tested-devices.md), then delete the throwaway key. *Works (owner, 2026-12-24).*
