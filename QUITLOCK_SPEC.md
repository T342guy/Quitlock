# QuitLock: build specification

QuitLock is an open-source (GPLv3) commitment tool for people quitting porn. An Android app, provisioned as device owner, blocks most adult content and makes its own removal slow. A desktop CLI (Linux and Windows) sets it up and authorises changes over a USB cable.

This document is the brief for building it. It records decisions already made, the rules that must not be broken, and a build order.

---

## 0. How to work from this document

- Build in the milestone order in section 15. Each milestone ends with passing tests and a short entry in `docs/PROGRESS.md`.
- Section 2 lists invariants. If a task seems to require breaking one, stop and ask instead of working around it.
- Section 16 lists platform facts this spec assumes but has not verified. Check each against current Android and Chrome documentation before relying on it, and record what you found in `docs/VERIFIED.md`.
- Section 18 lists decisions still open. Use the stated default and flag it; do not silently pick something else.
- Never commit keys, keystores or secrets. The Android app holds the `INTERNET` permission for one platform call only (see invariant 4); never add networking code or another network permission.
- Prefer small commits, one concern each.

---

## 1. What it does

| Part | Language | Role |
|---|---|---|
| Android app | Kotlin | Device owner. Applies and enforces policy. Shows status and countdowns. |
| CLI (`quitlock`) | Rust | Provisioning assistant, key management, sending signed changes to the phone. |
| Session | Live USB link | The normal way the CLI talks to an armed phone. Opened from the phone, carried over the USB accessory, or over adb where that does not work. |
| Bundle | Command | Every change is a bundle, whether it arrives over a session or as an imported file. It is signed on a computer, approved on the phone with a PIN or password, or both (section 6). |

There is no server and no network protocol. Everything goes over the USB cable. The one exception is on the computer: `quitlock update --github` downloads a release APK from the project's GitHub releases. The phone never contacts anything, and a downloaded APK goes through the same signed, delayed update path as any other. *(Amended 2026-11-15 at the owner's request; this line originally ruled out any network use.)*

The user should never have to think about bundles. They run a command, tap Connect on the phone, and the change is sent. Files are a fallback.

The threat model is the user themselves during an urge, holding both the phone and the PC. The tool does not try to be unbreakable. It tries to make every way out slow, visible and deliberate.

---

## 2. Invariants

These hold in every mode and every build that is not a dev build.

1. **Loosening is always delayed; tightening is immediate.** Any change that weakens protection waits out the current delay tier on the phone. The delay starts when the phone accepts the bundle, not when the bundle was created.
2. **The holder of the phone can always get out.** "Pair a new key", started on the phone with no key, exists in every mode including partner mode, and a newly paired key can always send a signed exit, which waits out the config tier. Nothing may remove either. *(Amended 2026-11-15 at the owner's request: this invariant originally required a keyless exit started on the phone. The owner chose to drop it in favour of re-pairing plus the CLI's signed exit, which in solo mode gives the same total delay with one way out instead of two.)*
3. **No stealth.** The app is always visible in the launcher, always shows whether it is armed, and always shows any running countdown.
4. **No monitoring.** The app never records, stores or transmits what the user browses or which apps they use. The manifest requests `INTERNET` for one reason only: the platform's Private DNS call (section 5.1) tests the resolver from inside the app and fails without it. The app's own code opens no network connection. CI enforces this with an exact list of allowed permissions and a check that no networking code is present. *(Amended 2026-11-14: this invariant originally forbade `INTERNET` outright, which made the section 5.1 call impossible; see `docs/VERIFIED.md`, item 12.)*
5. **Release builds contain no instant-removal code.** That code lives only in the debug source set.
6. **Nothing is enforced until the user arms it.** Before arming, removal is instant.
7. **Shortening the delay is itself a loosening change** and waits out the old delay.
8. **Signatures are checked over the exact bytes received.** Never re-serialise a payload before verifying.
9. **Every signed command is bound to one device, carries a sequence number and expires.** Replays and cross-device reuse are rejected.
10. **App updates are a loosening change.** No automatic or silent self-update outside the bundle path.
11. **Teardown reverses everything** before device owner status is cleared.
12. **Security never depends on the transport.** A bundle is verified the same way however it arrives. The session channel is treated as untrusted.
13. **While armed, adb is on only during a session the user opened on the phone with USB debugging.** A plain Connect to PC uses the USB accessory and leaves adb off. Sessions have a hard time limit, end with a self-check and are logged. *(Amended 2026-11-17, milestone 12: sessions over the USB accessory.)*

---

## 3. Repository layout

```
quitlock/
  android/            Gradle project, Kotlin app
    app/src/main/     shared code
    app/src/debug/    dev-only code (instant removal)
    app/src/release/  release-only stubs
  cli/                Cargo project, the `quitlock` binary
  protocol/
    SPEC.md           bundle and session formats (normative)
    vectors/          shared test vectors, read by both test suites
  docs/
    PROGRESS.md
    VERIFIED.md
    THREAT_MODEL.md
    UNINSTALL.md
  .github/workflows/
  LICENSE             GPLv3
  README.md
```

