---
title: "Release preview"
description: QuitLock is ready for use on phones, as a release preview. It is new, so its stability is not yet known, and it may still have bugs.
---

**Status:** <span class="ql-tag todo">Active</span> · **Kind:** notice · **Published:** 2026-12-18 · **Applies to:** every version so far

> [!TIP]
> **In short:** QuitLock is ready for use on phones. It is a release preview because it is new: it has run on few phones so far, so its stability is not yet known, and it may still have bugs. Back up your phone before you set it up, keep QuitLock up to date, and tell us what goes wrong and what works.

## What this means

QuitLock does what this book describes, and you can set it up on the phone you use every day. "Preview" is about how widely it has been tried, not about missing parts:

- **Few phones so far.** It has run on Android emulators and on one real phone, a Samsung Galaxy S20 FE on Android 13, set up from a Linux computer ([Tested devices](../guide/tested-devices.md)). Phone makers change Android's device-owner features in small ways, so a phone from another maker may behave differently. Setup from a Windows computer has not been tried on a phone yet.
- **Stability not yet known.** No phone has run QuitLock for long yet. Problems that show only over time, for example after an Android update, may not have been found.
- **Bugs are possible.** What is still to be checked on real phones is listed in [Manual checks](../dev/manual-checks.md).

QuitLock is built around rules it never breaks, among them: loosening always waits out the delay, and whoever holds the phone can always get out ([Invariants](../design/invariants.md)). If a bug ever left no other way out, a factory reset still removes QuitLock, along with everything else on the phone ([Leaving](../guide/leaving.md#the-last-resort-factory-reset)).

## What to do

1. **Back up the phone before you set it up.** Setup does not wipe the phone, but with a backup nothing is lost if something goes wrong. Do it before setup: once QuitLock is the device owner, Android's own backup is probably off. [Getting started](../guide/getting-started.md#before-you-begin) has the full checklist, and [When something goes badly wrong](../guide/emergencies.md) what to do if it comes to that.
2. **Keep QuitLock up to date.** Fixes for what the preview finds come in new versions. In the desktop app: **Phone**, then under **QuitLock app**, **Update from GitHub…** ([Updating the app](../guide/everyday.md#updating-the-app)). While armed, an update waits out the delay, like any loosening change.
3. **Tell us what goes wrong.** Open an issue on [GitHub](https://github.com/T342guy/Quitlock/issues/new/choose) with the form that fits, and attach the phone's app log: in QuitLock, **Settings**, then **Save a copy**. A way to disarm or remove an armed QuitLock early goes to the [security policy](https://github.com/T342guy/Quitlock/security/policy) instead, never to a public issue.
4. **Tell us what works.** A report that QuitLock runs well on your phone helps as much as a bug report: see [Compatibility reports wanted](compatibility-reports.md).

## When the preview ends

The preview ends when the owner decides QuitLock has been tried widely enough. This advisory will then be closed, with the date, and the README and the book will stop calling QuitLock a preview. Until then, it applies to every new version too.

## History

- **2026-12-18:** published. Before this, the book said "ready for use, but may have issues" and advised setting QuitLock up only on a phone you could wipe.
- **2026-12-18:** asks for a backup before setup, since Android's own backup is probably off once QuitLock is the device owner.

## From the command line

`quitlock --version` shows the CLI's version, and `quitlock status` the phone app's. A version ending in `-rc` and a number, such as `1.0.0-rc1`, is a release candidate: a build of the coming release, for testing before it ([Releasing](../dev/releasing.md#making-a-release)).
