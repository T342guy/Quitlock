---
title: "Delays and the clock"
description: "The delays that loosening changes wait out, from 3 to 72 hours, one waiting change at a time, and how clock changes are kept from shortening them."
---

| Tier | Duration |
|---|---|
| `short` | 3 hours |
| `medium` | 12 hours |
| `long` (default) | 24 hours |
| `very_long` | 72 hours |

- One pending loosening action at a time. A second one arriving while one is pending is refused with a clear message; in partner mode a fully approved change keeps waiting until the slot is free.
- A pending action keeps the deadline it started with, even if the tier later changes.
- Countdowns survive a reboot.
- Within one boot, progress is credited from the monotonic clock only. Across a reboot, the wall-clock difference is credited, never less than zero. A wall-clock jump within a boot earns nothing, and automatic time is forced on while armed.
- Cancelling a pending action is instant and needs nothing: no key, no secret.
- The countdown logic sits behind a clock interface, so tests drive it with a fake clock.

**Re-pair delay** (partner mode only): the longer of the config's tier and 72 hours, before a key paired on the phone can be enrolled. Without it the owner could drop the partner at once. In solo mode a re-pair needs no wait, since a new key can still loosen nothing without waiting out the delay.

Phone-secret lockouts are measured by the same rules, so changing the clock does not shorten them ([Authorisation](authorisation.md#phone-secrets)).

## Clock changes

A countdown is brought up to date, and saved as a checkpoint, each time something reads it: the main screen, a computer, the periodic check every 15 minutes. Across a reboot it is credited the wall-clock time since the last checkpoint. So a forward jump of the wall clock that nothing has seen before a power-off would count as time spent switched off.

To close that, the app listens for Android's "time set" broadcast (`ACTION_TIME_CHANGED`) and saves a checkpoint at once: of the delay's countdown, of any phone-secret lockout and of the partner-ready window. The jump is then behind the checkpoint and earns nothing, even after a reboot. Date and time settings are locked while armed and automatic time is forced on, so the clock can be set only by the system: from network time (NTP), which a router the person controls could answer with a future time.

Still open: a jump made while the phone boots, before the boot receiver's own checkpoint. Time spent switched off keeps counting, which leaves that gap ([Decisions](../dev/decisions.md#made-for-the-first-release-2026-12-15)).
