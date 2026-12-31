---
title: "Content inside apps"
description: "What social media, AI chat sites and other apps still show on a phone with QuitLock, what nobody has tested yet, and how to block a whole service."
---

> [!TIP]
> **In short:** QuitLock blocks adult sites, not posts. X (Twitter) and Bluesky are not filtered at all, and most other apps are untested. Some AI chat sites get past the default DNS filter too. If a service is a problem for you, **Block a service** in Settings blocks its app and its web sites together, at once.

## Why apps are different

QuitLock's DNS filter works by address: it stops the phone from reaching sites known for adult content. A social media app keeps all its posts, adult or not, at the same few addresses. The filter can block all of them or none of them, and blocking them all would block the app.

The browser settings that catch more, such as SafeSearch and your own site lists, apply only inside [supported browsers](browsers.md), not in other apps. One thing does reach web pages that open inside other apps: QuitLock's list of [search engines, web proxies and web archives](browsers.md#sites-quitlock-blocks).

So what an app shows depends mostly on the app itself: whether it marks adult content, whether it hides what it marks, and whether that setting can be switched back on.

## What is known so far

| App | Result | What was seen |
|---|---|---|
| X (Twitter), app and web site | <span class="ql-tag no">Not filtered</span> | Explicit images load, the same in both |
| Bluesky, app and web site | <span class="ql-tag no">Not filtered</span> | Images marked as explicit load, the same in both |
| AI role-play chat sites | <span class="ql-tag no">Not filtered</span> | The default DNS filter refused none of the 14 tried ([below](#ai-chat-sites)) |
| Pinterest | <span class="ql-tag todo">Untested</span> | Its rules do not allow adult content ([below](#what-the-rules-say)) |
| Play Store, F-Droid | <span class="ql-tag todo">Untested</span> | The Play Store's rules do not allow adult apps; F-Droid has no label for them ([below](#what-the-rules-say)) |
| Every other app | <span class="ql-tag todo">Untested</span> | [Still to be found out](../dev/manual-checks.md#content-inside-apps-added-2026-12-23) |

### X (Twitter)

Seen by the project owner (reported 2026-12-25): explicit images load, in the app and on the web site alike. QuitLock does not filter X.

Two days earlier, images that X marks as explicit had shown a loading error instead. Why is not known, but nothing points to QuitLock: the DNS filters block none of the addresses X is known to use, then or now ([Platform facts](../dev/platform-facts.md), items 38 and 40). It may have been X itself, whose [rules](https://help.x.com/en/rules-and-policies/adult-content) say that people under 18, or with no birth date on their profile, cannot open marked posts. Whatever X hides, it can show again without notice, so do not count on it.

### Bluesky

Seen by the project owner (reported 2026-12-23): Bluesky is not filtered. Images marked as explicit still load, in the app and on its web site alike, so blocking the app alone does not help. Bluesky has its own switch for adult content, in its moderation settings, but it can be turned back on at any time, and QuitLock has no way to lock it.

QuitLock has asked Bluesky for one: a setting that a device manager such as QuitLock could use to keep adult content off on that phone ([Bluesky issue 12854](https://github.com/bluesky-social/social-app/issues/12854), opened 2026-12-23). It is only a request so far. If Bluesky adds it, QuitLock would still need an update to use it.

### AI chat sites

Seen by the project owner (reported 2026-12-25): a site for role-play chats with AI characters, some of them explicit, opened in Chrome and in Vivaldi.

Unlike a social media app, such a site has an address of its own, so a DNS filter can block it. The default one, Cloudflare's filter for families, does not yet: it refused none of the 14 such sites tried that day. The fallback, CleanBrowsing's adult filter, refused 11 of them ([Platform facts](../dev/platform-facts.md), item 40). QuitLock's [own list of sites](browsers.md#sites-quitlock-blocks) is for search engines and for sites that show copies of other pages, not for adult sites, so it is Cloudflare that has to add them. The project owner asked it to on 2026-12-25. Chrome's own adult-site filter, which goes by Google's list, missed the reported site as well.

Until then there are two ways to block them:

- **Add the site to Blocked sites** in Settings. It applies at once, in Chrome and Vivaldi.
- **Change the DNS filter** to `adult-filter-dns.cleanbrowsing.org`, with `family.cloudflare-dns.com` as the fallback. On the phone, empty the fallback first, since the two may not come from the same provider. This covers every app, but any change of DNS filter counts as loosening, so it waits out the delay, and in partner mode it needs your partners. That filter also refuses some sites that are not adult sites, a sex education site among them, and **Allowed sites** cannot undo that.

### What the rules say

These come from each service's own published rules, read 2026-12-23. Nobody has checked them on an armed phone, and rules do not catch everything.

- **Pinterest** says it is not a place for sexual content, and removes it or shows it to fewer people. It allows some nudity, for example in art ([Community guidelines](https://policy.pinterest.com/en/community-guidelines)).
- **The Play Store** does not allow apps that contain or promote pornography. Apps where people post their own content, such as X, can still be there ([Google's policy](https://support.google.com/googleplay/android-developer/answer/9878810?hl=en)).
- **F-Droid** says it considers whether an app suits everyone, children included, before taking it in ([Inclusion policy](https://f-droid.org/docs/Inclusion_Policy/)). It has no label for adult content. It does carry apps for browsing sites that host some, such as Pixiv, and QuitLock's recommended settings let apps from F-Droid run. Two of the Pixiv apps go around the DNS filter, so QuitLock suspends them from version 1.0.0-rc4 on ([Apps QuitLock allows and blocks](app-lists.md#the-standard-blocklist)).

## What you can do now

- **Block a service.** For X, Bluesky, Reddit, Tumblr and Pixiv, **Block a service** in Settings adds the app to **Blocked apps** and its web sites to **Blocked sites** in one step. These are offered because people post their own content there and neither DNS filter blocks them; nothing is blocked until you choose it. It applies at once, and unblocking waits out the delay ([Everyday use](everyday.md#blocking-a-service)).
- **Block any other app** yourself: add it to **Blocked apps**, and its web site to **Blocked sites**. Otherwise the same posts can be opened in the browser.
- **Turn off adult content in the app's own settings,** if it has a switch for it. QuitLock cannot hold that switch in place, so this helps only as long as you leave it alone.

## Help find out

The list of [what is still to be found out](../dev/manual-checks.md#content-inside-apps-added-2026-12-23) covers more apps and questions. If you already know how an app behaves on an armed phone, start a [discussion on GitHub](https://github.com/T342guy/Quitlock/discussions) and say:

- which app, and whether you used the app itself or its web site;
- what loaded and what did not. You do not need to name accounts or posts, and please leave out pictures;
- your phone, its Android version, the QuitLock version and the DNS filter you use.

> [!IMPORTANT]
> Please do not go looking for adult content to help with this. Which settings an app has, and whether they can be locked, is just as useful to know.
