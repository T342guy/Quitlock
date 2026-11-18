# Partners

A partner is someone you trust to approve loosening changes with you. Each of you can approve with a key on your own computer, a phone PIN or password, or both.

## Adding a partner

On the phone: People, **Add a partner**. There are three ways:

- **A PIN or password on this phone.** Hand the phone to your partner; they choose one there in private. No computer needed.
- **Their computer, in person.** The phone waits 10 minutes for a key. Plug it into your partner's computer, tap Connect to PC, and they run `quitlock partner join` (or `quitlock setup`, then "Be someone's partner"). It makes their key, with its recovery phrase, and sends it. The phone and their computer show the same fingerprint, such as `266B 5A11 059C 338D`; you check them and confirm on the phone.
- **Their computer, far away.** You run `quitlock partner invite` and send them the file it writes. They run `quitlock partner join <invite>`, which makes their key and writes a reply file to send back. You run `quitlock partner accept <reply>`. Then compare fingerprints over a call.

Your partner cannot see the phone from far away. Only checking it in person once proves that it is really your phone and that they are its partner: you could otherwise have enrolled a second key of your own and read out its fingerprint.

## What changes

Adding a partner takes effect at once, since it only makes things stricter. From then on, a loosening change, an app update, an owner key change and an exit all need both of you. Tightening changes need only you.

You run the command as usual, for example `quitlock config push looser.toml`. The phone keeps it as a **waiting change**, shown with what it does, who has approved it and who still needs to, and a Cancel button. The CLI also writes it to a file such as `quitlock-config-20261116-0136.qlb`.

## Approving, three ways

1. **On the phone:** they tap **Approve as the partner** and type their phone PIN or password.
2. **In person, with their computer:** plug the phone into it, tap Connect to PC, and they run `quitlock partner review`. It shows the change in plain words, asks them to type `yes`, and sends their signature.
3. **Far away:** send them the file; it holds no secrets. They run `quitlock partner sign <file>`, which shows the same summary and adds their signature. They send it back and you run `quitlock send <file>`.

The phone holds one waiting change at a time, and it expires after 7 days. Approval does not shorten the delay: once both of you have approved, a loosening change still waits it out and can still be cancelled. A config change names the config it replaces, so what your partner is shown is exactly what the phone will change; if the phone's config has moved on since, the change is dropped.

## Removing the partner

`quitlock partner remove` needs both of you and waits out the delay. It removes the partner's key and phone PIN.
