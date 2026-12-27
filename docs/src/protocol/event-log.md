---
title: "Event log"
description: "The phone's event log as a connection carries it: canonical JSON lines, each chained to the one before by SHA-256, and what each kind of entry holds."
---

The answer to `{"op":"log","from":<n>}` is `{"entries":[<line>,...],"next":<n>}`: entries whose `i` is at least `from`, oldest first, each the exact stored line as a JSON string. `next` is present when there is more; ask again with `from` set to it. A missing `from` means 0. A page is at most about 256 KiB.

Each line is [canonical JSON](bundles.md#canonical-json):

```
{"data":{"code":"ok","effect":"delayed","type":"config","via":"session"},"i":41,"kind":"bundle","prev":"9f2c…","t":1800000000000}
```

| Key | Meaning |
|---|---|
| `i` | Entry number, from 0, never reused. The phone keeps the newest 5000 entries, so the first line received may not be entry 0. |
| `t` | The phone's wall clock, Unix milliseconds. |
| `kind` | What happened; see below. |
| `prev` | SHA-256, as 64 hex characters, of the previous entry's line exactly as stored; 64 zeros for entry 0. |
| `data` | An object, by kind. |

A reader checks that each line's `prev` is the SHA-256 of the line before it and that `i` goes up by one; for entry 0, that `prev` is all zeros. It hashes the received string, never a re-encoding. The chain makes later edits, removals and reordering visible; it is not signed, and is read over an unsigned connection.

| `kind` | `data` |
|---|---|
| `arm` | `dns_host`, `delay_tier` |
| `disarm` | `how`: `exit`, `dev_removal` (a dev build, removed at once), `dev_disarm` (a dev build, disarmed at once with its setup kept; no `teardown` follows) |
| `tester_mode` | `step`: `on` or `off`. A dev build's tester mode was switched ([Building](../dev/building.md#tester-mode)). |
| `teardown` | `private_dns_left`: the host Private DNS is still set to, only when it could not be set back to automatic |
| `state` | `step`: `restored` (the backup copy was used) or `damaged` (salvaged; see [Damaged state](../design/authorisation.md#damaged-state-on-the-phone)); `fields`: the stored values that could not be read |
| `upkeep_error` | `errors`: a list of strings, one for each step of the background check (`due`, `removal`, `removed`, `dns_fallback`, `self_check`, `update`) that threw. Written only when the list changes. |
| `teardown_failed` | `failed`: a list of strings, one for each step that did not take. Device owner is kept, and the phone tries again; written again only when the failures change. |
| `removal_abandoned` | `why`: `enrolled`. A removal that had not finished was dropped because keys were enrolled again; without this the next background check would finish it and wipe the new enrolment. |
| `debug_window_open` | `limit_ms`. USB debugging was allowed on the phone ([Connecting](../design/connecting.md#the-debugging-window)). |
| `debug_window_close` | `reason` (`time_limit`, `turned_off`, `tamper`, `app_stopped`, `error`), `open_ms`. `error`: something failed while the window was opening, so it was closed at once. `app_stopped`: the app's process ended with the window open and this entry was written when it next started. |
| `session_open`, `session_close` | Written by dev builds from before 1.0.0-rc1, which had sessions; `session_close` has a `reason` and `open_ms` like `debug_window_close`. Readers still show them. |
| `tamper` | `what`: a list of codes, one for each change against policy found while a debugging window was open; `package` for `adb_install`. Codes: `proxy`, `private_dns`, `restrictions`, `auto_time`, `uninstall_block`, `wireless_debugging`, `background_restricted`, `battery_optimized`, `job_cancelled`, `app_unsuspended`, `adb_install`. Always followed by a `debug_window_close` (in older logs, `session_close`) with reason `tamper`. A reader shows a code it does not know as it is. |
| `bundle` | `type` (as the bundle claims, or `unreadable`), `via` (`session` for a connection, `file`, or `group` from versions after 1.0.0-rc4, for one a [group's own server](group-server.md) carried and the owner accepted on the phone), `code` ([Acceptance](verification.md#acceptance)), `effect` when `ok`; `at_once: true` for a loosening action that enough partners let apply at once |
| `pending_start` | `kind` (as in the [status response](sessions.md#status-response)), `delay_ms` |
| `pending_cancel`, `pending_done` | `kind` |
| `config` | `config`: the whole config now in force |
| `keys` | `reason` (`enrolment`, `re_pair`, `key_add`, `key_remove`, `partner_remove`), `owner_key_ids`, `partner_key_ids` if any. Logs written by dev builds from before 1.0.0-rc1 may have `partner_key_id`, a single key ID; readers still show it. |
| `rule` | `rule`: the partners' rule now in force ([The partners' rule](verification.md#the-partners-rule)), written when it is set at enrolment or changed |
| `waiting` | `step` (`started`, `approved`, `completed`, `cancelled`, `expired`, `dropped`), `type`; `role` and `via` (`phone`, `tap` or `signature`) for `approved`, `with: "screen_lock"` when the phone's [screen lock](../design/authorisation.md#the-screen-lock) stood in for the owner's phone secret (from versions after 1.0.0-rc4), and `key_id` for a partner's signature; `code` for `dropped`: a result code, or `re_pair` when a new key was paired |
| `group` | `step`: `asked` (to join a [group](group-server.md)), `joined` (a leader accepted the phone), `left`, `ended` (the group declined or removed the phone), `lost` (what the phone had stored about the group was damaged, so it is in none), `accepted` or `declined` (something the group sent); `item` for `accepted` and `declined`: `add_leader`, `suggestion` or `log_request`. No names: neither the group's nor anyone's in it. From versions after 1.0.0-rc4. |
| `phone_secret` | `role`, `step` (`set` or `changed`, from a `phone_secret` bundle; `removed` on the phone), `kind` (`pin` or `password`) for `set` and `changed`. Never the secret or its hash. Older phones also wrote the steps `allowed` and `cleared`, and `screen_lock` as the `kind`. |
| `screen_lock` | `step`: `on` or `off`, when the phone's [screen lock](../design/authorisation.md#the-screen-lock) starts or stops standing in for the owner's phone secret; `why` for `off`: `turned_off` (on the phone), `secret` (the phone secret was replaced or removed) or `lock_removed` (the phone's screen lock was). A re-pair writes none. From versions after 1.0.0-rc4. |
| `wifi` | `step`: `on` or `off`, when the phone's own switch for [Wi-Fi](wifi.md) is turned on or off. A config that moves it writes its `config` entry instead. From versions after 1.0.0-rc5. |
| `phone_secret_wrong` | `role`, `failures` (the count so far), `wait_ms` before the next try |
| `partner_ready` | `step` (`ready`, `stopped`, `expired`) |
| `re_pair` | `step`: `ready` or `cancelled` |
| `self_check` | `problems`: a list of strings, empty when problems found earlier have cleared. Written only when the list changes. |
| `dns_migration` | `from`, `to` and `fallback`: the hosts; `countdown`: `true` when a config change counting down was moved too. Written once, at the first start of a version after 1.0.0-rc2, on a phone whose config used CleanBrowsing's Family filter ([Decisions](../dev/decisions.md#moving-phones-to-the-new-filters-2026-12-20)). |
| `dns_fallback` | `step`: `on` (Private DNS moved to the fallback filter) or `off` (back to the DNS filter); `host`, the host now set; `why`: `no_answer` (the DNS filter did not answer), `answers` (it answers again) or `fallback_no_help` (the fallback did not answer either). See [Enforcement](../design/enforcement.md#the-fallback-filter). |
| `app` | `package`, `step` (`suspended`, `resuspended`, `released`), `reason` (`blocklist`, `standard_blocklist` from versions after 1.0.0-rc2, `browser`, `vpn` from versions after 1.0.0-rc4, `untrusted_source`, `needs_approval`) unless released |
| `update` | `step` (`installing`, `installed`, `failed`, `outside`), `version`, `error` when failed. `installed` and `outside` are written at the first start as a new version: `installed` when QuitLock's own update path was installing that version, `outside` when it came another way, such as `adb install -r` while USB debugging was allowed, which skips the update delay |

Entries that follow from a bundle (`pending_start`, `config`, `keys`) come after its `bundle` entry. A reader shows kinds it does not know rather than rejecting the log.
