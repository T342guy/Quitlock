---
title: "Keys, PINs and passwords"
---

> [!TIP]
> **In short:** your **key** lives on your computer and proves changes come from you. Lock it with a good password, and write its 24-word **recovery phrase** on paper. With the phrase, you can rebuild the key on any computer. Without either, you can still pair a new key on the phone, which takes longer.

In the desktop app, keys are on the **People** page: make, restore, back up and import them there ([The desktop app](desktop-app.md#people)). The commands below do the same from the command line.

## Your key

Your key lives on your computer, in a file encrypted under a **password** of at least 10 characters or a **PIN** of at least 8 digits. A password is better: anyone who copies the file can try every PIN on their own computer.

```
quitlock key new <name>              # make one; shows its recovery phrase once
quitlock key list                    # names, public keys and fingerprints
quitlock key export <name> <file>    # copy the encrypted file out, for backup
quitlock key import <name> <file>    # and in, on another computer
```

A wrong PIN or password is asked again, up to three times. For scripts, `QUITLOCK_PASSPHRASE` supplies it, and `QUITLOCK_KEY_DIR` (or `--key-dir`) says where key files are kept.

## The recovery phrase

When a key is made, the CLI shows its **recovery phrase**: 24 words that *are* the key. `quitlock key restore <name>` rebuilds the key from them on any computer, under a new PIN or password, and nothing on the phone needs to change. `quitlock key phrase <name>` shows the words again.

> [!CAUTION]
> Anyone with the words can sign as you. Write them on paper or keep them in a password manager, never in a photo or a chat.

## More than one key

```
quitlock key add --owner <name or public key>
quitlock key remove --owner <name or public key>
```

Both are loosening changes: they wait out the delay, and in partner mode need your partner too.

## Phone PINs and passwords

Your key's PIN or password is also your **phone PIN or password**: the one you type on the phone to approve things there. There is only one to remember. Setting up the phone sends it, as a scrambled copy (a hash) that cannot be turned back into the PIN or password. You type it in a panel that opens with the phone's keyboard, in a window that screenshots show as black. If a keyboard you downloaded is turned on, QuitLock shows its own keys instead, so no keyboard app sees it. Five wrong tries are free; after that each try waits longer, up to an hour, and nothing is ever wiped.

The phone never lets anyone choose one on the phone itself, so nobody who picks up the phone can set one for you. A partner's comes from their own key the same way: joining in person in the desktop app sends it once the owner has confirmed their key, or later People, **Send the partner's…** (or `quitlock phone-secret send --partner`).

So that it can be typed on the phone too, a key's PIN is 8 to 32 digits, and a password 10 to 128 characters using only the letters, digits, spaces and symbols on an English keyboard.

With one, the owner can:

- confirm arming with it instead of typing ARM;
- approve a draft on the phone;
- request an exit on the phone;
- propose a config change on the phone.

## Forgotten phone PIN or password

It is the same as your key's, so it is forgotten for both. Rebuild the key from its recovery phrase under a new PIN or password (`quitlock key restore`, or **Restore from a recovery phrase** in People, in the desktop app), then send the new one to the phone: in the desktop app, People, **Send the owner's…** (or **Send the partner's…**), or `quitlock phone-secret send` (add `--partner` for a partner). Nothing else on the phone changes.

A key made before December 2026 may have a PIN or password the phone cannot type, such as one with an accented letter. QuitLock says so when it would send it; rebuild the key under a new one the same way.

## Lost key

If you have its recovery phrase, `quitlock key restore` brings it back. Otherwise:

1. On the phone, under **Leave or recover**, tap **Pair a new key**.
2. On the computer: `quitlock key new <new name>`, then, with the phone plugged in and unlocked, `quitlock enrol`. Without a connection, use the device ID the phone shows: `quitlock enrol --to-file pair.qlb --device-id <ID> --config <your settings file>`, and import the file on the phone.

The new key replaces every key on the phone and clears both phone PINs. In solo mode this is immediate. In partner mode the phone first waits the longer of the delay and 72 hours, so a partner cannot be dropped at once; **Stop waiting** cancels it. The phone stays armed and keeps its config, so the new key can loosen nothing without waiting out the delay.
