---
title: "Release preview"
description: QuitLock is ready for use on phones as a release preview, with getting out guaranteed, though it is new and may still have bugs.
---

**Status:** <span class="ql-tag todo">Active</span> · **Kind:** notice · **Published:** 2026-12-18 · **Applies to:** every version so far

> [!TIP]
> **In short:** QuitLock is ready for use on phones. It is a release preview because it is new: it has run on few phones so far, so its stability is not yet known, and it may still have bugs. One thing is guaranteed: QuitLock is stable enough to let you out, after the delay. If a bug ever stopped that, it would be fixed as soon as possible. Back up your phone before you set it up, keep QuitLock up to date, and tell us what goes wrong and what works.

## What this means

QuitLock does what this book describes, and you can set it up on the phone you use every day. "Preview" is about how widely it has been tried, not about missing parts.

### What is guaranteed: you can always get out

We are confident that QuitLock is stable enough to let you out, and we guarantee it. Whoever holds the phone can always leave: ask to leave, wait out the delay, and QuitLock removes itself ([Leaving](../guide/leaving.md)). A lost key does not change that, since **Pair a new key** on the phone lets a new key ask instead ([Armed, and the key is lost](../guide/leaving.md#armed-and-the-key-is-lost)). A partner cannot stop it either.

This is one of the rules QuitLock is built never to break ([Always a way out](../design/invariants.md#always-a-way-out)). Leaving has been tried on Android emulators, and on a real phone in a test build that behaves like a release.

### What may still go wrong

QuitLock is new, so it may still have bugs. For example, a protection may not apply on one maker's phones, a screen may show something wrong, or a step in the desktop app may fail on a computer it has not met before. That is why it is a preview:

- **Few phones so far.** It has run on Android emulators and on two real phones, both Samsung: a Galaxy S20 FE on Android 13, set up from a Linux computer, and a Galaxy S25 Ultra on Android 17, armed with release 1.0.0-rc1 ([Tested devices](../guide/tested-devices.md)). Phone makers change Android's device-owner features in small ways, so a phone from another maker may behave differently. Setup from a Windows computer has not been tried on a phone yet.
- **Stability not yet known.** No phone has run QuitLock for long yet. Problems that show only over time, for example after an Android update, may not have been found.
- **Bugs are possible.** What is still to be checked on real phones is listed in [Manual checks](../dev/manual-checks.md).

### If a bug ever kept you from getting out

That would be the most serious kind of bug QuitLock could have, and it will be fixed as soon as possible, in a new version made for that one problem.

- **Tell us straight away.** Open an issue on [GitHub](https://github.com/T342guy/Quitlock/issues/new/choose) with the form for the part that failed, and say that it keeps you from leaving.
- **The fix arrives as an update.** It installs at once and needs only your approval. A phone still on version 1.0.0-rc1 makes it wait out the delay, and in partner mode it needs your partners too ([Updating the app](../guide/everyday.md#updating-the-app)).
- **A factory reset is always the last resort.** It removes QuitLock, along with everything else on the phone ([The last resort: factory reset](../guide/leaving.md#the-last-resort-factory-reset)), which is why a backup before setup matters.

## What to do

1. **Back up the phone before you set it up.** Setup does not wipe the phone, but with a backup nothing is lost if something goes wrong. Do it before setup: once QuitLock is the device owner, Android's own backup is probably off. [Getting started](../guide/getting-started.md#before-you-begin) has the full checklist, and [When something goes badly wrong](../guide/emergencies.md) what to do if it comes to that.
2. **Keep QuitLock up to date.** Fixes for what the preview finds come in new versions. In the desktop app: **Phone**, then under **QuitLock app**, **Update from GitHub…** ([Updating the app](../guide/everyday.md#updating-the-app)). An update installs at once, armed or not, with your approval alone. Only a phone still on version 1.0.0-rc1 makes it wait out the delay.
3. **Tell us what goes wrong.** Open an issue on [GitHub](https://github.com/T342guy/Quitlock/issues/new/choose) with the form that fits, and attach the phone's app log: in QuitLock, **Settings**, then **Save a copy**. A way to disarm or remove an armed QuitLock early goes to the [security policy](https://github.com/T342guy/Quitlock/security/policy) instead, never to a public issue.
4. **Tell us what works.** A report that QuitLock runs well on your phone helps as much as a bug report: see [Compatibility reports wanted](compatibility-reports.md).

## When the preview ends

The preview ends when the owner decides QuitLock has been tried widely enough. This advisory will then be closed, with the date, and the README and the book will stop calling QuitLock a preview. Until then, it applies to every new version too.

## History

- **2026-12-18:** published. Before this, the book said "ready for use, but may have issues" and advised setting QuitLock up only on a phone you could wipe.
- **2026-12-18:** asks for a backup before setup, since Android's own backup is probably off once QuitLock is the device owner.
- **2026-12-18:** says in more detail what the preview means: getting out is guaranteed, other bugs are possible, and a bug that kept anyone from getting out would be fixed as soon as possible.
- **2026-12-20:** names the second phone QuitLock has run on, a Galaxy S25 Ultra on Android 17.
- **2026-12-20:** says that updates install at once, as they have since version 1.0.0-rc2.

## From the command line

`quitlock --version` shows the CLI's version, and `quitlock status` the phone app's. A version ending in `-rc` and a number, such as `1.0.0-rc1`, is a release candidate: a build of the coming release, for testing before it ([Releasing](../dev/releasing.md#making-a-release)).