The shared test vectors matter: the Rust code creates bundles and the Kotlin code verifies them, so both must agree byte for byte. Every bundle type gets valid and invalid vectors (bad signature, wrong device, stale sequence, expired, unknown key).

---

## 4. Lifecycle

| State | Meaning | Removal |
|---|---|---|
| NOT_OWNER | App installed, not device owner | Normal uninstall |
| UNARMED | Device owner, keys and config may be enrolled, nothing enforced | Instant, from the app |
| ARMED | Policies enforced | Delayed exit only |
| ARMED + pending | A loosening action is counting down | Cancel is instant |

Arming happens on the phone. The Arm button is enabled only when an owner key and a config are enrolled. It shows a summary of what will be enforced and the delay tier, and requires a typed confirmation.

---

## 5. Enforcement on Android

Minimum SDK 29 (Android 10). Target the current SDK.

### 5.1 DNS

- Set Private DNS with `DevicePolicyManager.setGlobalPrivateDnsModeSpecifiedHost`. Call it off the main thread and check the result code.
- Lock it with `UserManager.DISALLOW_CONFIG_PRIVATE_DNS`.
- Default host: `family-filter-dns.cleanbrowsing.org` (adult content blocked, SafeSearch enforced). The host is a config field. Changing it is a loosening change.
- The call tests the resolver before accepting the host, so arming needs the phone to be online and refuses a host that does not serve DNS over TLS.
- When the self-check has to restore a DNS setting that drifted and that test fails (no network, DNS over TLS blocked), write the Private DNS settings directly with `setGlobalSetting` instead, without the test. The filter must come back even offline.
- This fails closed. On a network that blocks DNS over TLS the phone has no name resolution. Document this in the README; do not add a fallback to unfiltered DNS.

### 5.2 User restrictions applied at arm

| Restriction | Purpose |
|---|---|
| `DISALLOW_CONFIG_PRIVATE_DNS` | Lock DNS |
| `DISALLOW_CONFIG_VPN` | Stop VPN bypass |
| `DISALLOW_DEBUGGING_FEATURES` | Keep adb off outside sessions (section 9) |
| `DISALLOW_SAFE_BOOT` | Stop safe-mode bypass |
| `DISALLOW_FACTORY_RESET` | Close the Settings reset path |
| `DISALLOW_NETWORK_RESET` | Stop network settings reset |
| `DISALLOW_ADD_USER` | Stop a clean secondary user |
| `DISALLOW_ADD_MANAGED_PROFILE` | Stop a work profile |
| `DISALLOW_ADD_PRIVATE_PROFILE` | Stop Private Space, where the API level has it |
| `DISALLOW_CONFIG_DATE_TIME` | Protect the countdown clock |

Also: `setUninstallBlocked` on QuitLock itself, and force automatic time on.

Do not set `DISALLOW_INSTALL_UNKNOWN_SOURCES` (it would block F-Droid; app rules in 5.4 replace it) or `DISALLOW_USB_FILE_TRANSFER` (the file fallback needs it).

### 5.3 Chrome

Chrome is the one managed browser in v1. Arming refuses if Chrome is not installed.

Push managed configuration with `setApplicationRestrictions`:

- Incognito disabled
- SafeSearch forced
- Chrome's own DNS-over-HTTPS turned off, so it uses system DNS
- URL blocklist and allowlist from config

Domain lists apply inside Chrome only. An allowlist entry cannot unblock a domain the DNS provider blocks. Say so in the CLI help and the README.

### 5.4 App rules

Checked on every package install, on boot and on a timer.

| Config field | Effect |
|---|---|
| `install_policy = "open"` | No install-source check |
| `install_policy = "trusted_installers"` (default) | Apps from other sources are suspended until approved |
| `install_policy = "approval_required"` | Every new app is suspended until approved |
| `trusted_installers` | Default: Play Store and F-Droid |
| `blocklist` | Always suspended |
| `allowlist` | Approved apps |
| `browser_allowlist` | Browsers exempt from automatic suspension |

Browser detection: any newly installed app that can open `http` or `https` links as a browser is suspended unless it is Chrome or on `browser_allowlist`. This runs regardless of install policy.

Apps installed through adb count as coming from an untrusted source.

Suspend with `setPackagesSuspended`. Some system packages cannot be suspended; log the failures and show them in status.

Updates to an already approved app are not re-checked.

### 5.5 Self-check

Run on boot, on app open, on a periodic job and at the end of every session. Verify every policy in 5.1 to 5.4 is still in place and re-apply any that is not. Also:

- Clear any global HTTP proxy.
- If armed and no session is open, make sure adb is off and the debugging restriction is applied. This covers the app being killed in the middle of a session.

Show failures prominently in the status screen and write them to the event log.

