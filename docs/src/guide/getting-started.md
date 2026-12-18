---
title: "Getting started"
description: What QuitLock is, whether it suits you, and what setting it up involves, in plain words.
---

Welcome to QuitLock! This page explains, without jargon, what QuitLock does, whether it is right for you, and what setting it up involves. You do not need to be technical to read it. Words that may be new are explained in [Words explained](glossary.md).

> [!WARNING]
> **Ready for use, but may have issues.** QuitLock has been tested on Android emulators and on one real phone, a Samsung Galaxy S20 FE on Android 13, with dev builds ([Tested devices](tested-devices.md)). Until it has been tried more widely, set it up only on a phone you could wipe and set up again if something went wrong.

## What QuitLock is

QuitLock is a free app for Android phones that gets in the way of adult content and stays out of the way of everything else. You set it up on your own phone, for yourself. It makes that phone a much harder place to find adult content, and keeps itself from being switched off or uninstalled on impulse.

It is a **commitment tool**: something you set up now to hold you to a choice later. It does not make leaving impossible: you can always remove it. It makes leaving **slow**. Any change that weakens the protection, including removing QuitLock, waits several hours before it happens (you choose between 3 and 72). An impulse passes; the wait outlasts it. If you change your mind while you wait, one tap cancels the change.

## What it does on your phone

Once QuitLock is **armed** (switched on), it:

- **Filters the whole phone's internet,** so most adult sites do not load in any app. The filter is CleanBrowsing's Family filter, unless you choose another.
- **Locks the filter in place.** VPNs and proxies, the usual ways around a filter, are blocked.
- **Keeps SafeSearch on and private browsing off** in Chrome and Vivaldi, and can block or allow the sites you list.
- **Suspends browsers it cannot control,** such as Samsung Internet, Firefox or Opera, and apps installed from outside the Play Store or F-Droid.
- **Makes every loosening change wait,** with a countdown on the phone that anyone can cancel.
- **Can involve someone you trust.** With a **partner**, loosening changes also need their approval ([Partners](partner.md)).

Everything else stays as it was. Apps from the Play Store and F-Droid run as normal, apart from browsers QuitLock cannot control, and day to day there is nothing to do.

It does **not** watch you. It records nothing about what you browse or which apps you use, has no account and no server, and never sends anything anywhere. It is always visible on the phone, and always shows whether it is on.

## How it is different from other blockers

Most blocking apps from an app store can be switched off or uninstalled in seconds, which is exactly what an impulse reaches for. Apps that charge a fee to switch off still come down to a button you can press. QuitLock works differently:

- **It is the phone's "device owner".** Android gives one app per phone special powers to manage it, as companies do with work phones. QuitLock uses those powers to lock its settings and to stop Android's normal uninstall. The only ways out are QuitLock's own exit, which waits out the delay, or wiping the phone.
- **The protection is set in Android itself,** not just inside an app: the phone's own internet filter setting and its browser policies.
- **Changes are made from your computer.** Settings are changed with a key kept on your computer and locked with a password, so the phone alone is not enough to weaken anything.
- **It is free and open source** (GPLv3). Anyone can read exactly what it does.

Because of the device-owner powers, QuitLock cannot be installed from the Play Store. It is set up once from a computer, over a USB cable.

## What it does not do

Know these before you start. The full list is in [Known limits](limits.md).

- **Other devices are not protected.** Computers, tablets, consoles and other phones need their own protection.
- **Content inside allowed apps is not filtered.** Social media and messaging apps still show what they show.
- **A factory reset removes it.** Wiping the phone, from Settings or its recovery menu, is always possible; it is the last-resort way out.
- **It is not unbreakable.** It makes every way out slow and deliberate, so that you have time to choose.

## What you need

- **An Android phone,** Android 10 or later. Setup asks you to sign out of every account on it for a few minutes (you sign back in afterwards). Make sure you know your passwords first.
- **A computer** running Windows or Linux, and a USB cable that carries data (not a charge-only cable).
- **About an hour** for the first setup, and some patience with Android's settings.
- **Chrome or Vivaldi** on the phone. Other browsers are suspended once QuitLock is armed, so save their bookmarks and passwords first.

You do not need to know how to use a terminal: the **desktop app** walks you through setup in a window. You will install one free tool from Google (adb, which lets the computer talk to the phone) and switch on a hidden developer setting on the phone. Each step is explained as you go.

## The steps at a glance

1. **[Install QuitLock on your computer](install.md):** the desktop app, and Google's adb tool.
2. **[Set up the phone](setup.md):** the desktop app makes your key, prepares the phone, installs QuitLock and applies your settings.
3. **Write down your recovery phrase:** 24 words that can rebuild your key if your computer is lost. Keep them on paper, somewhere safe.
4. **Sign back in** to your accounts on the phone.
5. **Arm it:** open QuitLock on the phone and tap **Arm**.

After that, everyday life needs nothing: QuitLock simply runs. When you want to change a setting, plug the phone in and use the desktop app ([Everyday use](everyday.md)). If you ever want to stop, see [Leaving](leaving.md).

## If you are technical

Comfortable with a terminal and adb? Everything the desktop app does, the `quitlock` command does too, along with a few extras: start with `quitlock setup` and the [CLI reference](cli-reference.md). [How it works](../design/overview.md) explains the design, and the [threat model](../design/threat-model.md) lists every known way around QuitLock and how each is handled.
