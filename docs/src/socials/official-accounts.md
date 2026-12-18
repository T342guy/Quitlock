---
title: "Official accounts"
description: Where QuitLock is on social media, and how to tell its real accounts from fakes. It is on Bluesky as @quitlock.org, and not on X (Twitter).
---

> [!TIP]
> **In short:** QuitLock's one social media account is on Bluesky, as [@quitlock.org](https://bsky.app/profile/quitlock.org). QuitLock is **not on X (Twitter)**. An account there, or anywhere else not listed on this page, that says it is QuitLock is not official.

## Official accounts

| Where | Account | What it is for |
|---|---|---|
| Bluesky | [@quitlock.org](https://bsky.app/profile/quitlock.org) | News: releases, [advisories](../advisories/all.md) and changes worth knowing |
| GitHub | [T342guy/Quitlock](https://github.com/T342guy/Quitlock) | The code, the [downloads](https://github.com/T342guy/Quitlock/releases), bug reports and questions |
| Website | [quitlock.org](https://quitlock.org) | This book |

This page is the full list: an account that is not on it is not QuitLock's.

## Not on X (Twitter)

> [!WARNING]
> QuitLock has no account on X, formerly Twitter. Any account there that uses the QuitLock name or logo, or says it speaks for the project, is not official, however real it looks.

Do not trust what such an account says, do not follow its links, and never install anything it offers. Whoever you hear from, these stay true:

- **QuitLock is only downloaded from GitHub,** from the [releases page](https://github.com/T342guy/Quitlock/releases) ([Installing](../guide/install.md)).
- **QuitLock is free.** Nobody from the project will ask you for money for it, or for your recovery phrase, a key file, a PIN or a password.
- **There is no secret or paid way to remove an armed QuitLock early.** Anyone who offers one is lying; the ways out are on [Leaving](../guide/leaving.md).

## How to tell the Bluesky account is real

Look at the handle, not the name. The handle **@quitlock.org** is the project's own web address, and Bluesky only gives an account that handle once it has checked that the owner of quitlock.org set it up, so nobody else can take it. The display name can be anything, and anyone can copy the picture. A look-alike, such as a handle ending in `.bsky.social`, is not ours.

## Seen a fake account?

1. **Report it where you found it.** Use the site's own report option and choose impersonation.
2. **Tell us,** with a link to it: mention or message [@quitlock.org](https://bsky.app/profile/quitlock.org) on Bluesky, or start a discussion on [GitHub](https://github.com/T342guy/Quitlock/discussions).

## Other ways to follow

- **Bluesky, without an account:** the posts can be read in a browser without signing up, or followed as an RSS feed: `https://bsky.app/profile/quitlock.org/rss`.
- **GitHub:** signed in, open the [repository page](https://github.com/T342guy/Quitlock) and choose **Watch**, then **Custom**, then **Releases**, to get an email for each new release. Without an account, releases are also an Atom feed: `https://github.com/T342guy/Quitlock/releases.atom`.
- **On the phone:** whatever you follow, update from the desktop app's **Phone** page, with **QuitLock app** → **Update from GitHub…** ([Everyday use](../guide/everyday.md#updating-the-app)).

## From the command line

The handle is tied to the domain by a DNS record. Check that it names the project's account, `did:plc:rz5gvj6uwpfin5fox5a2bys5`:

```sh
dig +short TXT _atproto.quitlock.org             # Linux
nslookup -type=TXT _atproto.quitlock.org         # Windows
# "did=did:plc:rz5gvj6uwpfin5fox5a2bys5"
```

And that Bluesky gives that account the handle:

```sh
curl -s "https://public.api.bsky.app/xrpc/app.bsky.actor.getProfile?actor=quitlock.org"
# {"did":"did:plc:rz5gvj6uwpfin5fox5a2bys5","handle":"quitlock.org",...}
```