### 5.6 Teardown

In order: unsuspend everything QuitLock suspended, clear Chrome's managed configuration, return Private DNS to automatic, clear every user restriction, lift the uninstall block, then clear device owner. Only then offer to uninstall.

Teardown must be safe to re-run if interrupted.

---

## 6. Keys, modes and authorisation

- Keys are Ed25519. The phone stores public keys only.
- A key is identified by the SHA-256 of its public key. People compare keys by their **fingerprint**: the first 8 bytes of the key ID as four groups of four uppercase hex digits (`A1B2 C3D4 E5F6 0718`).
- **Solo mode:** one or more owner keys.
- **Partner mode:** active while a partner exists (below).

### People and approvals

There are two roles, **owner** and **partner**. A person in either role can approve in two ways, and may set up either or both:

| Way | What it is | Where it is used |
|---|---|---|
| **Key** | An Ed25519 key kept by the CLI on that person's own computer, in a file unlocked by a PIN or a password | Signs bundles on the computer |
| **Phone secret** | A PIN or a password set on the phone, stored there only as a slow hash | Typed on the phone to approve a change waiting there |

- The owner always has at least one owner key (enrolment needs one) and may add one owner phone secret.
- A **partner exists** while there is a partner key, a partner phone secret, or both. One partner at most, with at most one key and one phone secret.
- The phone knows whose phone secret is whose. An owner phone secret never counts as the partner's approval, and the reverse.
- "Owner approval" below means a valid owner signature, or the owner phone secret typed on the phone. "Partner approval" likewise. Neither way skips or shortens a delay.

| Action | Solo | Partner mode | Delay |
|---|---|---|---|
| Tightening config change | Owner | Owner | None |
| Loosening config change | Owner | Owner and partner | Config tier |
| App update | Owner | Owner and partner | Config tier |
| Add another owner key | Owner | Owner and partner | Config tier |
| Remove an owner key (not the last) | Owner | Owner and partner | Config tier |
| Add a partner (no partner yet) | Owner, or a tap on the phone (see "Becoming a partner") | n/a | None |
| Give the partner a second way (a key, or a phone secret) | n/a | Partner | None |
| Remove the partner | n/a | Owner and partner | Config tier |
| Exit | Owner | Owner and partner | Config tier |
| Set the owner phone secret, when there is none | On the phone, no approval | Same | None |
| Change or remove a phone secret | That person's current phone secret | Same | None |
| Replace a forgotten phone secret | A key of that role (`phone_secret_allow`) | Same | None |
| Pair a new key (on phone) | Nothing | Nothing | None in solo mode; partner mode: re-pair delay |
| Cancel a pending action or a waiting change (on phone) | Nothing | Nothing | Instant |
| Open a session (on phone) | Nothing | Nothing | Instant |

Re-pair delay (partner mode only): the longer of the config tier and 72 hours. Without it the owner could drop the partner at once.

### Phone secrets

- A **PIN** is at least 6 digits; a **password** is at least 8 characters. Each person picks one for their phone secret.
- The phone stores only an Argon2id hash with its salt and parameters, in the app's private storage. Nothing else on the phone, and nothing sent to a computer, contains the secret or the hash.
- **Wrong guesses slow down, never wipe.** Five wrong tries are free; after that each try waits 30 seconds, doubling each time, at most one hour. The count survives a restart and reboot, and the wait is measured by the countdown clock rules (section 7), so changing the clock earns nothing. A right answer resets the count. Wiping on failure is ruled out, because guessing wrong on purpose would then remove the partner.
- **The screen that asks for a phone secret** uses QuitLock's own keypad and keyboard, never the system's input method, so a keyboard app cannot record it. It blocks screenshots and screen recording, ignores touches while another app draws over it, and hides its keys from accessibility services. *(Hiding keys from accessibility services also hides them from screen readers. That is a known limit of v1.)*
- **The owner may use the phone's own screen lock instead** of a separate owner PIN, where the phone has one: QuitLock asks Android to confirm it. The partner cannot, because the owner knows that screen lock.
- On the computer, a key file may be unlocked by a PIN of at least 8 digits or a password of at least 10 characters. Choosing a PIN shows a plain warning: anyone who copies the file can try every PIN offline, which a password resists far better. Existing key files are not affected.

### Waiting changes

A change that still lacks an approval waits on the phone instead of being refused:

- The phone holds **at most one waiting change**. It shows what the change does, in plain words, who has approved it and who still needs to, its expiry, and a Cancel button. Its countdown, if it has one, has not started.
- A bundle waits when it passes every acceptance check except the approvals. It may have been signed by the owner only, or by nobody (a **draft**, to be approved on the phone).
- Missing approvals can arrive in any order and any way: a phone secret typed on the phone, the same bundle sent again with more signatures (over a session or as a file), or a signature added by `quitlock partner review` over a session.
- When the last approval arrives, the change is accepted as if it had arrived then: a tightening change applies, a loosening one starts its countdown. If a countdown is already running, the change keeps waiting and the phone says why.
- A waiting change does not consume the sequence number, and a newer bundle accepted meanwhile does not spoil it. It is checked again in full when it completes, except for the sequence number: a config that names the config it replaces is dropped if that config has changed since.
- A waiting change is dropped when it expires, when it is cancelled, after a re-pair, and at teardown. Each step is in the event log.

