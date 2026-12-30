# quitlock-core

The rules of [QuitLock](https://quitlock.org) in Rust. QuitLock is a free, open-source Android app that filters adult content on the whole phone and makes itself slow to remove. This library is what its desktop programs are built on.

It is published so that [QuitLock Circle](https://github.com/T342guy/Quitlock-circle), a group's own server, reads bundles, configs and histories with QuitLock's own code. **It is made for those programs.** Its version is QuitLock's, and any release may change what it offers.

| Feature | What it adds |
|---|---|
| none | Reading and judging: bundles, configs, the partners' rule, the event log, the phone's status |
| `desktop` (on by default) | Reaching a phone over USB or Wi-Fi, key files, setup, updates |
| `circle` | What a phone and a group's own server say to each other |

A program that only reads needs none of the desktop part:

```toml
quitlock-core = { version = "…", default-features = false }
```

The formats are described in [the book](https://quitlock.org), under Protocol. The licence is the GPL, version 3 or later.
