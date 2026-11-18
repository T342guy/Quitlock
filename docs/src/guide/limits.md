# Known limits

QuitLock makes every way out slow, visible and deliberate. It does not make them impossible. In plain words:

- **A factory reset from recovery mode** removes QuitLock and wipes the phone.
- **A session with USB debugging** turns adb on while it lasts, at most 5 minutes. Sessions are opened only on the phone, logged and followed by a self-check, but they are a window. The plain Connect to PC uses the USB accessory and leaves adb off; on Windows, for now, USB debugging is needed.
- **Content inside apps that are not suspended** (social and messaging apps) is not filtered.
- **Browser detection** finds apps that declare they open web links. An app that shows web pages without declaring that is not recognised as a browser.
- **Apps already installed when you arm** are left alone, browsers included, unless they are on the blocklist. Uninstall other browsers before arming, or blocklist them.
- **An app installed while QuitLock's process is not running** may run for up to about 15 minutes before it is suspended.
- **Domain lists apply inside Chrome only,** and an allowlist entry cannot unblock a domain the DNS provider blocks.
- **Other devices** are unaffected.
- **Becoming device owner** requires temporarily removing accounts, and permanently removing extra users and profiles such as Samsung Secure Folder.
- **DNS filtering fails closed:** on a network that blocks DNS over TLS, the phone has no internet until it leaves that network. Arming checks that the DNS host works, so the phone must be online to arm.
- **Arming needs Chrome:** it is the one browser QuitLock manages.
- **A remote partner cannot see the phone,** so they cannot be sure the key enrolled as "partner" is theirs until they check the phone in person once.
- **A phone PIN or password is only as private as the moment it is typed:** someone watching the screen learns it. The approval screen keeps keyboards, screenshots and accessibility services out, and hides its keys from screen readers too.
- **Anyone with a recovery phrase can sign as that person.** It belongs on paper or in a password manager, never in a photo or a chat.

The [threat model](../design/threat-model.md) goes through each way out in detail.
