# Manual checks

What the emulators cannot show (`QUITLOCK_SPEC.md` section 14). Each item says how to check it and what should happen. When one is done, record the phone, its Android version and the result under the matching `docs/VERIFIED.md` item.

Use a phone you can wipe. Use a release build where the item says so; elsewhere a dev build will do (it can be removed instantly with **Remove now**). A release build that is armed can only be removed by an exit that waits out the delay, so set the delay tier to `short` (3 hours) in its config first.

## Setting up

- [ ] **Provisioning on real phones** (VERIFIED 11). Run `quitlock provision --check` on a phone with a Google account, a second user and, on a Samsung, Secure Folder. Expected: each is listed, accounts by type only, never by name. Then `quitlock provision` gets the phone to device owner. Note anything a manufacturer does differently, for Samsung, Xiaomi and OnePlus at least.
- [ ] **adb on Windows.** Run the Windows CLI against a phone through the Google USB driver, and the manufacturer's driver if there is one. Expected: `provision --check` and a session work.
- [ ] **The battery dialog on manufacturer builds.** Tap Arm. Expected: Android's dialog asking to let QuitLock run in the background. After Allow, the self-check is clean. Some manufacturers add their own battery managers; note whether QuitLock shows up in them and whether they can restrict it.

## USB accessory sessions (Linux computer, release build armed)

- [ ] **First connection** (VERIFIED 22). With the phone in file transfer mode, run `quitlock status`. Expected: Android asks which app to open for the QuitLock CLI. Choose QuitLock and Always. Tap Connect to PC. Expected: the status appears; adb stays off throughout (`adb devices` lists nothing); the log shows "Session opened" without USB debugging.
- [ ] **The other USB modes.** Repeat from charging only, and from photo transfer (PTP). Note whether the CLI finds the phone in each.
- [ ] **Later sessions.** Run `quitlock status` twice more, unplugging between them and not. Expected: no dialog after Always; each works.
- [ ] **Session order.** Run the command before tapping Connect to PC, and after. Both should work.
- [ ] **A large transfer.** `quitlock log pull` with a long history, and `quitlock update` with a release APK. Expected: no hang, no error.
- [ ] **Ending early.** Start `quitlock dash`, then tap Disconnect on the phone; then let a session reach its 5-minute limit; then pull the cable mid-session. Expected: each ends cleanly, and the next session works without unplugging (except after pulling the cable).
- [ ] **Killed CLI.** Press Ctrl-C during `quitlock dash`, then run `quitlock status` with the cable still in. Expected: it works (the stale data is skipped).
- [ ] **Connect with USB debugging** while the CLI is already waiting over the accessory. Expected: the session is served once, over either transport, and adb is off after it.
- [ ] **Without permission.** On a Linux account without the udev rule, expected: the CLI prints the rule. After installing it and replugging, it works.

## adb and sessions (release build)

- [ ] **adb switched by the device owner** (VERIFIED 13). Arm. Expected: the computer loses adb. Tap Connect to PC. Expected: adb comes back, with no developer-options step, and goes again when the session ends.
- [ ] **adb authorisation survives** (VERIFIED 14). After the first session, open a second one. Expected: no new "Allow USB debugging?" prompt on the phone.
- [ ] **Wireless debugging** (VERIFIED 16). If the phone offers it: try to turn it on during a session. Expected: the session ends, and wireless debugging is off afterwards.
- [ ] **Shell commands the emulators lack.** During a session, look at `adb shell cmd -l` for manufacturer services, and try any that look as if they could change networking, apps or policy. Expected: either refused, or the session ends. Add what is found to VERIFIED 16.

## Filtering

- [ ] **Chrome obeys its managed settings** (VERIFIED 2). With real Chrome, after arming: incognito is unavailable; a Google search shows SafeSearch locked on; Chrome's secure DNS setting is off and managed; a domain from `url_blocklist` is blocked; a domain from `url_allowlist` opens if the DNS provider allows it.
- [ ] **DNS fails closed.** On a network that blocks port 853 (DNS over TLS), or with a firewall rule doing so, expected: no names resolve, and nothing falls back to unfiltered DNS. Back on a normal network, browsing works again.
- [ ] **A VPN app** (VERIFIED 7). Install a VPN app before arming, then arm. Expected: it cannot connect.

## App rules

- [ ] **Installs from stores** (VERIFIED 5). After arming, install an app from the Play Store and one from F-Droid. Expected: both run. Install one from a browser download. Expected: suspended, and listed on the status screen. Also note what is recorded for F-Droid's privileged extension, if present.
- [ ] **A new browser** from the Play Store. Expected: suspended.
- [ ] **How late the periodic check runs** (VERIFIED 3). With QuitLock's process stopped (reboot, don't open it), install an app from a browser download and leave the phone idle. Note how long until it is suspended, with the battery exemption allowed.

## Secrets and screens

- [ ] **Argon2id timing** (VERIFIED 21). On a low-end phone, set a phone PIN. Expected: a few seconds at most.
- [ ] **Screen lock as the owner's approval** (VERIFIED 20). On API 36 or later, and with a pattern or a fingerprint: approve a draft with the phone's screen lock. Expected: success approves it; Back leaves it waiting.
- [ ] **An accessibility service's screenshot** (VERIFIED 18). With a test accessibility service using `takeScreenshot` (API 30 and later), capture the PIN screen. Expected: the keypad area is black.

## Changes over time (release build)

- [ ] **A delayed update.** With a release armed on the `short` tier, send `quitlock update` with a newer release APK. Expected: a 3-hour countdown, then the app updates itself without a prompt and restarts, still armed.
- [ ] **A countdown across a reboot and a clock change.** Start an exit, reboot partway, and try to change the time. Expected: the time is locked, and the countdown carries on from where it was.
- [ ] **The exit.** Let an exit finish. Expected: teardown, then Android's uninstall prompt; all settings back as `docs/UNINSTALL.md` says.
