---
title: "Delays and the clock"
description: "The delays that loosening changes wait out, from 3 to 72 hours, one countdown at a time, and how clock changes are kept from shortening them."
---

A loosening change waits out the delay tier in the config ([Loosening waits, tightening is immediate](invariants.md#loosening-waits-tightening-is-immediate)).

| Tier | Duration |
|---|---|
| `short` | 3 hours |
| `medium` | 12 hours |
| `long` (default) | 24 hours |
| `very_long` | 72 hours |

- **One countdown at a time.** A second loosening change that arrives while one counts down is refused with a clear message. A waiting change whose approvals become complete meanwhile keeps waiting until the slot is free.
- **A countdown keeps the deadline it started with,** even if the tier changes later.
- **Countdowns survive a reboot.**
- **Only time that really passed counts.** Within one boot, progress comes from the monotonic clock only. Across a reboot, the wall-clock difference is credited, never less than zero. A wall-clock jump within a boot earns nothing, and automatic time is forced on while armed.
- **A countdown can always be cancelled** on the phone, at once and with nothing ([Cancel always works](invariants.md#cancel-always-works)).
- **The countdown logic sits behind a clock interface,** so tests drive it with a fake clock.

**Partner mode has the same delays.** A change waits the tier in the config, with a partner or without. One action alone waits longer with a partner: **Pair a new key**, for the longer of the tier and 72 hours, since it replaces the partners' keys as well. In solo mode it does not wait ([Lost keys and forgotten secrets](authorisation.md#lost-keys-and-forgotten-secrets)).

Phone-secret lockouts are measured by the same rules, so changing the clock does not shorten them ([Phone secrets](authorisation.md#phone-secrets)).

## Clock changes

A countdown is brought up to date, and saved as a checkpoint, each time something reads it: the main screen, a computer, or the periodic check every 15 minutes. Across a reboot it is credited the wall-clock time since the last checkpoint. So a forward jump of the wall clock that nothing saw before a power-off would count as time spent switched off.

To close that gap, the app listens for Android's "time set" broadcast (`ACTION_TIME_CHANGED`) and saves a checkpoint at once: of the countdown, of any phone-secret lockout and of the partner-ready window. The jump is then behind the checkpoint and earns nothing, even after a reboot. Date and time settings are locked while armed and automatic time is forced on, so only the system can set the clock: from network time (NTP), which a router the person controls could answer with a future time.

Still open: a jump made while the phone boots, before the boot receiver's own checkpoint. Time spent switched off keeps counting, which leaves that gap ([Decisions](../dev/decisions.md#made-for-the-first-release-2026-12-15)).
