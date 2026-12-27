---
title: "The desktop app"
description: "The desktop app's pages: connect to the phone, see its state, change its settings, approve changes, manage keys and set up a new phone."
---

> [!TIP]
> **In short:** plug the phone in, unlock it and press **Connect to phone**. The **Phone** page shows its state, **Settings** changes it, **Approvals** and **People** are for partners and keys, and **Set up** prepares a new phone.

The desktop app, `quitlock-gui`, does in a window what would otherwise need the CLI: connect to the phone, see its state, change its settings, approve changes and set a phone up. It is built on the same library as the CLI, so it signs and sends exactly what the CLI would, and the phone checks it the same way.

![The Settings page of the desktop app](../images/desktop-settings.png)

## Starting it

- **Windows:** download `quitlock-gui-<version>-windows-x86_64.exe` and run it.
- **Linux:** download `quitlock-gui-<version>-linux-x86_64`, `chmod +x` it and run it from your desktop. It needs a desktop session (X11 or Wayland) with OpenGL, which every desktop has. The USB accessory needs a udev rule; the app offers to write it when a connection needs it ([USB access on Linux](#usb-access-on-linux)).

Both use the same keys as the CLI (`%APPDATA%\quitlock\keys` on Windows, `~/.config/quitlock/keys` on Linux, or `QUITLOCK_KEY_DIR`). Setting a phone up needs adb, found on your path, as for the CLI. `quitlock-gui --page settings` opens on a given page: `phone`, `settings`, `approvals`, `people`, `history` or `setup`.

## Connecting

Plug the phone in, unlock it and press **Connect to phone**. While it connects, the top of the window says what it is waiting for, such as unlocking the phone or choosing QuitLock in Android's accessory prompt. If the phone cannot be reached, it says why (adb not allowed yet, no phone found) and tries again every few seconds by itself; **Try again now** tries at once. After 2 minutes without reaching the phone it stops looking and says why; **Connect to phone** starts again. On Linux, while the only problem is USB access ([USB access on Linux](#usb-access-on-linux)), it keeps looking, so plugging the phone in again after allowing access connects by itself.

Once connected it reads the phone every 5 seconds, and reconnects by itself if the cable comes out. **Disconnect** stops it and lets go of the phone, so a `quitlock` command can use it; only one program at a time can talk to the phone. An armed phone on a computer without the USB accessory (Windows) needs **Allow USB debugging (5 min)**, tapped in QuitLock on the phone, as for the CLI.

### Without a cable

The desktop app can also reach the phone over Wi-Fi, when both are on the same network. It is off until you turn it on, and every computer is set up for it once, over a cable:

1. **Turn it on, on the phone:** in QuitLock, **Settings**, **Extras**, **Connect over Wi-Fi**. It is on at once. When you set up a new phone, you can tick **Also connect over Wi-Fi** on the **Settings** step instead, and setup then does step 2 as well.
2. **Set this computer up.** With the phone plugged in, press **Set up this computer…** on the Phone page's **Wi-Fi** card, and enter your key's PIN or password. A partner can do the same on their computer, with their key.
3. **Unplug the phone and open QuitLock on it.** The desktop app finds it and connects by itself.

The phone answers only while QuitLock is open on it, and for 3 minutes after you leave it. On Android 17 and later, it first asks whether QuitLock may use the local network: allow it, or Wi-Fi does not work. Everything works as with a cable, and every change still needs your key. It is meant for an armed phone on Windows too, where a cable needs USB debugging.

> [!NOTE]
> This is new, and has been tried only with an emulator: not yet with a real phone, or on Windows. If it does not work for you, use the cable, and please [tell us](../advisories/compatibility-reports.md).

**If it does not find the phone,** check that both are on the same network. Guest networks often keep devices apart. Then press **Not found on Wi-Fi? Type the phone's address** and type the address that QuitLock shows on the phone, under **Computer**.

**To stop,** press **Forget on this computer** on the card. If you no longer have the computer, use **Forget computers on Wi-Fi** on the phone, under the switch: it shuts out every computer, at once. Turning the switch off stops all of them too, until it is on again. A computer stays set up for a year. In the last month of it, anything that asks for your key's PIN or password on that computer renews it for another.

## Phone

The phone's state (not set up, almost set up, not armed, armed) in large type, with what it means, and its mode, delay and DNS filter (the fallback filter instead, while the phone uses it). Only armed is in colour. Dev builds are marked as not for real use. Below that:

- **A countdown,** when a change waits out the delay: what it is, and the time left, inside a ring that shows how much of the wait has passed. To stop it, tap **Cancel this change** on the phone. The desktop app cannot cancel, by design: cancelling needs nothing but the phone.
- **A change waiting for approval,** with an approval bar: a circle for the owner and for each partner, filled with a check once that person has approved, and how many approvals the change needs in all, such as "2 of 3 approvals". A screen reader reads it as one sentence. **Review it** opens Approvals.
- **The self-check**, on an armed phone.
- **Suspended apps,** on an armed phone: each app QuitLock keeps from running, and why. **Choose apps…** lists all the apps on the phone, to block or allow by name ([Choosing apps](#choosing-apps)). **Allow…** opens Settings with the app added to **Allowed apps** (a browser to **Allowed browsers**), for you to review and send; it is a loosening change, so it waits out the delay. A blocklisted app has no Allow here: choose it under **Allow** in **Choose apps…**, or take it off **Blocked apps** in Settings.
- **People:** the owner keys and every partner key, marked when one of them is on this computer, which kind of phone lock each person has, and the partners' rule in words. With no partner yet and your key on this computer, **Add a partner…** opens the guide in People.
- **QuitLock app:** the version on the phone. **Update from GitHub…** downloads the latest release and checks it against the release's checksums; **Update from a file…** takes an APK you have. Before anything is signed, the app checks what the phone would check: the same app, the release build's signature, and a version that is not older. It shows both versions and asks first. Sending the version the phone already has is allowed, but says so. The update installs at once, with your approval alone. A phone still on version 1.0.0-rc1 makes it wait out the delay while armed, and it can be cancelled on the phone until then; in partner mode the partners approve it too. A dev build cannot update itself.
- **Leave QuitLock:** **Request exit…** signs an exit with your key; **Request exit, to approve on the phone…** sends it unsigned, to approve with your phone PIN or password. Either asks first. On an armed phone the exit waits out the delay and can be cancelled on the phone until then; in partner mode the partners approve it too, as many as the rule says ([Leaving](leaving.md)).

## Settings

The phone's settings, much as on the phone, under **Settings**, **Protection**: the delay, the DNS filter (with **Check**, which tries it from this computer), the fallback DNS filter (optional, from another provider, with its own **Check**), which apps may be installed, SafeSearch, incognito, Chrome's filter of adult sites, and the six lists. Entries are checked as you type them. **Choose apps…** fills the lists of apps by name ([Choosing apps](#choosing-apps)). **Block a service** adds the app and the web sites of X, Bluesky, Reddit, Tumblr or Pixiv to the blocked lists in one step ([Everyday use](everyday.md#blocking-a-service)).

The **Review** panel compares your edits with the phone's settings as you go: each change marked as tightening or loosening, and what will happen when you send it (applies at once, waits out the delay, needs partners' approval). It also warns about a blocklisted app the phone needs, and says when the phone would refuse the change, for example while another change waits for approval, or a loosening change while a countdown runs.

- **Sign and send** asks for your key's PIN or password, then signs and sends the new settings. When they apply at once, the app reads them back from the phone and says so. A change to the DNS filter is checked first, since a filter that does not answer leaves an armed phone without internet; you can send it anyway. A phone on 1.0.0-rc1 or rc2 does not know a fallback filter: the review says it is left out, until the phone's app is updated.
- **Send to approve on the phone** sends it unsigned, when you have a phone lock set: approve it on the phone with your phone PIN or password.
- When the change needs partners who are far away, the app offers to save a copy for them to approve ([Partners](partner.md)).
- **Open file…** and **Save as file…** read and write the same `quitlock.toml` files as the CLI. With no phone connected, **Start from the recommended settings** makes one to edit and save.
- **Start again** drops your edits.
- **Also connect over Wi-Fi,** under **Connecting**, is only for a phone on 1.0.0-rc5, where it is a setting like the others: turning it on waits out the delay on an armed phone. A newer phone has a switch of its own ([Without a cable](#without-a-cable)).

### Choosing apps

![Choose apps in the desktop app, with one app to allow and one to block](../images/desktop-apps.png)

**Choose apps…**, on the Phone page and in Settings while a phone is connected, lists the apps on the phone by name, with their icons and a search field. It works like **Choose apps…** [on the phone](phone-app.md#choosing-apps):

- **Block** has the apps that run now, and **Allow** has those QuitLock keeps from running, each with why.
- **Your choices** shows what you ticked, and whether each one tightens or loosens. The **×** beside one takes it back. Below it is when they would apply: at once if they only tighten, after the delay if any of them loosens.
- **Add to review** puts your choices into the settings being edited. Nothing changes on the phone until you send them from the **Review** panel, which shows each app's package ID.

Under each name is where the app came from. An app picks its own name, so when two have the same one, their package IDs are shown as well. Apps the phone needs are not offered for blocking.

The desktop app asks the phone for this list when you open the window, and forgets it when you close it. Neither keeps it or writes it to a log.

> [!NOTE]
> A phone on 1.0.0-rc4 or earlier cannot list its apps. The window then has the apps this computer knows of: the services from **Block a service**, the suspended apps and those on your lists. To choose another, type its package ID there. [Updating QuitLock](everyday.md#updating-the-app) brings the full list.

## Approvals

**Waiting on the phone** shows the change waiting for approval, with the same approval bar, described in full. If a partner key is on this computer, **Approve as a partner, with '*name*'** asks for its PIN or password and approves it. Otherwise the page says how partners can approve; the owner approves on the phone with their phone PIN or password. Nothing changes until it is approved, and it can be dropped on the phone.

**A change in a file**, **Open a change file…**, opens a `.qlb` file and shows what it does, each signature on it, and what can be done with it here:

- **Approve with '*name*'**, for a key on this computer that has not signed it yet: for a partner far away, a change the owner sent. It asks for the key's PIN or password and saves the approved file to send back. The CLI's `quitlock partner sign` does the same.
- **Send it to the phone**, when the phone it was made for is connected: for the owner, a change your partner approved and sent back. The CLI's `quitlock send` does the same.

It says why when it cannot do one of these: the file carries no signature yet, has expired, was made for another phone, or carries an app update whose APK is not the one signed.

## People

- **Keys on this computer:** each key, its fingerprint and whether it is an owner or partner key on the connected phone. **Make a key** and **Restore from a recovery phrase** work as in setup. **Recovery phrase…** shows a key's 24 words again, after its PIN or password. **Save a copy…** writes the key's encrypted file, still locked by its PIN or password, as a backup or for another computer; **Import a key file…** reads one. Each key has its own PIN or password: one key's never opens another.
- **Partners:** up to ten, each with a key of their own.
  - **Add a partner** (or **Add another partner**), at the top of the card when your owner key is on this computer, opens a short guide. It asks whether your partner is with you, then shows the steps for that way: in person, or far away with **Write an invite…** and **Open their reply…**. **Open my partner's reply…** beside it opens a reply without the guide.
  - **Be someone's partner**, on a computer without the owner's key, does the same for whoever is helping: in person, or far away with **Open their invite…**.
  - With the owner's key on this computer too, **Join as the partner** and **Join from an invite…** still work, with a warning. That is for trying partner mode with a second key ([Trying it yourself first](partner.md#trying-it-yourself-first)), or a computer two people share.
  - *Joining in person:* when the owner has tapped **Add a partner** (or **Add another partner**), then **With your partner's computer, in person**, on the phone, plug it into the partner's computer and connect. **Join as the partner** uses a key on that computer, or makes one, and sends it. Check that the phone shows the same fingerprint; the owner confirms there. For a first partner, **Also approve on the phone itself**, ticked unless you untick it, sends the key's PIN or password as the partner's phone PIN or password once the owner has confirmed; keep the phone connected until the app says so. Until then the card shows the key waiting on the phone instead of the join form.
  - *Far away:* the owner, connected, presses **Write an invite…** and sends the file. The partner, with no phone needed, presses **Join from an invite…**, chooses or makes a key and saves a reply to send back. The owner opens it with **Open my partner's reply…**, ticks that the partner read out the same fingerprint, and presses **Enrol them as the partner**.
  - Another partner joins the same way, approved by the partners already there as the rule says, and waits out the delay.
  - **Remove…** beside each partner key, for the owner. It needs partners' approval, as the rule says, and waits out the delay on an armed phone. A partner with only a phone PIN or password has **Remove the partner…** instead.
  - **What your partners decide:** the rule in words. **Change this…** edits it: how many partners a loosening change needs, how many make one apply at once, and how many may tighten without the owner. **Send the new rule…** sends it; a weaker rule waits out the delay.
- **Owner keys:** add another of your keys as an owner key (a backup on another computer), or remove one. On an armed phone both wait out the delay.
- **Phone PIN or password:** each person's is the PIN or password of their key; setting up the phone sends the owner's, and joining in person can send the partner's. The card says whether each one is on the phone. **Send the owner's…** sends it again, for example after rebuilding your key under a new one; a partner, with the phone plugged into their computer, presses **Send the partner's…**.

## History

The phone's history of changes, newest first, and whether its hash chain is intact. Choose an entry to see its details. **Save a copy…** writes the file `quitlock log verify` checks.

## Set up

![The first step of setting up a phone](../images/desktop-setup.png)

The same five steps as `quitlock setup` ([Setting up a phone](setup.md)):

1. **Your key:** one on this computer, a new one, or one restored from its recovery phrase. A new key shows its 24-word recovery phrase; write it down, then type three of the words to check your copy.
2. **The phone:** how to turn on USB debugging, then **Look for the phone**. It lists what stops setup. Other users and profiles can be removed from here, after a confirmation; for accounts, it opens the accounts screen on the phone for you to remove them. **Look again** when you have.
3. **The app:** the release of the desktop app's own version from GitHub (the latest, with a warning, if there is none), checked against its `SHA256SUMS`, or an APK file. A phone where QuitLock is already the device owner keeps its app.
4. **Settings:** the recommended ones, to change as you like. The DNS filter is checked from this computer before the last step.
5. **Set up:** installs QuitLock, makes it the device owner and sends your key and settings, then reads them back. Each step is listed as it happens.

While setup uses the phone, the rest of the window leaves it alone. When it is done, sign back in to your accounts and tap **Arm** on the phone when you are ready. **Add a partner…** beside **Go to the phone** opens the partner guide in People. On the first page, **Be someone's partner…** is for someone helping another person, not setting up a phone of their own.

## Closing the window

If you close the window while the app is still sending something to the phone, setting a phone up or downloading an update, it asks first. Closing then stops that work part way: you would not see whether a change reached the phone, and a setup stopped part way can leave the phone half set up. **Cancel** keeps the window open. If the work finishes while the question is up, the question goes away and the window stays open, so you can see how it went.

## USB access on Linux

An armed phone talks to a Linux computer over USB without adb, as a USB accessory, and Linux lets only programs with permission open it. If a connection fails because this computer does not let you use the phone over USB, the Phone page shows a card with the udev rule that gives you permission, for `/etc/udev/rules.d/70-quitlock.rules`. **Allow USB access…** asks first, then your computer asks for an administrator's password in a window of its own, and the rule is written and loaded. Unplug the phone and plug it in again: the app connects by itself. If the computer has no `pkexec` (the program that shows the password window), or you would rather do it yourself, the card shows the commands to run in a terminal.

## Opening and saving files

The app has its own file browser: **Up**, **Home**, the working folder, a folder typed in (Enter goes there) and, on Windows, each drive. It never overwrites a file; choose another name.

## What needs the CLI

The desktop app covers everyday use. These stay in the CLI ([CLI reference](cli-reference.md)): the live dashboard (`quitlock dash`) and writing changes to a file instead of sending them (`--to-file`, including a re-pair with `quitlock enrol --to-file --device-id`).
