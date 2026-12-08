---
title: "Delays and the clock"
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