The owner can also start a change on the phone. **Request exit** is the one such change: it needs the owner phone secret, and in partner mode it then waits for the partner. No config editing happens on the phone.

### Becoming a partner

Each way gives the phone a partner at once, since adding a partner tightens protection. A partner's new key must also sign the bundle that adds it, which proves the partner holds it.

| How | Steps |
|---|---|
| **PIN or password on the phone** | On the phone: Add a partner, then Set a PIN or password. The partner types it there in private. |
| **CLI, in person** | On the phone: Add a partner, then Use a computer. The phone waits 10 minutes for a partner key. The phone is plugged into the partner's computer, a session is opened, and the partner runs `quitlock partner join`. Their CLI creates the key and sends it. The phone and the partner's CLI show the same fingerprint, and the owner confirms on the phone: with the owner phone secret if there is one, otherwise with a tap. |
| **CLI, remote** | The owner runs `quitlock partner invite`, which writes an invite file naming the phone, and sends it to the partner. The partner runs `quitlock partner join <invite>`, which creates their key and writes a reply file, and sends that back. The owner runs `quitlock partner accept <reply>`, which adds the owner's signature and sends it. Both sides then compare fingerprints over a call. |

A remote partner cannot see the phone. If the owner wanted to, they could enrol a second key of their own as the "partner" and read out its fingerprint. Checking the phone in person once is the only proof the partner has; the README says so.

A partner who already exists can add a second way in person: a key, with `quitlock partner join` approved by their phone secret on the phone; or a phone secret, after signing `quitlock phone-secret allow --partner` with their key, which lets them set one on the phone within 10 minutes. They sign that only while they are with the phone, since whoever holds the phone in those 10 minutes could set it.

### Partner approvals, three ways

| | Where the partner is | What they use | How it reaches the phone |
|---|---|---|---|
| **On the phone** | With the phone | Their phone secret | Typed on the phone |
| **In person, CLI** | With the phone | Their computer | The phone is plugged into their computer; `quitlock partner review` fetches the waiting change, shows it, signs it and sends the signature back |
| **Remote, CLI** | Anywhere | Their computer | A file: the owner sends it, the partner runs `quitlock partner sign <file>`, sends it back, and the owner sends it to the phone with `quitlock send` or imports it on the phone |

### Lost keys and forgotten secrets

- A forgotten phone secret, with a key of the same role: `quitlock phone-secret allow` signed by that key clears it and lets a new one be set on the phone within 10 minutes.
- A forgotten owner phone secret, with no other way: the owner still has their key; nothing is lost.
- A partner with no way left (lost key, forgotten phone secret): "Pair a new key", which in partner mode waits the re-pair delay.
- A re-pair replaces every key and clears both phone secrets, so a new enrolment starts clean. It does not unlock anything the old keys could not: loosening still waits.

"Pair a new key" exists for a lost key, or to move to a new one. From then (after the re-pair delay, in partner mode) the phone accepts one new enrolment bundle, which replaces every key; the old keys keep working until it arrives, and the user can stop waiting at any time. Policies stay enforced throughout. While armed, that enrolment must carry the config in force or a tightening of it, so a new key gains nothing a lost one did not have: everything loosening it signs still waits out the delay. Re-pairing in solo mode needs no wait, so that making changes is never slowed by it.

