---
title: "When something goes badly wrong"
description: What to do if QuitLock fails badly. What keeps working, what to save first, the ways out in order, and a factory reset as the last resort.
---

> [!TIP]
> **In short:** a failure cannot trap you. Protection stays on, and a way out always remains. First save what you can: QuitLock's history and app log, a copy of your key, and your own files. Then work through the ways out in order: QuitLock recovery on the phone, a new key, an exit. A factory reset is the last resort. It removes QuitLock, but it erases the phone.

This page is for when the fixes in [Troubleshooting](troubleshooting.md) have not helped: the app keeps closing, the computer cannot reach the phone at all, your key is gone, or the phone has no internet. Read it in order, and leave the factory reset for last.

## What keeps working

- **Protection stays on.** Android itself keeps the settings QuitLock locked, whatever happens to the app, and only QuitLock can lift them ([When the app fails](../design/enforcement.md#when-the-app-fails)). A crash does not unlock the phone.
- **A way out always remains:** the recovery screen on the phone, a new key, an exit sent as a file, and, last of all, a factory reset. QuitLock is built so that no fault can take them all away ([Invariants](../design/invariants.md)).
- **A countdown keeps counting** through restarts, and **Cancel this change** still stops it.
- **Your key is not on the phone.** It is on your computer, and its 24-word recovery phrase can rebuild it on any computer ([Keys, PINs and passwords](keys.md)).

## Save what you can, first

Before you try anything that changes the phone, save what you would miss. Some of it is gone after a factory reset, and some of it helps whoever looks into what went wrong.

**From QuitLock on the phone:** in Settings, **Save a copy** saves:

- the **history** of changes to QuitLock;
- a **status report** in plain text, for someone helping you;
- the **app log**, which says what QuitLock did and where it went wrong. It says which phone and Android version you have and names the apps QuitLock checked or suspended, and holds nothing about what you browse or how you use your apps.

If the main screen will not open, the recovery screen lists what went wrong under **Recent problems**. Note them down for your report.

**From the computer, in the desktop app:**

- **Your key:** **People**, then **Save a copy…** beside your key, onto a USB stick or another computer. The copy stays locked by its PIN or password.
- **Your recovery phrase:** check that you still have the 24 words, on paper or in a password manager. **People**, then **Recovery phrase…**, shows them again after the key's PIN or password.
- **Your settings:** **Settings**, then **Save as file…**, keeps them as a file you can open again later.
- **The history,** if the phone cannot save it: **History**, then **Save a copy…**, with the phone connected.

**Your own things on the phone:** photos, files, messages, and anything else you would miss. Copy them to your computer.

> [!IMPORTANT]
> **Android's own backup is probably off while QuitLock is the device owner.** Android turns its backup service off by default on any phone with a device owner, and QuitLock does not turn it back on ([Platform facts](../dev/platform-facts.md), item 31; not yet checked on a phone). So do not count on a cloud backup made after setup. Copy what matters to your computer, or keep it in apps that sync it to an account of their own. The best time for a full backup is before setup ([Getting started](getting-started.md#before-you-begin)).

## Find what went wrong

### The app keeps closing, or will not open

If QuitLock's main screen fails to open, or has crashed twice in 10 minutes, QuitLock opens **QuitLock recovery** instead. Long-pressing QuitLock's icon and tapping **Recovery** opens it too. It shows the state and the phone's device ID, and has the ways out on a plain screen of its own:

- **Import a bundle from a file**, for a change, an exit or a new key that a computer wrote as a file ([below](#the-computer-cannot-reach-the-phone-at-all));
- **Pair a new key**;
- **Remove now**, when QuitLock is not armed;
- **Open Leave or recover**, where you can request an exit with your phone PIN or password;
- **Try the main screen again**.

It lifts no protection by itself: nothing on it skips the delay. Restart the phone and try the main screen again. If it still fails, [report it](#reporting-it) with what **Recent problems** lists. A fix comes as an update.

### The computer cannot reach the phone at all

Go through [Troubleshooting](troubleshooting.md) first. If the phone still cannot be reached:

- **Try another computer.** Install the desktop app there, then bring your key: **People**, then **Import a key file…** with the copy you saved, or **Restore from a recovery phrase**.
- **Leave from the phone itself.** Under **Leave or recover**, **Request exit** takes your phone PIN or password, with no computer needed. It waits out the delay as usual, and in partner mode your partners approve it too.
- **Send it as a file.** A change, an exit, an update or a new key can be written on the computer as a file, with the device ID the phone shows under **Leave or recover** (and on the recovery screen). Copy the file to the phone, and open it with **Import bundle from file** on the main screen, or **Import a bundle from a file** on the recovery screen. For now only the command line writes these files ([From the command line](#from-the-command-line)).

### Your computer or your key is lost

- **With the recovery phrase:** rebuild the key on any computer. In the desktop app, **People**, then **Restore from a recovery phrase**. Nothing on the phone needs to change.
- **Without it:** on the phone, under **Leave or recover**, tap **Pair a new key**. Then plug the phone into a computer, open the desktop app's **Set up** page and choose **Make a new key**. In solo mode the new key is paired at once. With a partner, this one step waits at least 72 hours (your delay, if that is longer). Protection stays on throughout ([Lost key](keys.md#lost-key)).

### You forgot your PIN or password

Your key's PIN or password and your phone PIN or password are the same, so both are forgotten. Rebuild the key from its recovery phrase under a new one, then send that to the phone ([Forgotten phone PIN or password](keys.md#forgotten-phone-pin-or-password)). Wrong tries on the phone never wipe it: after five, each try waits longer, up to an hour.

### The phone has no internet

An armed phone looks up web addresses only through its DNS filter, and if the filter cannot be reached, it has no internet rather than unfiltered internet.

- **On some networks** that block the kind of DNS QuitLock uses (DNS over TLS), the phone has no internet there. Try another network, such as mobile data.
- **If the DNS provider is down, or has closed,** the phone switches to the fallback filter, when it has one (the recommended settings do); give it about 15 minutes, or open QuitLock. With both down, or no fallback, the phone has no internet anywhere. Moving to another DNS filter, in the desktop app's **Settings**, is a loosening change: it waits out the delay, and in partner mode needs your partners ([Known limits](limits.md)).

### Something you need right now is blocked

QuitLock does not block calls, text messages or any app you allowed. A suspended app can be allowed, from the phone or the desktop app, but like every loosening change it waits out the delay ([Apps that were suspended](everyday.md#apps-that-were-suspended)). That is on purpose. The only faster way is a factory reset, which erases the phone ([Known limits](limits.md)).

### Your partner cannot be reached

With more than one partner, another can approve, or approve removing the one who cannot be reached ([Partners](partner.md#removing-a-partner)). With only one, **Pair a new key** replaces every key on the phone with a new one of yours. That one step waits at least 72 hours (your delay, if that is longer) ([Lost key](keys.md#lost-key)).

### QuitLock does not finish removing itself

If removal was interrupted, for example because the phone switched off, QuitLock finishes it on its own: when the phone starts, at its next check (within about 15 minutes), or when you open it. You can also tap **Remove now**: every step is safe to repeat. If Android's uninstall prompt was dismissed, uninstall QuitLock from Settings like any app ([What removal undoes](leaving.md#what-removal-undoes-and-what-it-leaves)).

## A factory reset, the last resort

A factory reset erases the phone, and QuitLock goes with everything else. It works whether you start it from Settings or from **recovery mode**, with the phone's buttons. QuitLock does not try to stop it. Use it only when nothing above has worked.

### Before you reset

1. **Save everything** listed under [Save what you can, first](#save-what-you-can-first). Whatever is not saved is gone.
2. **Know the password of the Google account** that is on the phone, and have a way through its two-step verification. After a reset, Android may ask for that account before it lets you use the phone again (factory reset protection). Some phone makers' own accounts work the same way.
3. **Note the details for a report,** if you mean to send one: the phone's maker and model, its Android version, and QuitLock's version (in QuitLock, **Settings**, then **About**).
4. **Charge the phone.**

### Resetting

- **From Settings:** search the phone's Settings for "reset", and choose the factory reset, often called "Erase all data". The names differ between phone makers.
- **From recovery mode,** if Settings cannot be reached: with the phone off, a combination of its buttons starts recovery mode, where a menu offers to wipe the data. The buttons differ by maker and model; the maker's support pages say which.

### After the reset

The phone starts as new, without QuitLock. Sign in, and bring back what you saved.

To use QuitLock again, set the phone up as [Getting started](getting-started.md) describes. Your key still works: at Step 2, choose **Use a key on this computer**. Settings you saved open in the desktop app's **Settings**, with **Open file…**.

## Reporting it

A report helps fix the problem for the next person. Open an issue on [GitHub](https://github.com/T342guy/Quitlock/issues/new/choose), with the **Phone app bug** or **Desktop app bug** form. Attach the app log and the status report, and add what the recovery screen listed under **Recent problems**. Leave out account names and anything you would rather keep private.

A way to disarm or remove an armed QuitLock early is a security problem: report it privately, as the [security policy](https://github.com/T342guy/Quitlock/security/policy) says, never in a public issue.

## From the command line

- **Look:** `quitlock status` shows the state, any countdown and the self-check.
- **Save:** `quitlock log pull --out history.log` keeps the history, `quitlock config pull quitlock.toml` the settings, and `quitlock key export <name> <file>` a copy of the key file.
- **No connection:** `exit request`, `config push`, `update` and `enrol` take `--to-file <file> --device-id <ID>`, and write the signed file without connecting. Copy it to the phone and import it there.
- **A new key from a file,** after **Pair a new key** on the phone: `quitlock key new <name>`, then `quitlock enrol --to-file pair.qlb --device-id <ID> --config <your settings file>`. Give the settings the phone already has, or stricter ones: an armed phone refuses a new key that comes with looser settings.
- **Crash dumps** and the logs a developer reads: [Debugging](../dev/debugging.md#dumps).
