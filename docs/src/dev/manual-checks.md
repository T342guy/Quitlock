---
title: "Manual checks"
---

What the emulators cannot show ([Testing](testing.md)). Each item says how to check it and what should happen. When one is done, record the phone, its Android version and the result under the matching item in [Platform facts](platform-facts.md).

Use a phone you can wipe. Where an item says "release build", a dev build in [tester mode](building.md#tester-mode) will do for most items: it behaves as a release, and **Remove now (dev build)** in Settings removes it at once if something goes wrong. It cannot test updates: a dev build cannot update itself. Elsewhere a dev build will do (it can be removed instantly with **Remove now**). A real release build that is armed can only be removed by an exit that waits out the delay, so set the delay tier to `short` (3 hours) in its config first.

- [ ] **Tester mode.** In a dev build, turn tester mode on in Settings, set up and arm. Expected: the main screen shows DEV · TESTER MODE; arming is refused without a finished setup; the arm dialog says USB debugging is kept off, and it is; Leave or recover offers no Remove now while armed. Turn tester mode off while armed: USB debugging can be turned on again; on again: it is turned off at once. The history shows each switch. **Remove now (dev build)** in Settings removes QuitLock at once, and the history (`quitlock log pull` before the uninstall) shows a dev removal.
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

- [ ] **First connection** ([platform facts](platform-facts.md), item 22). With the phone in file transfer mode, run `quitlock status`. Expected: Android asks which app to open for the QuitLock CLI. Choose QuitLock and Always. Expected: the status appears with nothing else tapped; adb stays off throughout (`adb devices` lists nothing).
- [ ] **The other USB modes.** Repeat from charging only, and from photo transfer (PTP). Note whether the CLI finds the phone in each.
- [ ] **Later connections.** Run `quitlock status` twice more, unplugging between them and not. Expected: no dialog after Always; each works.
- [ ] **A large transfer.** `quitlock log pull` with a long history, and `quitlock update` with a release APK. Expected: no hang, no error.
- [ ] **Killed CLI.** Press Ctrl-C during `quitlock dash`, then run `quitlock status` with the cable still in. Expected: it works (the stale data is skipped).
- [ ] **Without permission.** On a Linux account without the udev rule, expected: the CLI prints the rule. After installing it and replugging, it works.

## The debugging window (release build, armed)

- [ ] **adb switched by the device owner** ([platform facts](platform-facts.md), item 13). Arm. Expected: the computer loses adb; `quitlock status --transport adb` says to tap Allow USB debugging. Tap it. Expected: adb comes back, with no developer-options step; several commands work in a row; the screen counts down from 5:00; at 0:00 adb goes, and the history shows it opened and closed.
- [ ] **Developer options while armed** ([platform facts](platform-facts.md), item 13). With no window open, open Settings, Developer options, and try to turn on USB debugging and wireless debugging. Expected: the switches are blocked ("Blocked by your admin" or greyed out), or turn themselves off at once; adb stays off.
- [ ] **Turn off.** Allow USB debugging, then tap Turn off USB debugging, on the screen and in the notification. Expected: adb goes at once.
- [ ] **adb authorisation survives** ([platform facts](platform-facts.md), item 14). Open a second window. Expected: no new "Allow USB debugging?" prompt on the phone.
- [ ] **Wireless debugging** ([platform facts](platform-facts.md), item 16). If the phone offers it: try to turn it on during a window. Expected: the window closes, and wireless debugging is off afterwards.
- [ ] **A reinstall over adb is recorded** (added 2026-12-15). With a release build armed (version code 1), open a window and run `adb install -r` with a release APK of version code 2 signed with the same key. Note whether Android allows it. If it does, expected: the window ends as the app restarts, and the history shows "Replaced by version … outside QuitLock's own update", in red in the desktop app. An update sent with `quitlock update` shows "Updated to version …" instead. Record the result in [platform facts](platform-facts.md), item 16.
- [ ] **The window's alarm** (added 2026-12-15). Open a window, then run `adb shell dumpsys alarm | grep -A3 org.quitlock`. Expected: one alarm for `WindowAlarmReceiver`, about six minutes ahead. Look through `adb shell cmd alarm help` for anything that removes another app's alarm, and try it. Expected: none does; if one does, the window closes or the alarm is still listed. Tap Turn off: the alarm is gone. Record the result in [platform facts](platform-facts.md), item 16.
- [ ] **Shell commands the emulators lack.** During a window, look at `adb shell cmd -l` for manufacturer services, and try any that look as if they could change networking, apps or policy. Expected: either refused, or the window closes. Add what is found to [platform facts](platform-facts.md), item 16.

## The main screen

- [ ] **Each stage says one thing.** Not set up (app installed, not device owner), almost set up (device owner, before enrolment: stop `quitlock setup` after the device-owner step), not armed, armed. Expected: the main screen, Settings and Propose a change agree each time; no settings are shown before enrolment.

## Filtering

- [ ] **Chrome obeys its managed settings** ([platform facts](platform-facts.md), item 2). With real Chrome, after arming: incognito is unavailable; a Google search shows SafeSearch locked on; Chrome's secure DNS setting is off and managed; a domain from `url_blocklist` is blocked; a domain from `url_allowlist` opens if the DNS provider allows it.
- [x] **Chrome's adult-site filter** (`chrome.safe_sites`, [platform facts](platform-facts.md), item 2). It is on in a new config; on an older config, turn it on and push it (it applies at once). Expected: `chrome://policy` shows `SafeSitesFilterBehavior` = 1; a few adult sites that the DNS filter misses are refused by Chrome; ordinary sites still open. *Works in Chrome (Galaxy S20 FE, Android 13, dev build, 2026-12-14, owner's test). Vivaldi is still to check.*
- [ ] **DNS fails closed.** On a network that blocks port 853 (DNS over TLS), or with a firewall rule doing so, expected: no names resolve, and nothing falls back to unfiltered DNS. Back on a normal network, browsing works again.
- [ ] **Safe mode while armed.** QuitLock does not block safe mode ([Decisions](decisions.md#not-blocking-safe-mode-or-a-factory-reset-2026-12-15)). Arm, then restart into safe mode (long-press Power off in the power menu, or the phone's own key combination). Expected, and to record either way: Private DNS stays on the filter host and locked; apps QuitLock suspended stay suspended; Chrome still has incognito off and SafeSearch on. After a normal restart, the self-check is clean.
- [ ] **A VPN app** ([platform facts](platform-facts.md), item 7). Install a VPN app before arming, then arm. Expected: it cannot connect.
- [ ] **No proxy in browsers** (added 2026-12-15). Armed, open `chrome://policy` and `vivaldi://policy`: `ProxyMode` is listed as `direct`. During a debugging window, `adb shell settings put global http_proxy 127.0.0.1:9`, then load a page in each browser. Expected: it loads (the browser ignores the proxy), and once the window closes the self-check reports the stored proxy. Clean up with `adb shell settings delete global http_proxy` in another window. Record it in [Platform facts](platform-facts.md), item 2.

## App rules

- [ ] **Installs from stores** ([platform facts](platform-facts.md), item 5). After arming, install an app from the Play Store and one from F-Droid. Expected: both run. Install one from a browser download. Expected: suspended, and listed on the status screen. Also note what is recorded for F-Droid's privileged extension, if present.
- [ ] **A new browser** from the Play Store that is not supported (Firefox, Opera GX). Expected: suspended, and the status screen says why.
- [ ] **A browser that came with the phone** (issue #15). On a Samsung phone, arm with Samsung Internet installed and enabled. Expected: Samsung Internet is suspended, links open in Chrome, and nothing the phone needs is suspended with it (note any other app suspended as a browser). Add it to `browser_allowlist`: after the delay it runs. Also update an already-armed phone from a build before this change. Expected: Samsung Internet is suspended at the first check.
- [ ] **Candidate browsers** ([Browsers](../guide/browsers.md), "Testing a browser"). With a dev build, for each of Edge, Brave and Chrome Beta (Vivaldi done 2026-12-05): install it after arming, check each column, and record the results in the table. Then, with a release build: the browser is suspended until it is marked verified.
- [ ] **What the phone needs is kept** (milestone 14). With a password screen lock, blocklist the keyboard in use, the home screen, the dialer and `com.android.settings`, then push the config. Expected: none of them is suspended, the status screen names them as kept, and after a reboot the password can be typed. Note which packages the maker uses for each.
- [ ] **How late the periodic check runs** ([platform facts](platform-facts.md), item 3). With QuitLock's process stopped (reboot, don't open it), install an app from a browser download and leave the phone idle. Note how long until it is suspended, with the battery exemption allowed.
- [ ] **Suspended apps on the computer** (added 2026-12-15). Armed, with a sideloaded app and an unsupported browser suspended, run `quitlock status` and open the desktop app's Phone page. Expected: both listed with their reasons, as on the phone's Checks and apps screen. **Allow…** next to the browser opens Settings with it under Allowed browsers; sending it starts a delayed change, and once it applies the browser runs.

## Secrets and screens

- [ ] **Argon2id timing** ([platform facts](platform-facts.md), item 21). On a low-end phone, check a phone PIN (approve a draft). Expected: a few seconds at most.
- [ ] **The phone PIN or password comes from the key** (added 2026-12-14). Set up a phone with the desktop app and a new key. Expected: setup says the key's PIN or password is the phone's too; People on the phone shows it set; approving a draft on the phone takes the key's PIN or password and refuses another. On the phone, People offers no way to set one, only to remove it, and its button explains how to send one. Then in the desktop app, People, **Send the owner's…**: the phone says it changed. With a partner joined in person, **Send the partner's…** on their computer: the partner can approve on the phone. Repeat setup with `quitlock setup` and with `quitlock phone-secret send`.
- [ ] **An accessibility service's screenshot** ([platform facts](platform-facts.md), item 18). With a test accessibility service using `takeScreenshot` (API 30 and later), capture the PIN screen. Expected: the keypad area is black.

## Changes over time (release build)

- [ ] **A delayed update.** With a release armed on the `short` tier, send `quitlock update` with a newer release APK. Expected: a 3-hour countdown, then the app updates itself without a prompt and restarts, still armed.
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
- [ ] **Proposing while a change counts down** (armed). Start a loosening change, then Settings, Propose a change. Expected: a note at the top says loosening is refused until it ends; a loosening edit cannot be sent; a tightening one can, and applies at once.
- [ ] **Rotation mid-flow.** Start arming with the owner phone PIN and rotate the phone on the confirmation screen. Expected: arming still goes ahead after confirming.
- [ ] **Propose a tightening change on the phone.** With an owner phone PIN, Settings, Propose a change: add an app to the blocklist, review, Approve and send. Expected: it applies at once; the history shows it.
- [ ] **Propose a loosening change on the phone** (armed, solo). Turn SafeSearch off. Expected: the review says it waits the delay; after approving, the countdown appears on the main screen and Cancel drops it. In partner mode it waits for the partner instead.
- [ ] **Allow a suspended app.** Install an app from a browser download while armed. Expected: it is listed with an Allow button that opens the editor with the app added to the allowlist.
- [ ] **Save the history.** Settings, Save the history, to Downloads. Copy it to the computer and run `quitlock log verify <file>`. Expected: the chain is unbroken.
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
- [ ] **Save the app log.** Settings, Save a copy, **Save the app log**, into Downloads. Expected: "Saved."; the file starts with `Tracemark dump`, then the crash dumps on the phone; nothing in it names a site, and the only apps it names are ones QuitLock checked or suspended.
- [ ] **Before the first unlock.** Reboot and leave the phone locked for a minute, then unlock. Expected: QuitLock ran at boot as before (the self-check in the history); no crash record from logging.
- [ ] **Live logs over Wi-Fi** (dev build, armed). Start `tracemark-server --host 0.0.0.0 --token t` on a computer on the same network, enter its address and token under Developer tools, Live logs, and Start. Expected: records appear on the computer within a few seconds, with Private DNS set to the filtering resolver; Status counts batches sent. Stop: records stop. Restart the app with the stream on: it resumes.
- [ ] **Live logs over USB** (dev build). `adb reverse tcp:4318 tcp:4318`, then `http://127.0.0.1:4318`. Expected: as above.

## Moving to a new phone (added 2026-12-15)

- [ ] **No transfer of QuitLock's state** ([platform facts](platform-facts.md), item 25). With a dev build armed on one phone, set up a second phone (wiped) with the maker's transfer tool (Google's "Copy apps & data", Samsung Smart Switch) from the first. Expected: QuitLock is not on the new phone, or opens as if new: not armed, no keys, no history.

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

- [ ] **One partner.** Invite a partner far away (invite file and reply) and join one in person; the phone asks for the partner's approval when the partner-ready window is open. Expected: the phone shows partner mode; a loosening change waits for the partner's approval on their computer, then the delay; a tightening change applies at once with the owner alone; the partner's phone PIN or password approves on the phone; requesting an exit waits for the partner and the delay.
- [ ] **Several partners and the rule.** Add a second and a third partner, then set the rule to `{delayed: 2, at_once: 3, tighten: 1}`. Expected: a loosening change with the owner and one partner keeps waiting; with two it waits out the delay; with all three it applies at once; one partner alone can tighten; a rule that asks less of the partners waits out the delay. Remove a partner: it waits, and the rule's numbers come down to the partners left ([The partners' rule](../protocol/verification.md#the-partners-rule)).
- [ ] **A partner's key lost.** With two partners, pair a new key for one of them. Expected: the phone keeps partner mode and the other partner can still approve.

## Release rehearsal (before 1.0.0)

- [ ] **What only a release build shows, on the spare phone, with a throwaway key** (added 2026-12-15). Tester mode on the S20 FE already showed changes applying after their delay, removal and teardown, adb turned off at arming and the desktop program reconnecting over the USB accessory (owner, 2026-12-16). Still to see with a release build: make a throwaway keystore; build two unsigned release APKs (`scripts/build.sh apk --release --version-code 1`, then `2`) and sign both with it; build the CLI and the desktop app with its certificate hash (`QUITLOCK_RELEASE_CERT_SHA256`). Expected: setup accepts the release APK and refuses one signed otherwise; armed, the USB debugging switch cannot be turned on in Settings; `adb install -r` of version 2 during a debugging window is recorded as outside QuitLock's own update; an update to version 2 from the desktop app counts down and installs; safe mode while armed (note whether the DNS filter stays on). Record each result here and in [Tested devices](../guide/tested-devices.md), then delete the throwaway key.