*(Amended 2026-11-15 at the owner's request: this section originally had a keyless exit and a keyless "replace all keys" that both waited a keyless delay, and no signed exit in solo mode.)*

*(Amended 2026-11-15 at the owner's request, milestone 9: phone secrets for both people, waiting changes on the phone, three ways for a partner to join and to approve, recovery phrases. Before this, approval meant a signature only, and a half-signed bundle lived only in a file on the owner's computer.)*

### What counts as tightening

A config bundle is tightening only if every difference from the current config is one of:

- An entry added to `apps.blocklist` or `chrome.url_blocklist`
- An entry removed from `apps.allowlist`, `apps.browser_allowlist`, `apps.trusted_installers` or `chrome.url_allowlist`
- The delay tier raised
- `install_policy` moved toward stricter (`open` < `trusted_installers` < `approval_required`)
- A Chrome safety flag turned on

Anything else, including a DNS host change or an unrecognised field, makes the whole bundle loosening. The classifier must default to loosening when unsure. Test it heavily; a bug here is a bypass.

---

## 7. Delays and the clock

| Tier | Duration |
|---|---|
| `short` | 3 hours |
| `medium` | 12 hours |
| `long` | 24 hours |
| `very_long` | 72 hours |

Rules:

- One pending loosening action at a time. A second one arriving while one is pending is refused with a clear message.
- A pending action keeps the deadline it started with, even if the tier later changes.
- Countdowns survive reboot.
- Within one boot, credit progress from the monotonic clock only. Across a reboot, credit the wall-clock difference, never less than zero. A wall-clock jump within a boot earns nothing.
- Put the countdown logic behind a clock interface so tests can drive it with a fake clock.

---

## 8. Bundles

The normative format goes in `protocol/SPEC.md`. Requirements:

- **Envelope:** the payload bytes, plus a list of signatures, each with a key ID.
- **Signed data:** a fixed domain-separation prefix followed by the exact payload bytes.
- **Payload fields:** format version, type, device ID, sequence number, expiry time, body.
- **Sequence number:** the creation time in Unix milliseconds. The phone rejects anything not greater than the last accepted value. Using time means the CLI needs no saved state, so a restored key works on a fresh desktop.
- **Device ID:** random, created by the CLI at enrolment and adopted by the phone.

| Type | Body |
|---|---|
| `enrol` | Device ID, owner public keys, optional partner public key, initial config. Accepted only when UNARMED with no keys, or after "Pair a new key" on the phone; while armed, a re-pair's config must not loosen. |
| `config` | Full replacement config, and optionally the config it replaces: then accepted only while that is the config in force, so a partner approving it sees exactly what changes *(added 2026-11-15, milestone 8)* |
| `update` | SHA-256 and size of the new APK. The APK follows the bundle and is checked against the hash. |
| `key_add` | Public key and role. A partner key must also be signed by itself. |
| `key_remove` | Public key; owner keys only *(the partner is removed with `partner_remove`, amended 2026-11-15, milestone 9)* |
| `partner_remove` | None. Removes the partner: key and phone secret. |
| `phone_secret_allow` | Role. Signed by a key of that role, it clears that role's phone secret and lets a new one be set on the phone within 10 minutes. |
| `exit` | None |

A bundle with no signature is a **draft**: it can only wait on the phone for approval there (section 6). An `enrol` always needs signatures.

A bundle is handled identically whether it arrives over a session or by file import. Write one acceptance path and feed both transports into it.

### CLI key files

- Private key encrypted with XChaCha20-Poly1305.
- Encryption key derived from the passphrase with Argon2id. Store salt, nonce and Argon2 parameters in the file header so parameters can be raised later.
- `key export` and `key import` move this encrypted file. The plaintext key never touches disk.
- **Recovery phrase.** The 32-byte seed is also shown once, when a key is created, as 24 words (the BIP-39 English word list, with its checksum; the words encode the seed itself, not a derived one). `quitlock key restore` rebuilds the key file from the words on any computer, under a new PIN or password; `quitlock key phrase` shows the words again after unlocking. The words are the key: anyone who has them can sign as that person. *(Added 2026-11-15, milestone 9.)*
- The file is unlocked by a PIN or a password, with the rules in section 6.

### Event log

Append-only, each entry carrying the hash of the previous one. Records sessions (start, end, what was received, any tamper event), bundles accepted and rejected with reason, countdown start, cancel and completion, each config put into force (in full, so the history shows exactly what changed), enrolled keys by key ID, re-pairs, waiting changes and each approval given on the phone, phone secrets set, changed or removed (never the secret), wrong phone secrets and lockouts, self-check failures, apps the app rules suspended or released (package name and rule), app updates, arm and teardown. It records nothing about browsing or app use: an app appears only when QuitLock itself acts on it. The phone keeps the newest 5000 entries. `quitlock log pull` fetches it and checks the chain; the phone's screen shows the latest entries. *(Extended 2026-11-15 at the owner's request, as a change history the CLI can fetch; brought forward from milestone 9.)*

---

## 9. Sessions and transport

A session is a short, user-opened USB link between the CLI and the app. It is the default way to reach an armed phone.

It has two transports (protocol/SPEC.md section 8.1):

- **The USB accessory** (Android Open Accessory). The CLI switches the phone into accessory mode and talks to the app directly over USB. No adb is involved, so an armed phone keeps adb off. This is the default on Linux.
- **adb**, for computers that cannot use the accessory: Windows, whose own MTP driver holds the phone and blocks the switch, and any phone where the accessory does not work.

### Opening

1. The user taps **Connect to PC** in the app, or, on an armed phone, **Connect with USB debugging**. A session cannot be opened from the PC.
2. The app starts the session timer and offers both transports. It opens the CLI's accessory if one is attached (asking the user for permission the first time, unless they chose QuitLock with "Always" when Android offered it), and listens on a local socket. Only for Connect with USB debugging on an armed phone does it lift the debugging restriction and turn adb on; unarmed and in dev builds adb is on anyway.
3. The CLI switches the phone to accessory mode and sends a sync record, or, over adb, forwards a local port to the socket and connects. The first connection serves the session; the other is refused.
4. Over adb the app accepts connections only from the adb shell user. Either way it then sends a hello: protocol version, app version, build type, device ID, state, mode and last accepted sequence number.

