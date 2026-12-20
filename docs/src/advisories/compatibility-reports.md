---
title: "Compatibility reports wanted"
description: Set QuitLock up on your phone? Tell us how it went on GitHub, whether it worked well, worked with problems or did not work.
---

**Status:** <span class="ql-tag todo">Active</span> · **Kind:** request · **Published:** 2026-12-18 · **Applies to:** every phone and computer not yet in Tested devices

> [!TIP]
> **In short:** QuitLock has run on two real phones so far, both Samsung. If you set it up on yours, please tell us how it went with the **Tested on my phone** form on GitHub: whether it worked well, worked with problems or did not work. Each report is added to [Tested devices](../guide/tested-devices.md), so the next person with that phone knows what to expect.

## Why it matters

QuitLock relies on Android's device-owner features, and phone makers change them in small ways. What works on one phone may work differently on another, and the only way to know is for someone to try. So far QuitLock has run on Android emulators and on two real phones, both Samsung: a Galaxy S20 FE on Android 13, set up from a Linux computer, and a Galaxy S25 Ultra on Android 17.

"It works well on my phone" is as useful as a bug report: it tells the next person with that phone that they can go ahead.

## Most wanted

Any phone with Android 10 or later is welcome. These would help most:

- **Phones from other makers:** Google Pixel, Xiaomi, OnePlus, Motorola, Sony, and Samsung models other than the S20 FE and the S25 Ultra.
- **Other Android versions:** 10 to 12, and 14 to 16.
- **Setup from a Windows computer:** it has not been tried on a phone yet.
- **A phone armed for weeks:** how QuitLock behaved over time, through Android updates and QuitLock updates.

## How to report

1. Set QuitLock up as [Getting started](../guide/getting-started.md) describes. Note anything that did not match the book.
2. Open the [Tested on my phone](https://github.com/T342guy/Quitlock/issues/new?template=6-device-report.yml) form on GitHub. It needs a free GitHub account.
3. Fill it in:
   - the phone's maker and model, and its Android version (in the phone's Settings, under **About phone**);
   - the build: a release, or a dev build;
   - the versions: the phone app's is in QuitLock, **Settings**, then **About**; the desktop app's is in its side bar;
   - your computer: Linux, Windows or both. Say which version of Windows, or which Linux distribution, in the notes;
   - what you tried and saw work. Tick only what you tried yourself: what is left unticked shows what is still to check;
   - what failed or differed from the book, and how it went overall.
4. Leave out account names, the phone's device ID and anything from your history you would rather keep private.

## If something went wrong

Fill in the report anyway, since a failure on a phone is worth knowing about. Then open a bug report for it as well, with the **Phone app bug** or **Desktop app bug** form on [GitHub](https://github.com/T342guy/Quitlock/issues/new/choose), so it can be fixed. [Troubleshooting](../guide/troubleshooting.md) may help in the meantime.

Content or an app that gets through while QuitLock is armed goes in the **A way around a block** form. A way to disarm or remove an armed QuitLock early goes to the [security policy](https://github.com/T342guy/Quitlock/security/policy), never to a public issue.

## History

- **2026-12-18:** published.
- **2026-12-20:** adds the second phone, a Galaxy S25 Ultra on Android 17.

## From the command line

`quitlock status` shows the phone app's version and the self-check, and `quitlock --version` the CLI's. adb reads the phone's details:

```sh
adb shell getprop ro.product.manufacturer
adb shell getprop ro.product.model
adb shell getprop ro.build.version.release
```
