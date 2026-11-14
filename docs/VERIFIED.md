# Verified platform facts

`QUITLOCK_SPEC.md` section 16 lists assumptions that must be checked against current Android and Chrome documentation before the code relies on them. This file records the result for each: what was checked, where, when, and what was found.

Nothing below is relied on by the code yet. Each item is checked in the milestone that first depends on it.

| # | Assumption | Needed by milestone | Status |
|---|---|---|---|
| 1 | `clearDeviceOwnerApp` still works for a non-test device owner | 1 | Not yet checked |
| 2 | Chrome policy names, types and Android support | 4 | Not yet checked |
| 3 | How to learn about new installs reliably | 6 | Not yet checked |
| 4 | Package visibility for listing apps and resolving browser intents | 6 | Not yet checked |
| 5 | Installer-source API per API level; Play and F-Droid package names; adb installs | 6 | Not yet checked |
| 6 | Device owner can install an APK without a user prompt | 9 | Not yet checked |
| 7 | `DISALLOW_CONFIG_VPN` stops installed VPN apps connecting | 4 | Not yet checked |
| 8 | Automatic-time API at API 29 versus 30 and later | 4 | Not yet checked |
| 9 | API level of the Private Space restriction | 4 | Not yet checked |
| 10 | Ed25519 verification library for Android API 29 and later | 2 | Not yet checked |
| 11 | Output formats of `dumpsys account`, `pm list users`, `dumpsys device_policy` | 7 | Not yet checked |
| 12 | Private DNS call with unaffiliated users or profiles; result codes | 1 | Not yet checked |
| 13 | Device owner can toggle adb with no developer-options step | 3 | Not yet checked |
| 14 | adb authorisation survives adb being switched off and on | 3 | Not yet checked |
| 15 | App-local socket reachable through adb forwarding; peer is checkable as shell | 3 | Not yet checked |
| 16 | What an adb shell can change against a device owner | 3, 9 | Not yet checked |
| 17 | Where adb can push a file the system file picker can see | 3 | Not yet checked |

## Findings

None yet.