When the CLI needs a session and none is open, it prints one instruction ("On the phone, open QuitLock and tap Connect to PC") and waits. `--transport usb|adb` restricts it to one transport; the default tries the accessory (Linux only) and adb together.

### During

- The CLI sends bundles. The app verifies and applies or queues them exactly as for an imported file.
- Read-only requests (status, active config, event log) need no signature.
- The app watches for tampering during every armed session: changes to the global proxy and new package installs at minimum. On detection it ends the session at once and logs it. It matters most while adb is on.

### Closing

A session ends when the CLI finishes, the cable is unplugged, the user taps Disconnect, or the time limit (5 minutes) runs out. On close the app stops listening, turns adb off if it was on, re-applies the debugging restriction, runs the full self-check and writes the session to the event log, with whether adb was on. The accessory stays open, ignored, until the cable goes.

In UNARMED state and in dev builds adb is already on, so the app skips the toggling but uses the same Connect flow.

### What a session exposes

Over the USB accessory, a session exposes only the session protocol: read-only requests and signed bundles, as for an imported file. Any USB host the phone is plugged into can use it while the session is open, so it can read status, config and the event log; it cannot change anything without a signature.

While a session opened with USB debugging is open, the user has an adb shell. This is a deliberate trade for computers that cannot use the accessory. The design limits it:

- Sessions are short and can only be opened by hand on the phone.
- Apps installed over adb are treated as untrusted (5.4).
- The self-check after every session reverts drift (5.5).
- Every session is in the event log, so a partner can see how often one was opened.

State this plainly in the README and the threat model.

### File fallback

Every CLI command that sends something accepts `--to-file <path>`, which writes the signed bundle instead of sending it. The user copies it to the phone over USB file transfer and uses Import in the app (system file picker, no storage permission). Use this when neither transport works on the PC.

---

## 10. Phone UI

Deliberately small:

- Status: state, mode, delay tier, DNS host, any self-check failures
- Pending action with countdown and a Cancel button
- Connect to PC, with a visible session timer and a Disconnect button
- Arm (UNARMED only)
- Pair a new key (no key needed; see section 6), and the instruction to use `quitlock exit request` to leave
- A waiting change (section 6): what it does, who has approved and who still needs to, Approve (asks for the phone secret of a person who still needs to approve) and Cancel
- People: owner and partner, which ways each has (key fingerprints, phone secret or not), Add a partner, and setting, changing or removing a phone secret
- Request exit (needs the owner phone secret)
- Arm asks for the owner phone secret when there is one, in place of typing ARM
- Recent changes, from the event log
- Import bundle from file (fallback)
- Export status and event log to file (fallback)
- Remove now (UNARMED only; and in dev builds)

No config editing on the phone.

---

## 11. CLI

```
quitlock provision --check       read-only preflight
quitlock provision               verify APK, install, set device owner, enrol

quitlock status                  state, mode, pending action, self-check result
quitlock dash                    interactive view: status, countdown, history, config (read-only)
quitlock enrol --key <name>      enrol a new phone, or pair a new key after "Pair a new key"
quitlock config init | validate
quitlock config pull             fetch the active config from the phone
quitlock config push <file>      show the diff, sign, send
quitlock update <apk>            sign and send an app update
quitlock update --github [--tag] download a release APK from GitHub, then as above
quitlock exit request            signed exit, after the delay

quitlock key new | export | import | list
quitlock key restore | phrase    rebuild a key from its recovery phrase; show the phrase
quitlock key add | remove        enrol or remove an owner key on the phone

quitlock partner invite          owner: write an invite file for a remote partner
quitlock partner join [<invite>] partner: create a key and join (in person over USB, or a reply file)
quitlock partner accept <reply>  owner: enrol a remote partner's key from their reply
quitlock partner review          partner, in person: approve the change waiting on the phone
quitlock partner sign <bundle>   partner, remote: add the partner's signature to a file
quitlock partner remove          owner: remove the partner (needs both, after the delay)
quitlock phone-secret allow      replace a forgotten phone PIN or password (signed by that role's key)
quitlock send <bundle>           send an already signed bundle
quitlock inspect <bundle>        show what a bundle would change, in plain words

quitlock log pull | verify       fetch the event log; check its hash chain
```

