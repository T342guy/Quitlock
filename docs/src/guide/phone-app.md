# The phone app

## The main screen

From the top:

- **Status:** Not set up, Not armed or Armed; the mode, delay and DNS filter; the self-check result. If the self-check says QuitLock is under battery optimization, tap that line to fix it.
- **Counting down:** a loosening change waiting out the delay, with the time left and **Cancel this change**, which drops it at once and needs nothing.
- **Waiting for approval:** a change that still needs someone, with what it changes, who has approved and who still needs to, Approve buttons and Cancel.
- **Computer:** Connect to PC (and, when armed, Connect with USB debugging) with the session timer; Import bundle from file.
- **People:** owner and partner, their key fingerprints and phone PINs; Add a partner.
- **Keys:** how to leave, Request exit, and Pair a new key.
- **Suspended apps,** each with why, and Allow where a config change can allow it.
- **Recent changes,** from the event log. `quitlock log pull` shows all of it.
- **Arm** (when not armed) and **Remove now** (when not armed, and in dev builds).

The ⚙ button opens Settings.

## Settings

- **Appearance:** the theme (follow the system, light or dark), how many history entries the main screen shows, and a 24-hour clock for them.
- **Computer:** keep the screen on during a session (while QuitLock is showing), and the session notification's system settings.
- **Protection in force:** every setting of the config, in plain words, and **Propose a change**.
- **About:** version and build, package, device ID, key fingerprints, licence.
- **Save a copy:** save the history as a file (`quitlock log verify <file>` checks it on a computer), or a plain-text status report for someone helping you. Android's own save dialog asks where; QuitLock needs no storage permission.

None of these can loosen protection.

## Changing a setting on the phone

**Propose a change** edits a copy of the config in force: the delay, the DNS filter, which apps may run, SafeSearch and incognito, and every list. The review at the bottom lists each change and what will happen: a change that only tightens applies at once; anything else waits out the delay, and in partner mode needs your partner first. **Approve and send** asks for your phone PIN, password or screen lock. This is exactly like `quitlock config push --draft` approved on the phone.

## Dev builds

A dev build says so at the top, can be removed instantly even when armed, and has **Developer tools** in Settings: the app's inner state, the event log with its chain checked, and buttons to finish or shorten a countdown and to run checks. None of it exists in a release build. A dev build is not for real use.
