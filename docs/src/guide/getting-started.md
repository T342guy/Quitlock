---
title: "Getting started"
description: Step by step, from what you need to an armed phone, with the QuitLock desktop app. In plain words; no terminal needed.
---

> [!TIP]
> **In short:** check the list under [Before you begin](#before-you-begin), install the desktop app and adb on your computer, turn on USB debugging on the phone, follow the desktop app's **Set up** page, write down your recovery phrase, sign back in to your accounts, then tap **Arm** on the phone. Plan on about an hour.

This page takes you from nothing to an armed phone, one step at a time, with the QuitLock **desktop app**. You do not need to know how to use a terminal. Words that may be new are explained in [Words explained](glossary.md), and short answers to common questions are in [Questions and answers](faq.md).

> [!WARNING]
> **[Release preview](../advisories/release-preview.md).** QuitLock is ready for use on phones. It is a preview because it is new: its stability is not yet known, and it may still have bugs. So far it has been tested on Android emulators and on two real phones, both Samsung: a Galaxy S20 FE on Android 13 and a Galaxy S25 Ultra on Android 17 ([Tested devices](tested-devices.md)). Back up the phone before you begin, and if something does not behave as described, see [If something goes wrong](#if-something-goes-wrong).

## Is QuitLock right for you?

QuitLock is a **commitment tool**: something you set up now to hold you to a choice later. It makes your own Android phone a much harder place to find adult content, and keeps itself from being switched off on impulse. It does not make leaving impossible. It makes leaving **slow**: any change that weakens protection, removing QuitLock included, waits several hours (you choose between 3 and 72), and can be cancelled on the phone at any moment if you change your mind.

It suits you if:

- you want **your own Android phone** (Android 10 or later) to get in the way of adult content;
- you want switching it off to take **hours, not seconds**;
- you can set it up once from a **Windows or Linux computer**, with a USB cable.

It is not the right tool if:

- you need to protect a computer, a tablet or an iPhone: QuitLock only works on Android phones;
- you want a filter you can turn off the moment you choose to;
- you want to watch someone else's phone: QuitLock is always visible, records nothing about how the phone is used, and whoever holds the phone can always leave.

It is not a perfect blocker, and does not claim to be: a factory reset removes it, and it does not filter what is shown inside apps it allows. [Known limits](limits.md) lists every gap. How it differs from the blocking apps in app stores is in [Questions and answers](faq.md#how-is-quitlock-different-from-other-blockers).

## What you need

| You need | Why, and how to check |
|---|---|
| **An Android phone** with Android 10 or later | To check, open **Settings**, then **About phone** (on some phones also **Software information**), and look for **Android version**. |
| **A Windows or Linux computer** | Setup and changes are made from it. There is no version for Mac yet. |
| **A USB cable that carries data** | Many cheap cables only charge, and with one of those the computer sees nothing at all. The cable that came with the phone is the best one to try first. |
| **Chrome or Vivaldi** on the phone | Arming needs a browser QuitLock can configure ([Browsers](browsers.md)). Install one from the Play Store before you start. |
| **Your account passwords** | Setup has you sign out of every account on the phone for a while. |
| **Paper and a pen** | For your 24-word recovery phrase. |
| **About an hour** | Most of it is reading and tapping through Android's settings. |

## Before you begin

Go through this list first. Each item is something people often wish they had done before setup, not after.

- [ ] **Make sure you can sign back in to every account on the phone:** Google, the phone maker's (such as Samsung), email and the rest. Have each password, and a way through two-step verification: a backup code, or another device that gets the codes. Setup asks you to remove every account from the phone; removing an account from the phone does not close or delete it.
- [ ] **Move anything you want out of extra users and profiles:** a work profile, Samsung's Secure Folder, a guest or second user. Setup removes them, after asking, and everything in them is deleted.
- [ ] **Save what you want from other browsers:** bookmarks, passwords and the like from Samsung Internet, Firefox, Opera or any other browser that is not Chrome or Vivaldi. Once QuitLock is armed, those browsers cannot be opened. Their data is not deleted, but you cannot reach it there.
- [ ] **Check for apps with a VPN that you need:** a security app, an ad blocker or a password manager can have one, and QuitLock suspends every app that does. The **Arm** screen names them, and before arming you can allow one without waiting ([Apps with a VPN](app-lists.md#apps-with-a-vpn)).
- [ ] **Install Chrome or Vivaldi** on the phone, and sign in to it if you use its sync.
- [ ] **Back up the phone, now.** Setup does not wipe the phone, but this is new software on a phone that matters to you. Make the backup before setup: once QuitLock is the device owner, Android's own backup is probably off ([When something goes badly wrong](emergencies.md#save-what-you-can-first)).
- [ ] **Think of a PIN or password for your key.** A password of 10 characters or more is best; a PIN needs at least 8 digits. It is also what you type on the phone to approve things, so use only the letters, digits, spaces and symbols on an English keyboard.
- [ ] **Think about who could be your partner** (recommended): someone you trust and can reach easily, such as a friend or family member, or better still more than one. You add them once setup is done ([Partners](partner.md)).
- [ ] **Choose your delay:** how long a change that weakens protection waits. It can be 3, 12, 24 or 72 hours; 24 hours is recommended. A longer delay gives an impulse more time to pass, but also means waiting that long to allow a new app. You can make it longer at any time, at once; making it shorter waits out the delay you have.

## Step 1: Install QuitLock on your computer

1. **Download the desktop app** from the [releases page](https://github.com/T342guy/Quitlock/releases). Under the newest release, open **Assets** and download:
   - on Windows, `quitlock-gui-<version>-windows-x86_64.exe`;
   - on Linux, `quitlock-gui-<version>-linux-x86_64`.

   You do not need to download anything for the phone: setup installs the app on the phone for you.
2. **Install adb,** Google's free tool that lets a computer talk to an Android phone over USB:
   - **Windows:** open **Terminal** (or **PowerShell**) from the Start menu, type `winget install Google.PlatformTools`, and press Enter. If that does not work, see [Installing](install.md#with-the-desktop-app) for the other way.
   - **Linux:** install your distribution's package: `android-tools` on Fedora and Arch, `adb` on Debian and Ubuntu.
3. **Start the desktop app.**
   - **Windows:** double-click the file you downloaded. Windows may warn that it comes from an unknown publisher: choose **More info**, then **Run anyway**.
   - **Linux:** right-click the file, open its properties, and tick "Allow executing as program" (or run `chmod +x quitlock-gui-*` in a terminal). Then open it.

The QuitLock window opens. Choose **Set up**.

## Step 2: Make your key

![The first step of setting up a phone in the desktop app](../images/desktop-setup.png)

Your **key** is a small file on your computer that proves a change really comes from you: the phone accepts a change only if your key signed it. It is locked with your PIN or password.

1. On the **Your key** page, choose **Make a new key**.
2. Give the key a name, such as `my-key` (small letters, digits, `-` and `_`).
3. Type your PIN or password, and again in the box below it, then press **Next**.
4. **Write down your recovery phrase.** The app shows 24 words. Write them on paper, in order, and check each one (a password manager is fine too). Never keep them in a photo or a chat.
5. Type the words the app asks for, from your copy, and press **My copy is right**.

> [!IMPORTANT]
> **Keep the recovery phrase safe.** It can rebuild your key on any computer if this one is lost or broken. Anyone who has the words can act as you, so keep the paper somewhere private, as you would a spare house key.

Your key's PIN or password is also your **phone PIN or password**: the one you type on the phone to approve things there, such as arming. There is only one to remember. It is separate from the phone's own screen lock. Later, you can [let your fingerprint or screen lock stand in for it](keys.md#approving-with-your-screen-lock).

Already have a key from an earlier setup? Choose **Use a key on this computer**, or **Restore a key from its recovery phrase** if it is on another computer.

## Step 3: Get the phone ready

The computer needs **USB debugging**, a setting hidden in Android's **Developer options**, to set the phone up. Once armed, QuitLock keeps it off.

1. **Turn on Developer options.** On the phone, open **Settings**, then **About phone** (on some phones, then **Software information**), and tap **Build number** seven times. The phone may ask for its screen lock, then says that you are now a developer.
2. **Turn on USB debugging.** Go back to **Settings** and open **Developer options**. It is often under **System**, or at the bottom of the Settings list. Turn on **USB debugging** and confirm.
3. **Plug the phone into the computer** and unlock it. The phone asks "Allow USB debugging?": tick **Always allow from this computer**, then tap **Allow**.
4. In the desktop app, press **Look for the phone**.

The app shows the phone, its Android version and maker, and anything that stops setup. When the list is clear, it says **Nothing stops setup**.

### Clearing what stops setup

Android lets an app manage a phone (become its **device owner**, which QuitLock needs) only when the phone has no accounts and no other users or profiles. The app helps with each:

- **Accounts.** Press **Open the accounts screen on the phone**. On the phone, open each account listed there and remove it. Then press **Look again** in the desktop app. You sign back in afterwards.
- **Other users and profiles** (a work profile, Secure Folder, a guest). The app offers to remove each one. It asks first, because everything in it is deleted.
- **Another app already manages the phone.** Only one app can be the device owner, and it cannot be taken over. A phone managed by an employer or a school cannot be used.
- **Browsers that will be suspended.** The app names them under **Save your browser data first**. Once you have saved what you want from them, tick **I have saved what I want to keep from these browsers**.
- **Good to know.** Notes for some makers' phones, such as an extra setting to turn on for Xiaomi.

When nothing stops setup, press **Next**.

## Step 4: Choose the app and your settings

**The app.** Leave it on **Download it from GitHub**. The desktop app downloads the phone app of its own version and checks it against the release's checksums, so you get exactly the published file. Press **Next**.

**Settings.** The recommended ones are filled in, and they are a good start. What each one means:

| Setting | What it does | Recommended |
|---|---|---|
| **Delay** | How long a change that weakens protection waits | 24 hours |
| **DNS filter** | The service every app's web lookups go through, which refuses adult sites. **Check** tries it from this computer | Cloudflare's filter for families |
| **Fallback DNS filter** | Used only while the DNS filter does not answer, so an outage there does not leave the phone without internet. It must come from another provider | CleanBrowsing's adult filter |
| **Installing apps** | Which new apps may run | Only apps from trusted app stores (the Play Store and F-Droid) |
| **Chrome** | SafeSearch always on, which also blocks [search engines it cannot lock](browsers.md#search-engines), no incognito tabs, and Chrome's own filter of adult sites | All on |
| **The lists** | Blocked and allowed apps, allowed browsers, trusted app stores, and blocked and allowed sites | Empty, except the two app stores |

You can change any of these later from the desktop app's **Settings** page. Until you arm, every change applies at once. Once armed, a change that makes protection stricter still applies at once, and one that weakens it waits out the delay. So choose a delay you can live with, and leave the rest as they are if you are not sure.

Press **Next**.

## Step 5: Set up the phone

The last page shows what will happen: the app, the DNS filter (with a tick once it has answered) and the delay.

1. Keep the phone plugged in and unlocked.
2. Press **Set up the phone**, and type your key's PIN or password when asked.
3. Watch the list: the app installs QuitLock on the phone, makes it the device owner, sends your key and settings, and reads them back to check them. Keep the window open while it works.
4. When it says **QuitLock is set up with your key and settings**, setup is done.

The phone may show a **Play Protect** warning while QuitLock installs, because Google has not seen the app before and it is not from the Play Store. Tap **More details**, then **Install anyway**.

If setup stops, the app says why and offers **Try again**. The usual cause is an account or a profile still on the phone. [Troubleshooting](troubleshooting.md#setup-refuses-to-make-quitlock-the-device-owner) explains Android's messages.

## Step 6: Sign back in

On the phone, open **Settings**, then **Accounts**, and sign back in to each account you removed. QuitLock does not mind accounts once it is set up.

Nothing is enforced yet. Until you arm it, QuitLock can be removed at once: on the phone, in QuitLock, **Leave or recover**, then **Remove now**. This is a good moment to look around the app before you commit.

## Step 7: Arm QuitLock

1. Make sure the phone is **online** (Wi-Fi or mobile data) and that **Chrome or Vivaldi** is installed. Arming checks that the DNS filter answers.
2. Open **QuitLock** on the phone. The top of the screen says **Not armed**.
3. Tap **Arm**.
4. The phone asks whether QuitLock may ignore battery optimization. **Allow it**, so that Android does not hold back QuitLock's regular checks.
5. **Arm QuitLock** lists everything that will be enforced, the apps on this phone that will be suspended, and the delay. Read it, then tap **Arm** at the bottom.
6. Type your phone PIN or password: your key's.

The padlock on the screen closes once the phone is armed, and the main screen then says **Armed**. If the phone could not be armed, the padlock stays open, the screen says why, and nothing is enforced.

From now on, any change that weakens protection, removing QuitLock included, waits out your delay.

## Step 8: Check that it works

- **The main screen** says **Armed**, and its self-check line says **All protections in place**. If it reports a problem instead, tap the line: **Checks and apps** says what it found and how to fix it.
- **The browser.** In Chrome, type `chrome://policy` in the address bar (in Vivaldi, `vivaldi://policy`): QuitLock's settings are listed there. The option to open an incognito tab should be gone.
- **Other browsers**, such as Samsung Internet, are greyed out and do not open. **Checks and apps** lists every app QuitLock suspended, and why.
- **The DNS filter.** In the phone's Settings, Private DNS can no longer be changed.

Did something not behave as described? Please [report it](https://github.com/T342guy/Quitlock/issues/new/choose). QuitLock has run on very few phones so far, and each report helps the next person.

## What next

- **Keep the recovery phrase safe,** and think about a second copy of your key: in the desktop app, **People**, then **Save a copy…** beside your key ([Keys, PINs and passwords](keys.md)).
- **Add a partner** (recommended): someone you trust who approves loosening changes with you. One is enough, and more than one is better still, so a change you need does not wait on one person ([Why a partner, and how many](partner.md#why-a-partner-and-how-many)). You can [try it yourself first](partner.md#trying-it-yourself-first) with a second key ([Partners](partner.md)).
- **Day to day,** there is nothing to do. To look at the phone or change a setting, plug it in, unlock it, and press **Connect to phone** in the desktop app ([Everyday use](everyday.md)).
- **If an app you need is suspended,** allow it from the phone or the desktop app; like any loosening change, it waits out the delay ([Everyday use](everyday.md#apps-that-were-suspended)).
- **If you want to stop,** see [Leaving](leaving.md). It is always possible.

## If something goes wrong

- **The computer does not see the phone:** unlock the phone, try another cable, unplug and plug in again, and answer any question the phone asks.
- **The phone says "Almost set up":** setup stopped before your key and settings arrived. Run **Set up** again; it carries on from where it stopped.
- **Arming fails because of the DNS filter:** check that the phone is online. Some networks block the kind of lookup the filter uses (DNS over TLS); try another network, such as mobile data.

[Troubleshooting](troubleshooting.md) covers these and more.

## From the command line

Comfortable with a terminal? Everything above can be done with the `quitlock` command: install the CLI and adb ([Installing](install.md#with-the-command-line)), then run `quitlock setup`, which asks the same questions one at a time ([Setting up a phone](setup.md#with-the-command-line)). The [CLI reference](cli-reference.md) lists every command, [How it works](../design/overview.md) explains the design, and the [threat model](../design/threat-model.md) lists every known way around QuitLock and how each is handled.