- Commands that change something show a plain-language summary and say whether it is tightening (immediate) or loosening (delayed, with the delay length) before sending.
- In partner mode, a loosening command signs with the owner key and sends it to the phone, where it waits for the partner (section 6). It also writes the same bundle to a file for a remote partner, and explains the three ways the partner can approve.
- `partner review` and `partner sign` show the same summary as `inspect` and require typing `yes`, so a partner knows what they are approving. A bundle that needs the partner expires after 7 days; one sent at once, after 24 hours. *(Amended 2026-11-15, milestone 9.)*
- `--draft` on a command that changes something sends it unsigned, to be approved on the phone with the owner phone secret.
- Key files are unlocked by a PIN or a password (section 6). `key new` shows the recovery phrase once and asks the user to write it down.
- The CLI needs `adb` to provision a phone, and for sessions on Windows. Find it on `PATH` or take a path flag; do not bundle it. On Linux, sessions go over the USB accessory and need no adb, only access to the USB device (a udev rule, which the CLI prints when it is missing).

### Provisioning assistant

Run the preflight before changing anything, and re-run it after each fix:

| Blocker | Detection | Guidance |
|---|---|---|
| adb not authorised | `adb devices` | Accept the prompt on the phone and tick "always allow from this computer" |
| Android below 10 | `getprop ro.build.version.sdk` | Unsupported |
| Accounts present | `dumpsys account` | List by type only; open the accounts screen; remind the user to confirm they can sign back in (password, backup codes) before removing |
| Extra users or profiles | `pm list users` | Name each; warn that its contents are lost; offer to remove after confirmation |
| Existing device or profile owner | `dumpsys device_policy` | Remove the other admin first |
| APK signature mismatch | Compare against the embedded release certificate hash | Refuse |
| Dev build | Package ID or session hello | Warn it is not for real use; recommend the release build |

