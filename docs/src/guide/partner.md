---
title: "Partners"
description: "A partner is someone you trust who approves every change that weakens protection. How to add one, how they approve, and why more than one helps."
---

> [!TIP]
> **In short:** a partner is someone you trust, such as a friend or family member. Once you add one, anything that weakens protection, including leaving, needs their approval as well as yours. They can approve on your phone with their own PIN, or from their own computer. Partners are optional, but recommended: at least one, and more than one is better still.

A partner is someone you trust to approve loosening changes with you. Each partner has a key on their own computer, and can approve with it, or on the phone with the key's PIN or password.

A phone can have up to ten partners, such as two friends, or a friend and a family member. With more than one, each partner approves with their own key (a phone PIN or password would not say whose it is), and the phone's **rule** says how many of them a change needs. See [Several partners](#several-partners).

## Why a partner, and how many

On your own, QuitLock asks you to wait: once the delay is over, a loosening change you made applies. With a partner, it also needs someone you trust to agree, so a decision made on impulse cannot go through on your own, even after the wait.

- **At least one partner is recommended.** One is enough for partner mode, and they can approve right on your phone, with their phone PIN or password.
- **More than one is better still.** A change you need, such as allowing a new app, then does not wait on one person: under the default rule, you and any one of your partners can approve it, so if one is away or busy, another can. If one is no longer around, another can approve removing them ([Removing a partner](#removing-a-partner)). You can also make the rule ask for more of them.

With more than one, each partner approves with their own key, from their computer or with a file, instead of a phone PIN or password. Choose people you trust and can reach easily. To see how it works before you ask anyone, [try it yourself first](#trying-it-yourself-first).

## Adding a partner

On the phone, tap **Add a partner** on the main screen (or in People). In the desktop app, People, **Add a partner** walks you through the same steps. There are two ways:

- **Their computer, in person.** The phone waits 10 minutes for a key. Plug it into your partner's computer and unlock it; in the desktop app there, they open People and press **Join as the partner**. It makes their key, with its recovery phrase, and sends it. The phone and their computer show the same fingerprint, such as `266B 5A11 059C 338D`; you check them and tap **Confirm the new partner** on the phone (on the main screen, or in People). **Also approve on the phone itself** is ticked for a first partner: once you have confirmed, their computer sends their key's PIN or password too, so they can approve on the phone as well. Keep the phone plugged in until it says so.
- **Their computer, far away.** In People, press **Add a partner**, then **My partner is far away** and **Write an invite…**, and send them the file. They press **Join from an invite…**, which makes their key and saves a reply file to send back. You open it with **Open my partner's reply…**. Then compare fingerprints over a call ([The desktop app](desktop-app.md#people)).

Your partner cannot see the phone from far away. Only checking it in person once proves that it is really your phone and that they are its partner: you could otherwise have enrolled a second key of your own and read out its fingerprint.

### Trying it yourself first

To see how partner mode works before asking someone, be your own partner with a second key on the same computer. Do it before you arm, so the phone stays easy to change, and remove the test partner afterwards.

1. In the desktop app, open **People** and press **Make a key**. Give it another name, such as "test partner", and its own PIN or password.
2. **In person:** keep the phone plugged into this computer. On the phone, tap **Add a partner**, then **With your partner's computer, in person**. Within a few seconds the desktop app's People page shows **Join as the partner**. Choose the test key, leave **Also approve on the phone itself** ticked, press **Join as the partner**, and tap **Confirm the new partner** on the phone. The desktop app then sends the test key's PIN or password, and the phone offers **Approve as the partner**.
3. **Or far away:** press **Add a partner**, then **My partner is far away**, then **Write an invite…**, and save the file. Press **Join from an invite…**, open that file, choose the test key and save the reply. Then press **Open my partner's reply…**, open the reply, tick the box and press **Enrol them as the partner**.

To finish, press **Remove…** beside the test key, and approve the removal with that key under **Approvals**. A partner key belongs on the partner's own computer: the app warns when it is on yours.

## What changes

Adding a partner takes effect at once, since it only makes things stricter. From then on, a loosening change, an owner key change and an exit all need your partner's approval as well as yours (with several partners, as many as the rule says). Tightening changes need only you.

You make the change as usual, in the desktop app or on the phone. The phone keeps it as a **waiting change**, shown with what it does, who has approved it and who still needs to, and a Cancel button.

## Approving

There are four ways:

1. **On the phone:** they tap **Approve as the partner** and type their phone PIN or password, on your phone's keyboard. Your screen lock never counts as theirs. Without a PIN or password on the phone, the waiting change says how they approve instead.
2. **In person, with their computer:** plug the phone into it, unlock it, and they approve it in the desktop app under Approvals. It shows the change in plain words, asks them to confirm, and sends their signature. While the phone is connected, their desktop app can also read QuitLock's settings and history, and which apps are installed.
3. **Far away:** when a change you send from the desktop app needs a partner who is far away, the app offers to save a copy for them; send them the file, which holds no secrets. They open it under Approvals, **Open a change file…**, approve it and save it. They send it back, and you open it the same way and send it to the phone. A change proposed on the phone itself cannot go as a file yet: your partner approves it on the phone, in person or on your group's website.
4. **On your group's website (beta):** if you joined [your group's own server](group.md) and your partner is a leader there, they approve it in their browser, from anywhere. That works for every change, one proposed on the phone too.

The phone holds one waiting change at a time, and it expires after 7 days. Approval does not shorten the delay, unless the phone's rule lets enough partners make it apply at once (off unless you turn it on): once everyone needed has approved, a loosening change still waits it out and can still be cancelled. A config change names the config it replaces, so what your partner is shown is exactly what the phone will change; if the phone's config has moved on since, the change is dropped.

**The delay is the one you chose,** the same as without a partner. Only **Pair a new key** waits longer with one, at least 72 hours, because it replaces your partner's key too ([Lost key](keys.md#lost-key)).

## Several partners

To add another partner, do as for the first: in person (the phone offers **Add another partner**) or with an invite. The partners you have already approve the new one too, and it waits out the delay. With more than one partner, partners approve with their keys only. If your one partner has a phone PIN or password, they remove it first, on the phone (People).

The **rule** has three numbers. The desktop app's People page and the phone's People screen say them in words, for example:

- A change that loosens protection needs you and any 1 partner, then waits 24 hours.
- With you and both partners, it applies at once.
- Both partners can add protection without you.

| Number | Means | Default |
|---|---|---|
| To loosen | Partners who, with you, can loosen protection, which then waits out the delay | 1 |
| At once | Partners who, with you, make it apply at once instead (0: never) | 0 |
| To tighten | Partners who may add protection without you (0: none) | 0 |

You are always needed to loosen. Change the rule in the desktop app, in People, **Change this…**. A rule that asks no less of your partners applies at once with your key; one that asks less needs your partners as the present rule says, and always waits out the delay.

**Getting it applied at once.** A change sent with enough approvals for the delay starts counting down, and more approvals cannot stop it. So collect the signatures first: in the desktop app choose **Save it for my partners to sign**; each partner opens the file under Approvals, **Open a change file…**, approves it and passes it on; then open it the same way and send it to the phone.

## Removing a partner

In the desktop app, People, press **Remove…** beside the partner's key. It needs you and your partners as the rule says, and waits out the delay. Removing the last partner removes their key and phone PIN, and the phone returns to solo mode. Removing one of several leaves the others; if the rule asked for more partners than are left, it is brought down to them.

## From the command line

| To | Command |
|---|---|
| Join in person, as the partner | `quitlock partner join` (or `quitlock setup`, then "Be someone's partner"), then `quitlock phone-secret send --partner` once the owner has confirmed |
| Invite a partner far away | Owner: `quitlock partner invite`; partner: `quitlock partner join <invite>`; owner: `quitlock partner accept <reply>` |
| Approve a waiting change in person | Partner: `quitlock partner review`, with the phone plugged in |
| Approve a change far away | Partner: `quitlock partner sign <file>`; owner: `quitlock send <file>` |
| See the partners and the rule | `quitlock partner list` |
| Change the rule | `quitlock partner rule --delayed 1 --at-once 2 --tighten 2` |
| Collect every signature first | `--to-file` on the change, then `quitlock partner sign` by each partner, then `quitlock send` |
| Remove a partner | `quitlock partner remove`, with `--partner` naming one when there are several |

A change sent from the CLI that needs a partner is also written to a file, such as `quitlock-config-20261116-0136.qlb`, to send to a partner far away.
