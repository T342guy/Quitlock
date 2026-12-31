---
title: "Debugging"
description: "Reading the phone app's log and dumps, the live log stream in dev builds, and logging in the desktop programs. Logs never name a site or app you use."
---

The phone app logs with [Tracemark](https://github.com/T342guy/tracemark), the owner's own logging library ([Decisions](decisions.md)). This page covers reading the log, the dumps the app writes, and the live log stream in dev builds. The desktop programs log with the `tracing` crate: see [Desktop programs](#desktop-programs).

## What is logged

Log lines say what QuitLock did: result codes, counts, durations, key IDs, lifecycle state, and the stack trace of a failure. They never name a site the user visits or an app they use ([No monitoring](../design/invariants.md#no-monitoring)). They never hold a secret, a signature, key bytes or a bundle's payload either. Tests in `android/core` check this for the bundle processor and the session server (`captureLogs`).

Loggers are declared with `logger("core.BundleProcessor")` (or `logger<T>()`). Nicknames under `core.` belong to `android/core`, those under `circle.` to `android/circle`, and the rest to the app.

| Nickname | What it logs |
|---|---|
| `core.EventLog` | Every history entry, as `history: <kind>` with its fields. Problems (`tamper`, `teardown_failed`, `upkeep_error`, `state`, a `self_check` with problems) at Warn. A whole config only at Debug |
| `core.BundleProcessor` | Each bundle's type, how it came and its result; due actions applied; re-pairs |
| `core.SessionServer` | Requests (Debug), refusals, and why a connection ended, with the stack trace of a fault on the phone's side |
| `core.DelayEngine` | Countdowns started, cancelled and finished, and time credited across a reboot |
| `Core` | Process start (version, build, Android, state); each upkeep run with who asked, what it applied and how long it took; a failed step with its stack trace |
| `Enforcer` | Arm (the inputs, each refusal and its reason, a rollback), config changes, moves to and from the fallback DNS filter, the self-check (drift found and whether it was repaired, steps that threw), teardown step by step, adb on and off |
| `Enforcer.PrivateDns` | Setting and releasing Private DNS: the resolver test, a direct write, the result |
| `Enforcer.Browsers` | The browsers' configuration applied (Debug, policy names only) |
| `Enforcer.AppPages` | QuitLock's site list for pages inside other apps: how many apps got it or lost it, and an app that could not be given it |
| `Links`, `LinkReceiver`, `AccessoryActivity`, `LinkService` | adb wake-ups and listening, connections accepted, refused and ended, the USB accessory opening and closing, the foreground service |
| `core.WifiLink` | Over Wi-Fi: a handshake that failed, and a computer refused, or cut off, with the check of its link certificate that failed |
| `WifiListener`, `WifiStore` | When the phone listens on Wi-Fi and why it stopped, connections turned away, computers forgotten; never an address or a key |
| `Countdowns` | The countdown notification shown, removed or not allowed |
| `UpdateNotice` | The weekly update reminder shown in the notifications and answered, and no browser to open the release page |
| `DebugWindow`, `TamperWatch`, `WindowAlarm` | Windows opened and closed with their reason, tampering found, a window left open by a process that died, the fallback alarm set, cancelled and fired |
| `UpkeepJob`, `BootReceiver`, `ClockReceiver` | Periodic and boot runs, the job being stopped by the system, the wall clock being set (at most once a minute) |
| `AppGuard` | New apps judged (with the facts the rules used), apps suspended, released, refused by the system or kept because the phone needs them; a system query that failed (app roles, a store's certificate). `browser_by` says what gave a browser away; without it, the app was known by name or from an earlier check |
| `AppGuard.Kinds` | Looking for browsers and apps with a VPN: how many were found and by which sign, apps that could not be read, a system query that failed. Counts only, never which app |
| `AppIcon` | The app icon changed, and not exactly one being on, which is repaired |
| `AppIcons` | An app's icon that could not be drawn, by the kind of error, never which app |
| `Updater` | Why an update APK was refused, staging, the installer session and its result |
| `circle.PhoneLink` | The phone's side of a [group's own server](../design/connecting.md#a-groups-own-server): asking to join, each sync's reply with counts, items accepted and declined, partners' signatures added or ignored and why, leaving. Never a name, an address, a code or anything the server sent |
| `Circle`, `CircleStore` | Why each sync ran and how it ended, the link being forgotten at removal, a stored link that was damaged |
| `ScreenLock` | Android's dialog for the screen lock opened, and how it ended, with Android's error code; a marker key that could not be made or read; never what was typed or touched there |
| `StateStore` | Damaged state, restores from the backup copy, failed writes |
| `Events` | The history file failing to be read, written or trimmed, never an entry's contents |
| `Screens` | Screens opened and closed and buttons tapped (Debug), messages shown to the user, work started from a screen that failed, the main screen's own checks failing, and a service added to a proposed change (how many apps and sites, not which) and an app chosen or not (never which) |
| `Logs` | Contained failures, with their stack trace |
| `LogStream` (dev builds) | Live logs started, stopped and restored at start, with the address and whether a token is set, never the token |

In a dev build all of it shows. A release build logs from Info up, so screens and buttons are left out.

Work that has parts is logged inside a **span**, so every line it writes carries the span's name and fields, and the span's close line says how long it took:

- `bundle`: one bundle being processed, with `type`, `via` and `bytes` (`apk_bytes` for an update).
- `request`: one request in a connection, with `op` (Debug).
- `connection`: one connection from a computer, numbered `n` since the app started.
- `upkeep`: one upkeep run, with who asked as `reason`.
- `sync`: one sync with the phone's group, with why as `reason`.
- `arm`, `teardown`, `self-check` (Debug) and `install update`.
- `step …` (upkeep), `check …` (self-check) and `release …` (teardown), named after the step, such as `release dns_lock`: each is an **attempt**. A step that throws logs the exception at Warn, with `then` saying what happens next (the other steps still run), and the run goes on.

When something has gone wrong and QuitLock is dealing with it, the lines that belong to it are marked as one **problem**, with a bar beside them, and a dump lists the problems first: `arm failed part-way` (undoing it), `removal not finished` (trying again) and `tampering with the window open` (closing the window).

```
┏ PROBLEM upkeep:step removal:removal not finished started
┃ upkeep:step removal:removal not finished trying again what is left of it
┃ upkeep:step removal:removal not finished:teardown started
┃ upkeep:step removal:removal not finished:teardown complete: device owner given up
┗ PROBLEM upkeep:step removal:removal not finished ended elapsed=112.9ms
```

Repeated warnings that could flood the log, such as Android refusing the foreground service, are written at most once a minute.

## Adding logs

Code that is new or changed logs as it is written, in enough detail that a saved log is enough to find a fault. Declare one logger at the top of the file, and add its nickname to the table above:

```kotlin
/** The developer log (docs/src/dev/debugging.md). */
private val trace = logger("Updater")
```

**Say what happened, and give the facts as fields.** Fields can be filtered and searched; values built into the message cannot. Log the decision and its reason. For a failure, pass the exception, and say what happens next with `then`:

```kotlin
trace.warn("update refused: older version", "theirs" to theirs, "ours" to ours)
trace.error("could not listen for adb", "socket" to name, "then" to "the next wake-up tries again", cause = e)
```

**Pick the Tracemark feature that fits:**

| For | Use |
|---|---|
| Work with parts | `trace.span("arm") { … }`. Every line inside carries its name, and its close line says how long it took |
| A step that may fail while the rest goes on | `trace.attempt("release $what", level = Level.Debug) { span -> … }`, with `span.recovered(e, "then" to "…")` in the `catch` |
| Dealing with a fault | `trace.problem("removal not finished") { … }`. Its lines get a bar, and a dump lists it first |
| Facts that every line needs | `trace.withFields("session" to id)` |
| A line that may repeat | `trace.atMostEvery(1.minutes, "fixed key")?.warn(…)`, or `trace.once("fixed key")?.…` |
| How often, or how long | A metric in `Meters.kt`: `Meters.upkeepTime.time { … }`, `Meters.bundlesRefused.inc()` |

**Logcat shows a span's name but not its fields.** The dump and the live stream show both. So the outcome of a piece of work also goes on a line of its own, and steps that differ have names that differ.

**Levels:**

| Level | For |
|---|---|
| Error | QuitLock could not do something it must |
| Warn | Something was wrong, and was handled |
| Info | Changes of state, decisions and their reasons. A release build logs from here up |
| Debug | Routine steps, screens and buttons, and a whole config |

**What must stay out** is under [What is logged](#what-is-logged). `redact` in `Logs.kt` writes `***` for fields named like a secret (`token`, `pin`, `password`, `secret`, `phrase`, `signature`, `payload`). It is a safety net for a mistake, not a way to log them: it checks field names only, never messages or exceptions.

**Logging never changes what the code does.** Building a field takes no lock of its own, does no slow work, saves nothing and cannot throw. For example, `DelayEngine.current()` saves a checkpoint of the countdown, so a log line must not call it.

**Test the lines that matter** with `captureLogs`, including that no secret or key is in them:

```kotlin
val records = captureLogs { processor.process(bytes) }
records.assertLogged(Level.Info, "bundle processed", "code" to "ok")
```

The desktop programs follow the same rules with `tracing`: fields rather than formatted text, and nothing from the list under [Desktop programs](#desktop-programs).

## Metrics

The app counts and times what it does since its process started. A dump shows them all from the first one used, and the live stream of a dev build sends them. They are declared in one file, `Meters.kt` in `android/core`, and a test holds the full list, so a new one is looked at before it ships. A name is fixed text, never made from an app, a site or a key.

| Metric | What it says |
|---|---|
| `upkeep.time_ms`, `upkeep.failed_steps` | How many upkeep runs, how long they took, and steps that threw |
| `self_check.time_ms`, `self_check.drift` | The same for self-checks, and settings found changed |
| `bundle.time_ms`, `bundles.accepted`, `bundles.refused` | Bundles checked, and with which result |
| `connection.time_ms`, `connections.refused`, `connections.requests` | Connections from a computer, those turned away, and requests answered |
| `dns.test_time_ms`, `dns.to_fallback`, `dns.to_primary` | Android's test of a DNS filter, and moves between the filter and its fallback |
| `apps.judged`, `apps.suspended` | How often the app rules looked at a new app or suspended one: counts only, no names |
| `group.sync_time_ms`, `group.syncs_failed` | Syncs with a group's own server: how long they took, and those that got no usable answer |
| `windows.opened` | Debugging windows opened |
| `failures.contained` | Failures that ended one connection or task only |

A `_ms` metric is shown as `upkeep.time_ms{count=12 mean=84.10 min=31.02 max=410.55}`.

## Reading the log live

Every build writes to Logcat. Dev builds log at Debug, release builds at Info.

Each line's Logcat tag is the logger's nickname (`core.SessionServer`, `Logs`), so filter by the app's process:

```sh
adb logcat --pid=$(adb shell pidof org.quitlock.dev)    # org.quitlock for a release build
```

## Dumps

A dump is one text file. It holds:

- **the app and the phone:** version, time, reason, the phone's model, Android version, language, free storage and memory, and battery level. No serial number, Android ID, account or list of apps;
- **the error**, with its stack trace, for a crash or a contained failure;
- **state:** what QuitLock was doing as of the last upkeep: lifecycle, build, debugging window, the waiting action and its time left, whether the fallback DNS filter is in use, how many apps are suspended, and what the self-check and upkeep found. `Core` keeps it ready as text, so writing a dump during a crash never waits for a lock;
- **the metrics** and **the most recent log records** (2000 from Debug up in a dev build, 1000 from Info up in a release build);
- **the threads**, with what each was doing.

Every build writes one:

- **On a crash.** Tracemark's handler runs first, then the crash record (`Crashes`), then Android's own. The crash record and the Recovery screen behave as before.
- **On a contained failure**, when a connection or task thread fails and only it ends (`Crashes.contained`). At most one a minute.
- **When asked.** Settings, **App**, **App log** saves a dump made then, followed by the crash and failure dumps already on the phone. Android's save dialog asks where.

Crash and failure dumps go to the app's own folder, `Android/data/<package>/files/Documents/tracemark/`. They are removed with the app, and writing one deletes all but the newest 5. From a computer:

```sh
adb pull /sdcard/Android/data/org.quitlock.dev/files/Documents/tracemark/   # org.quitlock for a release build
```

Whether `adb pull` can read `Android/data` on every Android version is a [manual check](manual-checks.md). **App log** works without it.

The developer tools screen has **Crash the app now**, which crashes the app on a background thread to test the crash dump. It isn't the main thread, so it doesn't count towards the main screen's crash loop.

## Live logs over the network (dev builds only)

A dev build can send its log to [tracemark-server](https://github.com/T342guy/tracemark#sending-logs-to-the-server-otlp) on a computer, using `tracemark-otlp`. It is the only network connection QuitLock's own code makes, and only a dev build has it. This is an owner decision of 2026-12-14, one of the named exceptions in [No third-party services](../design/invariants.md#no-third-party-services): the developer's computer is a peer, not a third party ([Decisions](decisions.md)).

1. On the computer, start the server so the phone can reach it:

   ```sh
   tracemark-server --host 0.0.0.0 --token <token>
   ```

2. On the phone, open Settings, **App**, **Open developer tools**, **Live logs**. Enter the computer's address (`http://192.168.1.20:4318`) and the token, then tap **Start**. **Status** shows the batches sent, failed and dropped.

To stay off the network, use USB: run `adb reverse tcp:4318 tcp:4318` and enter `http://127.0.0.1:4318`.

While it streams, a notification says "Sending the developer log to your computer": it keeps the app in the foreground, since Android freezes an app in the background and the stream with it ([platform facts](platform-facts.md), item 23). The app also sends a heartbeat every 5 seconds, so a quiet stream still shows it is alive. The address is kept, so the stream comes back after a crash or restart until you tap **Stop**. Sending never blocks the app: when the computer can't be reached, records are dropped and counted. Dev builds allow plain HTTP for this through `src/debug/res/xml/network_security_config.xml`.

### How it is kept out of release builds

- `tracemark-otlp` is a `debugImplementation` dependency of `android/app` only. The code that uses it (`LogStream`) is in `src/debug`.
- `scripts/check-invariants.sh` fails when `tracemark-otlp` is any other kind of dependency or is in `android/core`, when `LogStream` or `tracemark.otlp` appears outside `src/debug`, when the main manifest allows cleartext traffic, and when a built release APK contains `LogStream` or Tracemark's OTLP classes.

## Desktop programs

`quitlock` and `quitlock-gui` log with the [`tracing`](https://docs.rs/tracing) crate. `desktop/core/src/logging.rs` sets it up for both, and only QuitLock's own crates are logged. The window and D-Bus libraries also use `tracing`, and would bury the lines.

| Program | Where the log goes | Level |
|---|---|---|
| `quitlock` | The terminal (stderr), only when `QUITLOCK_LOG` is set | `QUITLOCK_LOG` |
| `quitlock-gui` | `quitlock-gui.log` in QuitLock's folder (`~/.config/quitlock/` on Linux, `%APPDATA%\quitlock\` on Windows), replaced at each start. Also the terminal when `QUITLOCK_LOG` is set | Info, or `QUITLOCK_LOG` |

`QUITLOCK_LOG` takes `error`, `warn`, `info`, `debug` or `trace`. Any other value means `debug`; `off` or `0` means no log. For a bug report:

```sh
QUITLOCK_LOG=debug quitlock status          # Linux, or in Git Bash
$env:QUITLOCK_LOG="debug"; quitlock status  # Windows PowerShell
```

The desktop app keeps a file because on Windows it has no terminal.

**What is logged:** connecting (the transport tried, adb's subcommands and exit codes, the USB accessory switch, how long each took), the phone's hello (app version, build, state, mode, never the device ID), each request and bundle (type, size, result code, the signer's fingerprint), GitHub requests (the URL and status, never a token), keys made, unlocked and imported (by fingerprint), and failures.

**What never is:** a key, PIN, password or recovery phrase, a signature, a bundle's payload, the config's lists, a token, or names a person chose (key names, paths in their home folder). A test in `logging.rs` (`secrets_never_reach_the_log`) makes, unlocks and signs with a key while logging at Trace, and checks that the PIN, the phrase, the secret key and the signature are absent. Before attaching a log to an issue, read it through and take out key fingerprints if you would rather not share them. The issue forms say the same for any output.

A connection that keeps failing is logged once per reason, not at every retry.
