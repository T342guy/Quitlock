---
title: "A group's own server"
description: "A group can run a server for itself, so its leaders can help from far away. How to join, what the group can see, and how to leave."
---

> [!TIP]
> **In short:** if your group runs its own QuitLock server, you can join it from your phone. Your leaders then see how QuitLock is doing on it, suggest changes, and approve yours from far away. Nothing they send does anything until you accept it with your phone PIN or password, and you can leave at any time with one tap. You never need a group: QuitLock works fully without one.

> [!WARNING]
> **This is a beta feature.** It works, but it is still being worked on: it may have bugs, and how the phone and the server talk may still change, so a group may have to update its server and its phones together. It has not been tried on a real phone over the internet yet ([Open items](../dev/open-items.md)). A fault in it cannot loosen your protection or stop you leaving, the group or QuitLock.

Partners approve a change on your phone or with a computer. That is hard when they live far away, or when two leaders help a whole group. For that, a group can run a small server of its own, called [QuitLock Circle](https://github.com/T342guy/Quitlock-circle). Someone in the group hosts it. QuitLock's makers do not run one, and never see any of it.

> [!IMPORTANT]
> Joining a group came with version 1.0.0-rc5. If your phone has no **Join a group**, [update QuitLock](everyday.md#updating-the-app) first.

## What the group can see

Your group's leaders can read all of this, and so can whoever runs the server:

- **How QuitLock is set:** whether it is armed, every setting with the sites and apps you listed, what is counting down and what waits for approval.
- **QuitLock's history,** all of it, also from before you joined: every change and approval, and the apps QuitLock suspended, by name.
- **The phone:** its model and Android version, and its condition, such as the battery and free storage.

**Never:** the sites you visit, the apps you use, your messages, your location, your key or your PIN. QuitLock does not record those at all, or keeps them where the server cannot reach.

The phone shows you this list, with its own details filled in, before you ask to join. Join only a group you trust with it, and remember the person who hosts the server.

## Joining

Do it before you arm, if your leaders will be your partners. On an armed phone, each partner after the first waits out the full delay.

You need the server's address from your leader, a phone that is set up, and your phone PIN or password.

1. On the phone, open QuitLock and tap **Join a group**. On an armed phone it is in **Settings**, **Extras**, **Your group**.
2. Type the address and a name. You sign in on the group's website with that name, and it need not be your real one. Read what the group will see, then tap **Ask to join**.
3. The phone shows a code. Read it to your leader, in person or on a call. They accept your phone only if their screen shows the same code. Until then the group sees only the name you typed and which phone it is.
4. When they accept, **Your group** opens on the phone, usually within a few seconds, and asks whether that leader may be **a new partner**. Ask them to read you their key's fingerprint, compare it with the one on your phone, and tap **Accept** only if it is the same.

**Accept** asks for your phone PIN or password. If the leader will not be your partner, tap **Decline**. You are in the group either way.

## What the group can send you

Everything waits under **Your group** until you answer it, and the main screen says how many there are. QuitLock shows no notification, so a leader who sends something should tell you.

- **A new partner:** a leader who offers to approve your changes ([Partners](partner.md)).
- **A suggested change** to your settings. It lists each change, whether it loosens or tightens protection, and when it would apply.
- **The app log, please:** a request for QuitLock's own log, to find a fault.

**Accept** needs your phone PIN or password, and **Decline** needs nothing. Accepting changes none of QuitLock's rules: a change that loosens protection still needs a partner, if you have one, and still waits out the delay, and you can still cancel it. A suggestion signed by a partner has their approval already.

## Approval from far away

This is what a group is best at. When you ask for a change on the phone, or request an exit, it waits for your partner as always ([Partners](partner.md#approving)). If they are a leader in your group, they see it on the website and approve it there. Your phone collects the approval when you open QuitLock, or within about 15 minutes, and the delay starts.

## On the website

You can sign in too, to see your own phone as your leaders do and to suggest changes to yourself from a bigger screen. Under **Your group**, tap **Get a sign-in code**, then open the address it shows and choose a password.

## Leaving

Under **Your group**, tap **Leave the group**. It works at once. Nobody has to approve it, and the server does not even have to be running. The server then deletes what it has of your phone. If it could not be told, the phone says so: ask a leader to remove your phone there.

Leaving the group changes nothing about your protection. Partners stay your partners, since removing one is a change that loosens protection ([Removing a partner](partner.md#removing-a-partner)). To leave QuitLock itself, see [Leaving](leaving.md). Removing QuitLock leaves the group too.

## When something is wrong

- **The server cannot be reached.** Your phone is as protected as before, and tries again by itself. **Sync now** tries at once.
- **Your phone will not take the address.** The server needs an address that works from anywhere, with `https`. One that works only on your home network will not do.
- **The group is gone from your phone.** A leader declined or removed it. The history says so, and you can ask to join again.
- **A partner you do not know.** Someone may have shown you a wrong key. A partner cannot loosen anything without you. Remove them ([Removing a partner](partner.md#removing-a-partner)), or, if you cannot, tap **Pair a new key**, which replaces every key ([Leaving](leaving.md#armed-and-the-key-is-lost)).

## Running a server

Hosting one is for someone in your group who is at home with servers: it needs a small computer that is always on, an internet address, and care, since it holds private things about people who trust you. [QuitLock Circle](https://github.com/T342guy/Quitlock-circle) says how. What a dishonest server could and could not do is in the [threat model](../design/threat-model.md#a-groups-own-server).
