# Security policy

QuitLock is a commitment tool: it exists to make leaving slow, visible and deliberate. A flaw that lets an armed phone be freed early, quietly, or by the wrong person defeats the point of it, so such reports are very welcome.

## Reporting a vulnerability

**Please do not open a public issue for a security problem.**

Report it privately through GitHub: on this repository's **Security** tab, choose **Report a vulnerability** ([direct link](https://github.com/T342guy/Quitlock/security/advisories/new)). Only the maintainer sees the report.

Include what you can of:

- what an attacker could do, and who the attacker is (the phone's owner trying to leave early, another app on the phone, someone with the phone in hand, someone on the computer);
- the steps to reproduce it, with the build (release, or dev and whether tester mode was on), the versions of the app and of the desktop program you used (the CLI or the desktop app), and the phone and Android version;
- whether it needs adb, root, a debugging window, physical access or a particular phone maker;
- the skill it takes to use (for example, someone who follows a guide, a software engineer, a security expert). <!--Important, as if it's a low skill level, it must be patched ASAP -->

*Note: if the vulnerability is outside the project's reach, in a system QuitLock depends on (for example Android's device policy manager or another Android API) or elsewhere, please say so clearly in your report so the maintainers can track the issue internally. We recommend that you also report it to that system's maintainers for a proper fix, citing QuitLock as the example.*

QuitLock is maintained by one person. You can expect an acknowledgement within a week, and a fix or a plan within 30 days for anything that defeats an armed phone. You will be credited in the release notes unless you ask not to be. Please give a reasonable time for a fix before publishing details.

## Supported versions

| Version | Supported |
|---|---|
| The latest release | Yes |
| The `dev` branch | Yes: reports against it are welcome |
| Older releases | No: update from the desktop app's Phone page, or with `quitlock update` |

Dev builds (`org.quitlock.dev`), in tester mode or not, and the old tester builds (`org.quitlock.tester`) can be removed at once **by design**: that is not a vulnerability. Report a problem in them only if it also affects a release build.

## What counts

In scope, for example:

- An armed release build removed, disarmed or bypassed without waiting out the delay or without the signatures the config requires: the DNS filter, browser policy settings, app suspensions, user restrictions or device owner.
- A bundle accepted that should be refused: a bad or missing signature, a replay, another phone's bundle, a loosening change without the partner.
- adb or USB access while armed outside an allowed debugging window, or a debugging window used to change something without it being undone and recorded.
- Event history altered or hidden without the hash chain showing it. <!--not critical-->
- The CLI or the desktop app leaking a key, a recovery phrase, a PIN or a password, or the phone leaking a phone PIN or password. <!--Important for partner mode; could find it and make a change without the partner-->
- Another app on the phone reaching QuitLock's link, receivers or data.

Out of scope, because they are documented limits ([Known limits](https://quitlock.org/guide/limits.html), [Threat model](https://quitlock.org/design/threat-model.html)):

- A factory reset, from Settings or from recovery mode.
- Starting the phone in safe mode, which is not blocked.
- Content inside apps that are not suspended (for example YouTube, Reddit or X), and other devices.
- Ways out that need root, an unlocked bootloader or a modified system image.
- Someone who already holds the owner's key and its PIN or password, or a recovery phrase.

If you are not sure, report it anyway.

### Terms

- A **circumvention technique** gets around the locks in place without disarming or removing QuitLock: turning on a built-in VPN, for example.
- A **circumvention vulnerability** is more serious: it lets QuitLock be disarmed or removed without the authorisation the config requires.

## Handling keys

Never send a real key file, recovery phrase, PIN or password in a report. A test key made with `quitlock key new` is enough to show any problem with signing.
