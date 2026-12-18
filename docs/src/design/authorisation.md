---
title: "Authorisation"
description: "Who may change what on a QuitLock phone: owner and partner keys, phone secrets, waiting changes, partner approvals, and what counts as tightening."
---

Who may change what, and how they show they agree.

## Keys and modes

- Keys are Ed25519. The phone stores public keys only.
- A key is identified by the SHA-256 of its public key. People compare keys by their **fingerprint**: the first 8 bytes of the key ID as four groups of four uppercase hex digits (`A1B2 C3D4 E5F6 0718`).
- **Solo mode:** one or more owner keys.
- **Partner mode:** while a partner exists (below).

## People and approvals

There are two roles, **owner** and **partner**. Either can approve in two ways, and may set up either or both:

| Way | What it is | Where it is used |
|---|---|---|
| **Key** | An Ed25519 key kept by the CLI on that person's own computer, in a file unlocked by a PIN or a password | Signs bundles on the computer |
| **Phone secret** | The PIN or password of that person's key, sent from their computer and stored on the phone only as a slow hash | Typed on the phone to approve a change waiting there |

- The owner always has at least one owner key (enrolment needs one), and one owner phone secret once setup or `quitlock phone-secret send` has sent it.
- A **partner exists** while there is a partner key, a partner phone secret, or both. Up to ten partners, each with a key of their own; a partner phone secret only while there is at most one partner key, since it would not say whose it is.
- The phone knows whose phone secret is whose. An owner phone secret never counts as the partner's approval, and the reverse.
- "Owner approval" below means a valid owner signature, or the owner phone secret typed on the phone; "partner approval" likewise. With several partners, "owner and partner" below means the owner and as many partners as the phone's rule asks ([The partners' rule](../protocol/verification.md#the-partners-rule)). Approvals never shorten a delay, except that the rule may let the owner and a set number of partners apply a change at once; that is off unless the owner turns it on.

| Action | Solo | Partner mode | Delay |
|---|---|---|---|
| Tightening config change | Owner | Owner | None |
| Loosening config change | Owner | Owner and partner | Config tier |
| App update | Owner | Owner and partner | Config tier |
| Add another owner key | Owner | Owner and partner | Config tier |
| Remove an owner key (not the last) | Owner | Owner and partner | Config tier |
| Add a partner (no partner yet) | Owner, or a tap on the phone (see [Becoming a partner](#becoming-a-partner)) | n/a | None |
| Give a partner known only by a phone secret a key | n/a | Partner | None |
| Add another partner key | n/a | Owner and partner, and the new key's own signature | Config tier |
| Remove a partner | n/a | Owner and partner | Config tier |
| Change the partners' rule to ask no less of them | n/a | Owner | None |
| Change the partners' rule to ask less of them | n/a | Owner and partner | Config tier, always |
| Exit | Owner | Owner and partner | Config tier |
| Set or replace the owner phone secret (`phone_secret`) | An owner key, never on the phone | Same | None |
| Set or replace the partner phone secret (`phone_secret`) | n/a | The partner's key, never on the phone; only with exactly one partner key | None |
| Remove a phone secret | That person's current phone secret, on the phone | Same; not for a partner who has no key | None |
| Pair a new key (on the phone) | Nothing | Nothing | None in solo mode; partner mode: the [re-pair delay](delays.md) |
| Cancel a pending action or a waiting change (on the phone) | Nothing | Nothing | Instant |
| Allow USB debugging for 5 minutes (on the phone) | Nothing | Nothing | Instant |

The rules in full, as the phone checks them: [Who may do what](../protocol/verification.md#who-may-do-what).

## Phone secrets

- **A phone secret is the PIN or password of that person's key.** Their computer hashes it with Argon2id (64 MiB, 3 passes) and sends only the hash, its salt and parameters, in a `phone_secret` bundle signed by that same key. Setting up the phone sends the owner's, and so does setting up again a phone that has the key already; joining in person from the desktop app can send a first partner's ([Becoming a partner](#becoming-a-partner)); `quitlock phone-secret send` (or People, Send, in the desktop app) sends one again. One PIN or password to remember per person, and nobody holding the phone can choose one for someone else.
- **The phone never sets one.** It only checks one, or removes one with that one. A bundle that sets a phone secret must be signed by that role's key: it never waits for an approval on the phone, so a phone secret cannot replace itself. Owner decision of 2026-12-14 ([decisions](../dev/decisions.md)).
- So that every key's PIN or password can be typed on the phone too, a key file's is a PIN of 8 to 32 digits or a password of 10 to 128 printable ASCII characters. The phone itself accepts a PIN of at least 6 digits or a password of at least 8 characters, and a hash made with at least 64 MiB and 3 passes.
- The phone stores only that hash with its salt and parameters, in the app's private storage. Nothing else on the phone, and nothing sent to a computer, contains the secret or the hash. The hash is as hard to guess from as the key file itself, since both use the same Argon2id settings.
- **Wrong guesses slow down, never wipe.** Five wrong tries are free; after that each try waits 30 seconds, doubling each time, at most one hour. The count survives a restart and a reboot, and the wait follows the [countdown clock rules](delays.md), so changing the clock earns nothing. A right answer resets the count. Wiping on failure is ruled out: guessing wrong on purpose would then remove the partner.
- **The panel that asks for one** rises from the bottom of the screen with a keyboard already open. It is the phone's own keyboard only while every keyboard turned on came with the phone (Samsung Keyboard, a Pixel's Gboard); if one that was downloaded is turned on, QuitLock's own keypad and keyboard take its place, so a keyboard app the owner installed can never record a partner's secret, which is also their key's. Android does not let a device owner switch a downloaded keyboard off, so the panel checks each time it opens ([platform facts](../dev/platform-facts.md), item 28). Owner decision of 2026-12-16 ([decisions](../dev/decisions.md)).
- The panel blocks screenshots and screen recording, and while it is open QuitLock, as device owner, blocks every screen capture on the phone, since the keyboard is a window of its own. It hides what is typed (and QuitLock's own keys) from accessibility services and autofill, ignores touches while another app draws over it, and closes, forgetting what was typed, as soon as its screen is left. Hiding it from accessibility hides it from screen readers too, a known limit.
- Choosing a PIN for a key shows a plain warning: anyone who copies the key file, or the phone's stored hash, can try every PIN offline, which a password resists far better.

## Waiting changes

A change that still lacks an approval waits on the phone instead of being refused.

- The phone holds **at most one waiting change**. It shows what the change does in plain words, who has approved it and who still needs to, its expiry and a Cancel button. Its countdown, if it has one, has not started.
- A bundle waits when it passes every acceptance check except the approvals. It may be signed by the owner only, or by nobody: a **draft**, to be approved on the phone.
- Missing approvals can arrive in any order and any way: a phone secret typed on the phone, the same bundle sent again with more signatures (over USB or as a file), or a signature added by `quitlock partner review` over USB.
- When the last approval arrives, the change is accepted as if it had arrived then: a tightening change applies, a loosening one starts its countdown. If a countdown is already running, the change keeps waiting and the phone says why.
- A waiting change does not consume the sequence number, and a newer bundle accepted meanwhile does not spoil it. It is checked again in full when it completes, except for the sequence number: a config that names the config it replaces is dropped if that config has changed since.
- A waiting change is dropped when it expires, when it is cancelled, after a re-pair, and at teardown. Each step is in the event log.

## Changes made on the phone

The owner can start two kinds of change on the phone itself, each approved there with the owner phone secret:

- **Request exit**.
- **Propose a change** to the config (Settings, then Propose a change; or Allow next to a suspended app). The phone makes a config draft that names the config in force as the one it replaces.

Either is exactly the change the CLI would make with `--draft`, approved on the phone: it goes through the same acceptance steps. A tightening config applies at once; anything else waits out the delay in solo mode, and in partner mode first waits for the partner. With no owner phone secret, the phone says to send one from the computer first, so that nobody else holding the phone can make changes.

## Becoming a partner

Each way gives the phone a partner at once, since adding a partner tightens protection. A partner's new key must also sign the bundle that adds it, which proves the partner holds it.

| How | Steps |
|---|---|
| **CLI, in person** | On the phone: Add a partner, then With your partner's computer, in person. The phone waits 10 minutes for a partner key. It is plugged into the partner's computer, unlocked, and the partner runs `quitlock partner join`. Their CLI creates the key and sends it. The phone and the partner's CLI show the same fingerprint, and the owner confirms on the phone (Confirm the new partner, which shows the fingerprint first): with the owner phone secret if there is one, otherwise with a tap. |
| **CLI, remote** | The owner runs `quitlock partner invite`, which writes an invite file naming the phone, and sends it. The partner runs `quitlock partner join <invite>`, which creates their key and writes a reply file to send back. The owner runs `quitlock partner accept <reply>`, which adds the owner's signature and sends it. Both then compare fingerprints over a call. |

A remote partner cannot see the phone. The owner could enrol a second key of their own as the "partner" and read out its fingerprint. Checking the phone in person once is the only proof the partner has.

A partner sends their key's PIN or password to the phone as their phone secret once their key is enrolled, since the phone takes a partner phone secret only from its one partner key. Joining in person from the desktop app does it in the same step, for a first partner unless they untick it: while the key is unlocked the app hashes its PIN or password and seals the `phone_secret` bundle, keeps it in memory only, and sends it once the phone's status shows the key as its one partner key. It gives up, and says so, if the owner has not confirmed within a day, cancels the key, or the phone gains another partner or a partner phone secret meanwhile. Otherwise, and with the CLI, the partner sends it later with `quitlock phone-secret send --partner` (or People, Send the partner's, in the desktop app). On a phone with more than one partner key, partners approve with their keys only: a phone secret would not say whose it is.

A partner known only by a phone secret can still add a key in person, with `quitlock partner join` approved by that phone secret on the phone. No new partner can be added that way any more; the phone still honours one that was.

## Partner approvals, three ways

| | Where the partner is | What they use | How it reaches the phone |
|---|---|---|---|
| **On the phone** | With the phone | Their phone secret | Typed on the phone |
| **In person, CLI** | With the phone | Their computer | The phone is plugged into their computer; `quitlock partner review` fetches the waiting change, shows it, signs it and sends the signature back |
| **Remote, CLI** | Anywhere | Their computer | A file: the owner sends it, the partner runs `quitlock partner sign <file>` (or opens it in the desktop app's Approvals) and sends it back, and the owner sends it with `quitlock send` (or the same Approvals card) or imports it on the phone. A change made on the phone cannot go this way yet ([open question](../dev/decisions.md#a-partner-far-away-and-a-change-made-on-the-phone-2026-12-17)) |

`partner review` and `partner sign` show the same summary as `quitlock inspect` and require typing `yes`. A bundle that needs the partner expires after 7 days; one sent at once, after 24 hours.

## Lost keys and forgotten secrets

- A forgotten PIN or password is forgotten for the key and the phone alike. `quitlock key restore` rebuilds the key from its recovery phrase under a new one, and `quitlock phone-secret send` makes that the phone secret too.
- A partner who has a phone secret but no key cannot replace it: removing it would remove the partner, which needs the owner, the partner and the delay (Remove a partner).
- A partner with no way left (lost key, forgotten phone secret): "Pair a new key", which in partner mode waits the re-pair delay.
- A key whose recovery phrase is kept: `quitlock key restore` rebuilds it, and nothing on the phone changes.

"Pair a new key" exists for a lost key, or to move to a new one. From then on (after the re-pair delay, in partner mode) the phone accepts one new enrolment bundle, which replaces every key and clears both phone secrets; the old keys keep working until it arrives, and the user can stop waiting at any time. Policies stay enforced throughout. While armed, that enrolment must carry the config in force or a tightening of it, so a new key gains nothing a lost one did not have: everything loosening it signs still waits out the delay.

## Damaged state on the phone

The phone keeps its keys, config, phone secrets and countdown in two copies. If the main one cannot be read, the copy is used. If neither can be read in full, the app still starts and keeps enforcing; a damaged file must never stop it, since that would leave every policy in place with nothing checking it. Each unreadable value is replaced by the strict one (`StoredEnrolment`):

- a key: dropped;
- the sequence number: the time now, so no bundle signed before can be replayed;
- the config: the defaults;
- the phone secrets and the waiting change: none.

Until the next enrolment, a partner is assumed, whether there was one or not. Nothing loosening can complete, and "Pair a new key" waits the partner-mode re-pair delay (at least 72 hours), after which a new enrolment starts clean. The status screen says so, and the event log has a `state` entry.

## What counts as tightening

A config change is tightening only if every difference from the current config is one of:

- an entry added to `apps.blocklist` or `chrome.url_blocklist`
- an entry removed from `apps.allowlist`, `apps.browser_allowlist`, `apps.trusted_installers` or `chrome.url_allowlist`
- the delay tier raised
- `install_policy` moved toward stricter (`open` < `trusted_installers` < `approval_required`)
- a browser safety flag (`chrome.force_safesearch`, `chrome.disable_incognito`, `chrome.safe_sites`) turned on (an absent `chrome.safe_sites` counts as off)

Anything else, including a DNS host change or an unrecognised field, makes the whole change loosening. The classifier defaults to loosening when unsure, and is tested heavily against shared vectors: a bug there is a bypass.
