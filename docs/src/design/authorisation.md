---
title: "Authorisation"
description: "Who may change what on a QuitLock phone: owner and partner keys, phone secrets, waiting changes, partner approvals, and what counts as tightening."
---

Who may change what, and how they show they agree. The rules as the phone checks them are in [Who may do what](../protocol/verification.md#who-may-do-what). This page explains them.

## Keys and modes

- Keys are Ed25519. The phone stores public keys only.
- A key is identified by the SHA-256 of its public key. People compare keys by their **fingerprint**: the first 8 bytes of the key ID as four groups of four uppercase hex digits (`A1B2 C3D4 E5F6 0718`).
- **Solo mode:** the phone has one or more owner keys and no partner.
- **Partner mode:** the phone has at least one partner, by key or by phone secret. It can have up to ten partners, each with a key of their own.

## People and approvals

There are two roles, **owner** and **partner**. A person can approve in either of two ways, and may set up either or both:

| Way | What it is | Where it is used |
|---|---|---|
| **Key** | An Ed25519 key, kept by the desktop programs on that person's own computer in a file unlocked by a PIN or password | Signs bundles on the computer |
| **Phone secret** | The PIN or password of that person's key, sent from their computer and stored on the phone only as a slow hash | Typed on the phone to approve a change waiting there. The owner can let [the phone's screen lock](#the-screen-lock) stand in for theirs |

- The owner always has at least one owner key, since enrolment needs one. They have an owner phone secret once setup, or **Send** in the desktop app's People page, has sent it.
- A partner phone secret exists only while there is at most one partner key, since with more it would not say whose it is.
- The phone knows whose phone secret is whose. An owner phone secret never counts as a partner's approval, and the reverse.

**In short:**

- **Tightening** needs the owner, and applies at once. The partners' rule may let a set number of partners tighten without the owner.
- **Loosening** needs the owner and, in partner mode, as many partners as the rule asks for. It then waits out the delay ([Loosening waits, tightening is immediate](invariants.md#loosening-waits-tightening-is-immediate)). Approvals never shorten the delay, except that the rule may let the owner and a set number of partners apply a change at once. That is off unless the owner turns it on ([The partners' rule](../protocol/verification.md#the-partners-rule)).
- **Partners never loosen without the owner** ([Partners need the owner](invariants.md#partners-need-the-owner)).
- **Some actions on the phone need nothing at all,** because they only keep or restore protection, or because they are the way out: cancelling a countdown or a waiting change, **Pair a new key**, and **Allow USB debugging**.

The full table, every action in each mode, is [Who may do what](../protocol/verification.md#who-may-do-what).

## Phone secrets

- **A phone secret is the PIN or password of that person's key.** Their computer hashes it with Argon2id (64 MiB, 3 passes) and sends only the hash, its salt and parameters, in a `phone_secret` bundle signed by that same key.
  - Setting up the phone sends the owner's, and so does setting up again a phone that already has the key.
  - Joining in person from the desktop app can send a first partner's ([Becoming a partner](#becoming-a-partner)).
  - **Send** in the desktop app's People page, or `quitlock phone-secret send`, sends one again.

  So each person has one PIN or password to remember, and nobody holding the phone can choose one for someone else.
- **The phone never sets a phone secret.** It only checks one, or removes one when that same secret is typed. A bundle that sets a phone secret must be signed by a key of that role, and it never waits for an approval on the phone, so a phone secret cannot replace itself.
- **Every key's PIN or password can be typed on the phone.** A key file's is a PIN of 8 to 32 digits or a password of 10 to 128 printable ASCII characters. The phone itself accepts a PIN of at least 6 digits or a password of at least 8 characters, and a hash made with at least 64 MiB and 3 passes.
- **Only the hash is stored.** The phone keeps the hash with its salt and parameters in the app's private storage. Nothing else on the phone, and nothing sent to a computer, contains the secret or the hash. The hash is as hard to guess from as the key file itself, since both use the same Argon2id settings.
- **Wrong guesses slow down, never wipe.** Five wrong tries are free. After that each try waits 30 seconds, doubling each time, up to one hour. The count survives a restart and a reboot, and the wait follows the [countdown clock rules](delays.md#clock-changes), so changing the clock earns nothing. A right answer resets the count. Wiping on failure is ruled out, since guessing wrong on purpose would then remove the partner.
- **The panel that asks for one** rises from the bottom of the screen with the phone's keyboard already open.
  - **The keyboard.** It is the one in use on the phone, whichever that is ([Decisions](../dev/decisions.md#the-pin-panel-uses-the-phones-keyboard-2026-12-26)). A keyboard app sees what is typed on it, here as anywhere, and QuitLock blocks none. The panel asks it not to learn from the field, which a keyboard may ignore ([Platform facts](../dev/platform-facts.md), item 28). A partner who does not trust the keyboard on the owner's phone can approve from their own computer.
  - **Screen capture.** The panel blocks screenshots and screen recording. While it is open, QuitLock, as device owner, also blocks every screen capture on the phone, since the keyboard is a window of its own.
  - **Other apps.** It hides what is typed from accessibility services and autofill, and it ignores touches while another app draws over it. Hiding it from accessibility hides it from screen readers too, which is a known limit.
  - **Forgetting.** It closes, and forgets what was typed, as soon as its screen is left.
- **A PIN gets a warning.** Choosing a PIN for a key shows a plain warning: anyone who copies the key file, or the phone's stored hash, can try every PIN offline, and a password resists that far better.

## The screen lock

The owner can let Android's own dialog, for a fingerprint, face, pattern or passcode, stand in for their phone secret: **Approve with fingerprint or screen lock**, in the phone's Settings, under **Extras**. It is another way to give that secret, and **worth exactly as much**, in solo and in partner mode. No rule about approvals or delays knows the difference.

- **It is off until the owner turns it on, which takes the phone secret itself.** So nobody who only holds the phone can choose how its owner approves. Turning it off takes nothing.
- **Then Android's dialog opens wherever the owner's phone secret is asked for.** If it is cancelled or fails, QuitLock's own panel opens, so the phone secret always works.
- **Android tells QuitLock only whether it was right.** QuitLock never sees a fingerprint, a pattern or a passcode, and Android counts the wrong tries.
- **It is for the owner only.** A partner's approval always takes the partner's own key or phone secret.
- **Whoever can unlock the phone can then approve as the owner.** The phone says so before it is turned on. An owner whose partner knows the phone's pattern should leave it off.

It turns itself off when what it rests on is gone:

- the owner's phone secret is replaced or removed, or a new key is paired;
- **the phone's screen lock is removed.** Whoever holds an unlocked phone could otherwise set a lock of their own and approve with that. QuitLock marks the lock there was with a key in Android's keystore, which Android destroys together with the lock. Changing a PIN or pattern takes the old one, so the key, and the setting, survive that ([Platform facts](../dev/platform-facts.md), item 47).

Each step is in the event log, and so is each approval given this way.

## Waiting changes

A change that still lacks an approval waits on the phone instead of being refused.

- The phone holds **at most one waiting change**. It shows what the change does in plain words, who has approved it and who still needs to, its expiry and a Cancel button. Its countdown, if it has one, has not started.
- A change waits when it passes every check except the approvals. It may be signed by the owner only, or by nobody: a **draft**, to be approved on the phone.
- Missing approvals can arrive in any order and any way: a phone secret typed on the phone, the same bundle sent again with more signatures (over USB or as a file), or a signature added by a partner's computer while the phone is plugged into it.
- When the last approval arrives, the change is accepted as if it had arrived then: a tightening change applies, and a loosening one starts its countdown. If a countdown is already running, the change keeps waiting and the phone says why.
- It is dropped when it expires, when it is cancelled, after a re-pair and at teardown. Each step is in the event log.

The rules as the phone checks them, including how sequence numbers are handled, are in [Waiting changes](../protocol/verification.md#waiting-changes).

## Changes made on the phone

The owner can start two kinds of change on the phone itself, each approved there with the owner phone secret (or [the screen lock](#the-screen-lock)):

- **Request exit**.
- **A change to the config** (Settings, under **Protection**; or Allow next to a suspended app). The phone makes a config draft that names the config in force as the one it replaces.

Either is exactly the draft a desktop program would make (`--draft` in the CLI), approved on the phone, and it goes through the same acceptance steps. A tightening config applies at once. Anything else waits out the delay in solo mode, and in partner mode first waits for the partners. With no owner phone secret, the phone says to send one from the computer first, so that nobody else holding the phone can make changes.

## Becoming a partner

Each way gives the phone a partner at once, since adding a partner tightens protection. A partner's new key must also sign the bundle that adds it, which proves the partner holds it. The desktop app's steps, in plain words, are in the guide's [Partners](../guide/partner.md#adding-a-partner).

| How | Steps |
|---|---|
| **In person** | On the phone: **Add a partner**, then **With your partner's computer, in person**. The phone waits 10 minutes for a partner key. It is plugged into the partner's computer and unlocked, and the partner chooses **Join as the partner** in the desktop app (`quitlock partner join` in the CLI). Their computer makes the key and sends it. The phone and the partner's computer show the same fingerprint, and the owner confirms on the phone (**Confirm the new partner**, which shows the fingerprint first): with the owner phone secret if there is one, otherwise with a tap. |
| **Far away** | The owner writes an invite file naming the phone (**Write an invite…**, or `quitlock partner invite`) and sends it. The partner opens it (**Join from an invite…**, or `quitlock partner join <invite>`), which makes their key and writes a reply file to send back. The owner opens the reply (**Open my partner's reply…**, or `quitlock partner accept <reply>`), which adds the owner's signature and sends it to the phone. Both then compare fingerprints over a call. |

A partner far away cannot see the phone. The owner could enrol a second key of their own as the "partner" and read out its fingerprint. Checking the phone in person once is the only proof the partner has.

**A partner's phone secret.** The phone takes a partner phone secret only from its one partner key, so a partner sends theirs once their key is enrolled.

- Joining in person from the desktop app does it in the same step, for a first partner, unless they untick **Also approve on the phone itself**. While the key is unlocked, the app hashes its PIN or password and seals the `phone_secret` bundle. It keeps the bundle in memory only, and sends it once the phone's status shows the key as its one partner key.
- The app gives up, and says so, if the owner has not confirmed within a day, if the key is cancelled, or if the phone gains another partner or a partner phone secret meanwhile.
- Otherwise, and with the CLI, the partner sends it later: **Send the partner's…** in the desktop app's People page, or `quitlock phone-secret send --partner`.
- On a phone with more than one partner key, partners approve with their keys only.

A partner known only by a phone secret can still add a key in person, approved by that phone secret on the phone. No new partner can be added that way any more, but the phone still honours one that was.

## Partner approvals, three ways

| | Where the partner is | What they use | How it reaches the phone |
|---|---|---|---|
| **On the phone** | With the phone | Their phone secret | Typed on the phone |
| **In person** | With the phone | Their computer | The phone is plugged into their computer. The desktop app's Approvals (or `quitlock partner review`) fetches the waiting change, shows it, signs it and sends the signature back |
| **Far away** | Anywhere | Their computer | A file. The owner sends it, and the partner approves it under Approvals, **Open a change file…** (or `quitlock partner sign <file>`) and sends it back. The owner then sends it to the phone the same way (or with `quitlock send`), or imports it on the phone. A change made on the phone cannot go this way yet ([open question](../dev/decisions.md#a-partner-far-away-and-a-change-made-on-the-phone-2026-12-17)) |

Both computer ways show the same summary as `quitlock inspect` and ask the partner to confirm. A bundle that needs a partner expires after 7 days. One sent at once expires after 24 hours.

## Lost keys and forgotten secrets

- **A forgotten PIN or password** is forgotten for the key and the phone alike. The key is rebuilt from its recovery phrase under a new one (`quitlock key restore`), and sending the phone secret again makes that the phone's too.
- **A partner who has a phone secret but no key** cannot replace it: removing it would remove the partner, which needs the owner, the partners and the delay.
- **A partner with no way left** (a lost key and a forgotten phone secret): the holder of the phone uses **Pair a new key**, which in partner mode waits the re-pair delay.
- **A key whose recovery phrase is kept** is rebuilt from it, and nothing on the phone changes.

**Pair a new key** exists for a lost key, or to move to a new one ([Always a way out](invariants.md#always-a-way-out)).

- In solo mode it is immediate.
- In partner mode it is a countdown of its own: the longer of the delay tier and 72 hours. No other change waits more than the tier because there is a partner. Without that wait, the owner could drop the partners at once.

When it is over, the phone accepts one new enrolment, which replaces every key and clears both phone secrets. The old keys keep working until it arrives, and the user can stop waiting at any time. Policies stay enforced throughout. While armed, that enrolment must carry the config in force or a tightening of it, so a new key gains nothing a lost one did not have: everything loosening it signs still waits out the delay.

## Damaged state on the phone

The phone keeps its keys, config, phone secrets and countdown in two copies. If the main one cannot be read, the copy is used. If neither can be read in full, the app still starts and keeps enforcing. A damaged file must never stop it, since that would leave every policy in place with nothing checking it. Each unreadable value is replaced by the strict one ([When unsure, it loosens](invariants.md#when-unsure-it-loosens); `StoredEnrolment`):

- a key: dropped;
- the sequence number: the time now, so no bundle signed before can be replayed;
- the config: the defaults;
- the phone secrets and the waiting change: none.

Until the next enrolment, a partner is assumed, whether there was one or not. Nothing loosening can complete, and **Pair a new key** waits the partner-mode re-pair delay (at least 72 hours), after which a new enrolment starts clean. The status screen says so, and the event log has a `state` entry.

## What counts as tightening

A config change is tightening only if every difference from the current config is one of:

- an entry added to `apps.blocklist` or `chrome.url_blocklist`;
- an entry removed from `apps.allowlist`, `apps.browser_allowlist`, `apps.trusted_installers` or `chrome.url_allowlist`;
- the delay tier raised;
- `install_policy` moved toward stricter (`open` < `trusted_installers` < `approval_required`);
- a browser safety flag (`chrome.force_safesearch`, `chrome.disable_incognito`, `chrome.safe_sites`) turned on. An absent `chrome.safe_sites` counts as off;
- `connect.wifi` turned off. An absent `connect.wifi` counts as off. The phone's own [switch](connecting.md#wi-fi) for Wi-Fi is no config change, so nothing classifies it.

Anything else, including a change to either DNS host (adding or removing the fallback among them) or an unrecognised field, makes the whole change loosening ([When unsure, it loosens](invariants.md#when-unsure-it-loosens)). The classifier is tested heavily against the shared vectors, since a bug there is a way around the delay.