Also map known `dpm set-device-owner` error messages to the rows above. Always print the raw error next to the interpretation. Add notes for known manufacturer quirks (Samsung Secure Folder, Xiaomi's extra debugging toggle and MIUI optimisation, OnePlus account package, SIM removal).

Never write account names or email addresses to logs or output.

After a successful provision, prompt the user to sign back in to their accounts, then explain arming.

---

## 12. Config file

```toml
schema = 1

[dns]
provider_host = "family-filter-dns.cleanbrowsing.org"

[delay]
tier = "long"                 # short | medium | long | very_long

[apps]
install_policy = "trusted_installers"
trusted_installers = ["com.android.vending", "org.fdroid.fdroid"]
blocklist = []
allowlist = []
browser_allowlist = []

[chrome]
force_safesearch = true
disable_incognito = true
url_blocklist = []
url_allowlist = []
```

The config is not secret. The phone is the source of truth; `config pull` recovers it.

---

## 13. Build, signing and release

| | Dev build | Release build |
|---|---|---|
| Package ID | base + `.dev` | base |
| Signing | Local debug key | Release key, held only in CI secrets |
| `testOnly` | true | false |
| Instant removal | Present (`src/debug/`) | Absent |
| adb while armed | Left on | Off except during a session opened with USB debugging |

- The release signing key never exists on a developer machine.
- CI builds the APK and the CLI for Linux and Windows on each tag, and publishes SHA-256 checksums for every artefact.
- The release certificate hash is compiled into the release CLI. A CLI built without it prints a warning and only provisions dev builds.
- Aim for reproducible builds so others can confirm a release matches the source.

---

## 14. Testing

- **Emulator:** an AOSP image without Google services has no accounts, so it can be made device owner directly. Use it for all device-owner tests.
- **Unit tests, Kotlin:** bundle verification against shared vectors, the tightening classifier, countdown logic with a fake clock, replay and expiry rejection, teardown idempotence.
- **Unit tests, Rust:** key file round trip, bundle creation against shared vectors, config validation and diff, preflight parsers against captured command output stored as fixtures.
- **Instrumented tests:** arm then self-check, policy drift then re-apply, teardown leaves no restriction behind.
- **Session tests:** a plain Connect to PC leaves adb off; the sync and stale-data handling of the USB accessory link (unit tests on both sides, since emulators have no accessory); adb is off after every kind of close; the time limit ends a session; a proxy change or install during a session ends it; an app killed mid-session is cleaned up by the next self-check; a non-shell peer is refused.
- **Transport parity:** the same vectors give the same result over a session and by file import.
- **Manual checklist** in `docs/` for things an emulator cannot show: manufacturer quirks, real Chrome behaviour, adb drivers on Windows.

---

## 15. Milestones

| # | Deliverable |
|---|---|
| 0 | Repo scaffold, licence, CI skeleton, `protocol/SPEC.md`, first test vectors |
| 1 | Android: admin receiver, device owner on emulator, NOT_OWNER/UNARMED/ARMED states, DNS lock, dev-build removal |
| 2 | CLI: keys, key file encryption, bundle create/sign/inspect; Kotlin verifier passes shared vectors |
| 3 | Sessions: Connect to PC, hello, `status`, `send`; file import as the second transport |
| 4 | Config apply, restrictions, Chrome configuration, teardown, `config push` and `config pull` |
| 5 | Delay engine, pending actions, cancel, keyless exit and key replacement, clock rules (the keyless exit was later replaced by re-pairing, see section 6) |
| 6 | App rules: install checks, browser detection, lists |
| 7 | Provisioning assistant and preflight |
| 8 | Partner mode: two signatures, `partner sign`, plain-language summaries |
| 9 | People and approvals: phone PINs and passwords for both people, waiting changes, three ways for a partner to join and to approve, recovery phrases *(added 2026-11-15 at the owner's request; the milestones after it moved down by one)* |
| 10 | Updates, event log and verification, session tamper watch and self-check hardening (the event log was built early, with milestone 6) |
| 11 | Release pipeline, checksums, README, threat model, uninstall guide |
| 12 | Sessions over the USB accessory (Android Open Accessory), with adb as the fallback *(added 2026-11-17 at the owner's request)* |

---

## 16. Verify before relying on

These are assumptions. Confirm each against current documentation.

1. `clearDeviceOwnerApp` still works for a non-test device owner on current API levels.
2. Exact Chrome policy names, value types and Android support for: incognito availability, forced SafeSearch, URL blocklist and allowlist, DNS-over-HTTPS mode, YouTube restricted mode.
3. How to learn about new installs reliably. Manifest receivers may not get package-added broadcasts on modern Android; a runtime receiver plus periodic scan may be needed.
4. Package visibility rules for listing installed apps and resolving browser intents.
5. Which API returns the installer of a package at each API level, the correct package names for the Play Store and F-Droid clients, and what is reported for an adb install.
6. A device owner can install an APK through the package installer without a user prompt.
7. `DISALLOW_CONFIG_VPN` stops already installed VPN apps from connecting, not only new configuration.
8. Which automatic-time API applies at API 29 versus 30 and later.
9. The API level that introduced the Private Space restriction.
10. Which Ed25519 verification library to use on Android across API 29 and later.
11. The output format of `dumpsys account`, `pm list users` and `dumpsys device_policy` across Android versions.
12. Whether the Private DNS call fails when unaffiliated users or profiles exist, and the result codes.
13. A device owner can turn adb on by lifting the debugging restriction and then setting the adb global setting, and off again in reverse, with no developer-options step by the user.
14. A PC's adb authorisation survives adb being switched off and on, so later sessions need no new prompt.
15. An app-local socket is reachable through adb port forwarding, and the app can confirm the peer is the shell user.
16. What an adb shell can change against a device owner during a session. Extend the tamper watch and the self-check to cover whatever is found.
17. Where adb can push a file that the system file picker can then see (for the file fallback before arming).
18. A screen with `FLAG_SECURE` is black in screenshots, screen recordings and an accessibility service's screenshot, on API 29 and later.
19. Views marked not important for accessibility are not reported to accessibility services, so their labels and clicks are not seen.
20. Android's confirm-credential screen (`KeyguardManager`) can be used by the device owner app on API 29 and later, and reports success and failure reliably.
21. Argon2id at the chosen parameters runs in an acceptable time on a low-end phone.
22. The USB accessory transport on real phones: the switch from MTP, PTP and charging-only modes, the attach dialog and permission, reads, writes and packet ends, re-enumeration when adb is switched, and unplugging. *(Added 2026-11-17, milestone 12.)*

---

## 17. Out of scope for v1

- On-device image or screen content detection
- A local filtering VPN or system-wide custom domain lists
- Hardware key attestation of the installed build
- Managed browsers other than Chrome
- iOS
- Any network feature, except the CLI's release download for `update --github` (section 1, amended 2026-11-15)

---

## 18. Open decisions

| Decision | Default used in this spec |
|---|---|
| Base package ID | `org.quitlock.app` as a placeholder; must be fixed before the first signed release |
| Length of the `short` tier | 3 hours |
| Session time limit | 5 minutes |
| Limit on how often a session can be opened | None; sessions are logged |
| Whether partner approval shortens or skips the delay | No; the config tier still applies |
| Behaviour when Chrome is missing | Refuse to arm |
| Whether arming needs a signature | No; an on-phone button with typed confirmation |

---

## Known limits to state plainly in the README

- A factory reset from recovery mode removes QuitLock and wipes the phone.
- While a session opened with USB debugging is open, adb is on. Sessions are short, logged and followed by a self-check, but they are a window. A plain Connect to PC uses the USB accessory and leaves adb off; Windows needs USB debugging for now.
- Content inside apps that are not suspended (social and messaging apps) is not filtered.
- Other devices are unaffected.
- Becoming device owner requires temporarily removing accounts, and permanently removing extra users and profiles such as Samsung Secure Folder.
- On networks that block DNS over TLS, the phone has no internet until it leaves that network.
- A remote partner cannot see the phone, so they cannot be sure the key enrolled as "partner" is theirs until they check the phone in person once (section 6).
- A phone PIN or password is only as private as the moment it is typed: someone watching the screen learns it. The approval screen keeps keyboards, screenshots and accessibility services out, and hides its keys from screen readers too.
- Anyone with a recovery phrase can sign as that person. It belongs on paper or in a password manager, never in a photo or a chat.
