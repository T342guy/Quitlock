---
title: "Content inside apps"
description: "What social media and other apps still show on a phone with QuitLock: what has been seen on X (Twitter) and Bluesky, and what nobody has tested yet."
---

> [!TIP]
> **In short:** QuitLock blocks adult sites, not posts. On X (Twitter), images marked as explicit have been seen not to load, but unmarked ones do. Bluesky is not filtered at all. Most other apps are untested. If an app is a problem for you, add it to **Blocked apps**: that works today, for any app QuitLock can suspend.

## Why apps are different

QuitLock's DNS filter works by address: it stops the phone from reaching sites known for adult content. A social media app keeps all its posts, adult or not, at the same few addresses. The filter can block all of them or none of them, and blocking them all would block the app.

The browser settings that catch more, such as SafeSearch and your own site lists, apply only inside [supported browsers](browsers.md), not in other apps.

So what an app shows depends mostly on the app itself: whether it marks adult content, whether it hides what it marks, and whether that setting can be switched back on.

## What is known so far

**Filtered in part** means some adult content was seen not to load. It does not mean the app is safe to rely on.

| App | Result | What was seen |
|---|---|---|
| X (Twitter) | <span class="ql-tag todo">Filtered in part</span> | Images marked as explicit show a loading error. Anything not marked still loads |
| Bluesky, app and web site | <span class="ql-tag no">Not filtered</span> | Images marked as explicit load, the same in both |
| Pinterest | <span class="ql-tag todo">Untested</span> | Its rules do not allow adult content ([below](#what-the-rules-say)) |
| Play Store, F-Droid | <span class="ql-tag todo">Untested</span> | The Play Store's rules do not allow adult apps; F-Droid has no label for them ([below](#what-the-rules-say)) |
| Every other app | <span class="ql-tag todo">Untested</span> | [Still to be found out](../dev/manual-checks.md#content-inside-apps-added-2026-12-23) |

### X (Twitter)

Seen by the project owner (reported 2026-12-23): images that X marks as explicit do not load, and show a loading error in their place. Images that are not marked load as usual, including suggestive ones and explicit ones nobody has marked.

Why the marked images fail is not known. The DNS filters do not block the addresses X is known to serve its images from ([Platform facts](../dev/platform-facts.md), item 38), so it may be something X does itself. X's [rules](https://help.x.com/en/rules-and-policies/adult-content) say that people under 18, or with no birth date on their profile, cannot open marked posts, which is one possible reason. It could change with the account or without notice, so do not count on it.

Signed out, X is thought not to show explicit content at all. That has not been checked on an armed phone.

### Bluesky

Seen by the project owner (reported 2026-12-23): Bluesky is not filtered. Images marked as explicit still load, in the app and on its web site alike, so blocking the app alone does not help. Bluesky has its own switch for adult content, in its moderation settings, but it can be turned back on at any time, and QuitLock has no way to lock it.

QuitLock has asked Bluesky for one: a setting that a device manager such as QuitLock could use to keep adult content off on that phone ([Bluesky issue 12854](https://github.com/bluesky-social/social-app/issues/12854), opened 2026-12-23). It is only a request so far. If Bluesky adds it, QuitLock would still need an update to use it.

### What the rules say

These come from each service's own published rules, read 2026-12-23. Nobody has checked them on an armed phone, and rules do not catch everything.

- **Pinterest** says it is not a place for sexual content, and removes it or shows it to fewer people. It allows some nudity, for example in art ([Community guidelines](https://policy.pinterest.com/en/community-guidelines)).
- **The Play Store** does not allow apps that contain or promote pornography. Apps where people post their own content, such as X, can still be there ([Google's policy](https://support.google.com/googleplay/android-developer/answer/9878810?hl=en)).
- **F-Droid** says it considers whether an app suits everyone, children included, before taking it in ([Inclusion policy](https://f-droid.org/docs/Inclusion_Policy/)). It has no label for adult content. It does carry apps for browsing sites that host some, such as Pixiv, and QuitLock's recommended settings let apps from F-Droid run. Two of the Pixiv apps go around the DNS filter, so versions of QuitLock after 1.0.0-rc3 suspend them ([Apps QuitLock allows and blocks](app-lists.md#the-standard-blocklist)).

## What you can do now

- **Block the app.** Add it to **Blocked apps** in Settings. It is suspended at once, and unblocking it waits out the delay ([Everyday use](everyday.md)).
- **Block its web site too,** under **Blocked sites** in Settings. Otherwise the same posts can be opened in the browser.
- **Turn off adult content in the app's own settings,** if it has a switch for it. QuitLock cannot hold that switch in place, so this helps only as long as you leave it alone.

## Help find out

The list of [what is still to be found out](../dev/manual-checks.md#content-inside-apps-added-2026-12-23) covers more apps and questions. If you already know how an app behaves on an armed phone, start a [discussion on GitHub](https://github.com/T342guy/Quitlock/discussions) and say:

- which app, and whether you used the app itself or its web site;
- what loaded and what did not. You do not need to name accounts or posts, and please leave out pictures;
- your phone, its Android version, the QuitLock version and the DNS filter you use.

> [!IMPORTANT]
> Please do not go looking for adult content to help with this. Which settings an app has, and whether they can be locked, is just as useful to know.
