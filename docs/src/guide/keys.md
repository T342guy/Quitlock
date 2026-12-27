---
title: "Keys, PINs and passwords"
description: "Your key, its recovery phrase, and phone PINs and passwords: what each one is for, how to back them up, and what to do if one is lost."
---

> [!TIP]
> **In short:** your **key** lives on your computer and proves changes come from you. Lock it with a good password, and write its 24-word **recovery phrase** on paper. With the phrase, you can rebuild the key on any computer. Without either, you can still pair a new key on the phone, which takes longer.

In the desktop app, keys are on the **People** page: make, restore, back up and import them there ([The desktop app](desktop-app.md#people)). The commands for the same are at the end of this page.

## Your key

Your key lives on your computer, in a file encrypted under a **password** of at least 10 characters or a **PIN** of at least 8 digits. A password is better: anyone who copies the file can try every PIN on their own computer.

In People, **Make a key** makes one. **Save a copy…** writes its encrypted file, still locked by its PIN or password, as a backup or for another computer, and **Import a key file…** reads one there. A wrong PIN or password is asked again, up to three times.

## The recovery phrase

When a key is made, it comes with a **recovery phrase**: 24 words that *are* the key. **Restore from a recovery phrase**, in People, rebuilds the key from them on any computer, under a new PIN or password, and nothing on the phone needs to change. **Recovery phrase…** shows the words again, after the key's PIN or password.

> [!CAUTION]
> Anyone with the words can sign as you. Write them on paper or keep them in a password manager, never in a photo or a chat.

## More than one key

In People, under **Owner keys**, you can add another of your keys as an owner key (a backup on another computer), or remove one. Both are loosening changes: they wait out the delay, and in partner mode need your partner too.

## Phone PINs and passwords

Your key's PIN or password is also your **phone PIN or password**: the one you type on the phone to approve things there. There is only one to remember. Setting up the phone sends it, as a scrambled copy (a hash) that cannot be turned back into the PIN or password. You type it in a panel that opens with the phone's keyboard, in a window that screenshots show as black. If a keyboard you downloaded is turned on, QuitLock shows its own keys instead, so no keyboard app sees it. Five wrong tries are free; after that each try waits longer, up to an hour, and nothing is ever wiped.

The phone never lets anyone choose one on the phone itself, so nobody who picks up the phone can set one for you. A partner's comes from their own key the same way: joining in person in the desktop app sends it once the owner has confirmed their key, or later People, **Send the partner's…**.

So that it can be typed on the phone too, a key's PIN is 8 to 32 digits, and a password 10 to 128 characters using only the letters, digits, spaces and symbols on an English keyboard.

With one, the owner can:

- confirm arming with it instead of typing ARM;
- approve a draft on the phone;
- request an exit on the phone;
- propose a config change on the phone.

## Approving with your screen lock

You can approve with what unlocks your phone, a fingerprint, face, pattern or passcode, instead of typing your phone PIN or password. On the phone, open **People** and tap **Approve with your screen lock**. It asks for your phone PIN or password once, to be sure that it is you.

From then on, Android's own dialog opens wherever QuitLock would ask for your phone PIN or password. If you cancel it, or it does not work, you can type the PIN or password as before. Which of a fingerprint, face, pattern or passcode it offers is up to the phone.

It changes only how you approve: a loosening change still waits out the delay, and still needs your partner if you have one. Your partner approves with their own PIN, password or computer.

> [!WARNING]
> Anyone who can unlock your phone can then approve as you. If your partner knows your pattern or passcode, or has a fingerprint on your phone, leave this off.

**Stop approving with the screen lock**, in the same place, turns it off at once. It also turns itself off when your computer sends your phone PIN or password again or you remove it, when you pair a new key, and when the phone's screen lock is removed.

## Forgotten phone PIN or password

It is the same as your key's, so it is forgotten for both. Rebuild the key from its recovery phrase under a new PIN or password (**Restore from a recovery phrase** in People, in the desktop app), then send the new one to the phone: in People, **Send the owner's…** (or **Send the partner's…**). Nothing else on the phone changes.

A key made before December 2026 may have a PIN or password the phone cannot type, such as one with an accented letter. QuitLock says so when it would send it; rebuild the key under a new one the same way.

## Lost key

If you have its recovery phrase, **Restore from a recovery phrase** brings it back. Otherwise:

1. On the phone, under **Leave or recover**, tap **Pair a new key**.
2. On the computer, with the phone plugged in and unlocked, open the desktop app's **Set up** page and choose **Make a new key**: setup pairs it with the phone.

The new key replaces every key on the phone and clears both phone PINs. In solo mode this is immediate. In partner mode the phone first waits the longer of the delay and 72 hours, so a partner cannot be dropped at once; **Stop waiting** cancels it. The phone stays armed and keeps its config, so the new key can loosen nothing without waiting out the delay.

## From the command line

```
quitlock key new <name>              # make one; shows its recovery phrase once
quitlock key list                    # names, public keys and fingerprints
quitlock key export <name> <file>    # copy the encrypted file out, for backup
quitlock key import <name> <file>    # and in, on another computer
quitlock key restore <name>          # rebuild a key from its recovery phrase
quitlock key phrase <name>           # show its recovery phrase again
quitlock key add --owner <name or public key>
quitlock key remove --owner <name or public key>
quitlock phone-secret send           # send your key's PIN or password to the phone; --partner for a partner's
```

**A lost key, paired again:** after **Pair a new key** on the phone, `quitlock key new <new name>`, then, with the phone plugged in and unlocked, `quitlock enrol`. Without a connection, use the device ID the phone shows: `quitlock enrol --to-file pair.qlb --device-id <ID> --config <your settings file>`, and import the file on the phone.

**For scripts,** `QUITLOCK_PASSPHRASE` supplies the PIN or password, and `QUITLOCK_KEY_DIR` (or `--key-dir`) says where key files are kept.
