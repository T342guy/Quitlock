---
title: "Lifecycle"
description: "The states a phone goes through, from installed to device owner to armed, how QuitLock is removed in each, and how arming works."
---

| State | Meaning | Removal |
|---|---|---|
| NOT_OWNER | App installed, not device owner | Normal uninstall |
| UNARMED | Device owner; keys and config may be enrolled; nothing enforced | Instant, from the app |
| ARMED | Policies enforced | An exit, which waits out the delay |
| ARMED, with a countdown | A loosening change is counting down | Cancelling the countdown is instant |

The main screen shows these as four stages: **Not set up** (NOT_OWNER), **Almost set up** (UNARMED, with no owner key or config yet), **Not armed** (UNARMED and enrolled) and **Armed**. Every screen takes its wording from that one stage (`SetupStage`), so none contradicts another.

Setup takes a phone from nothing to UNARMED with a key and a config enrolled: the desktop app's **Set up** page, or `quitlock setup` (and the lower-level `quitlock provision`) in the CLI.

## Arming

Arming happens on the phone, never from a computer ([Nothing is enforced until it is armed](invariants.md#nothing-is-enforced-until-it-is-armed)). The Arm button works only once an owner key and a config are enrolled. It shows a summary of what will be enforced and the delay, and asks for a typed `ARM`, or for the owner's phone secret if one is set.

- **Battery.** Before arming, the app asks once to be left out of battery optimization, so Doze cannot hold back the checks that turn adb off after a debugging window. Arming goes ahead if the user declines. The self-check then says so, and the Checks and apps screen has a button that asks again.
- **Online.** The phone must be online to arm, because setting Private DNS tests the resolver ([DNS](enforcement.md#dns)).
- **A browser.** A release build, or a dev build in tester mode, also refuses to arm without a browser QuitLock manages and has verified ([Browsers](../guide/browsers.md)), since every other browser is suspended.
- **All or nothing.** Private DNS is set first, since it is the step that can fail for outside reasons. If any later step fails, everything applied so far is undone and the phone stays UNARMED.

From ARMED the only way back is an exit, which waits out the delay ([Always a way out](invariants.md#always-a-way-out), and [Leaving](../guide/leaving.md) in the guide).
