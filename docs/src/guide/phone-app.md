---
title: "The phone app"
description: "The phone app's screens: the main screen with its state and any countdown, the three tabs of Settings, the countdown notification, and changing a setting on the phone."
---

> [!TIP]
> **In short:** the main screen always shows whether QuitLock is armed, and any countdown, which anyone holding the phone can cancel. Settings shows the protection in force, under **Protection**; a change made there goes through the same delay as any other.

## The main screen

From the top:

- **Status:** one of four states in large type, each with one sentence on what comes next. Armed shows a closed lock on violet; the others an open lock on grey.
  - **Not set up:** QuitLock is not the device owner. Set it up from your computer ([Setting up a phone](setup.md)): the desktop app's **Set up** page, or `quitlock setup`, which the phone names.
  - **Almost set up:** QuitLock is the device owner, but your computer has not sent your key and settings yet. Run setup again, in the desktop app or with `quitlock setup`.
  - **Not armed:** ready. Nothing is enforced until you tap **Arm**.
  - **Armed.**

  When armed, the sentence says what loosening takes, such as "Loosening any of it needs a partner, and then waits 24 hours", and the line below says what the self-check found, such as **All protections in place**. Tap it for the details. While the phone uses the fallback filter, because the DNS filter does not answer, it says so here.
- **Counting down:** a loosening change waiting out the delay, with the time left inside a ring that fills as it runs, and **Cancel this change**. That asks once, then drops the change at once, and needs no key, PIN or password.
- **Show countdowns in your notifications?** Once the phone is armed, on Android 13 and later, until you answer: **Allow notifications** or **Not now** ([Notifications](#notifications)).
- **Waiting for approval:** a change that still needs someone, with what it changes, then an **approval bar**: how many approvals it has of how many it needs ("1 of 2 approvals"), and a circle for each person, with a check once they have approved. The owner is marked Owner, and each partner by the start of their key's fingerprint, as on the People screen. Then when it expires, the Approve buttons and Cancel. For a new partner's key, **Confirm the new partner** shows its fingerprint to check against their computer first. Whoever still has to approve but has no phone PIN or password here is told how to approve instead, on their computer or, for a leader of your group, on its website. TalkBack reads the bar as one sentence: who has approved and who still needs to.
- **Time to look for an update:** once a week, which version you have and how to get a newer one ([Update reminder](#update-reminder)).
- A short list of other screens:
  - **People:** the change waiting for approval, as on the main screen, so a new partner's key can be confirmed right there; the owner and every partner (up to ten), their key fingerprints, whether each one's phone PIN or password is on the phone, and the partners' rule in words; **Add a partner** first among its buttons (filled while there is none), then **Add another partner**.
  - **Add a partner**, once the phone is set up and until it has one: opens People with the two ways to add one, in person or far away ([Partners](partner.md#adding-a-partner)).
  - **Your group** (beta): the group you joined, with how many things it sent that you have not answered; or **Join a group**, until you arm (later it is in Settings, under **Extras**). It shows what the group sent, with **Accept** and **Decline**, when it last synced, the leaders and which of them are your partners, a sign-in code for the website, and **Leave the group** ([A group's own server](group.md)).
  - **Checks and apps:** what the self-check found, a fix for battery optimization, and the apps QuitLock has suspended, each with why and **Allow**, which opens the review of that change. **Choose apps…** lists the others too.
  - **History:** recent changes from the event log. The desktop app's History page shows all of it.
  - **Leave or recover:** how to leave, Request exit, Pair a new key, and Remove now (when not armed, and in dev builds).
- **Computer:** whether a computer is connected. On an armed phone, **Allow USB debugging (5 min)** for a computer that cannot use the USB accessory ([Everyday use](everyday.md#reaching-the-phone)); while it is on, the time left and **Turn off USB debugging**. With Wi-Fi on, it says so and shows the phone's address, or what is in the way: no Wi-Fi network, or, on Android 17 and later, **Allow the local network** ([Without a cable](desktop-app.md#without-a-cable)). **Import bundle from file** is here too.

The state and any countdown are always on the main screen, and cannot be hidden. The settings button at the top right opens Settings.

If the main screen will not open, or has crashed twice in 10 minutes, QuitLock opens **Recovery** instead; long-pressing QuitLock's icon offers it too. It shows the state and the device ID, and has the ways out on a plain screen of its own: **Import bundle from file**, **Pair a new key**, **Remove now** (when not armed), and **Leave or recover**. It lifts no protection by itself ([Leaving](leaving.md#the-app-stops-working)).

## Settings

Three tabs. Nothing in **App** or **Extras** can loosen protection, and a change made in **Protection** goes through the same rules and the same delay as any other.

### App

- **App icon and theme:** the padlock, or a stop sign with a keyhole; the system's theme, light or dark. A new icon shows on your home screen and at the top of QuitLock, while Android's own settings keep showing the padlock. Some home screens move a changed icon to a new place. Whichever you choose, it is there and it says QuitLock: there is no way to hide it.
- **Entries in History** and **24-hour clock in History.**
- **Keep the screen on** while a computer is connected or USB debugging is allowed, and QuitLock is showing.
- **Notifications:** Android's own settings for the notification of a countdown ([Notifications](#notifications)), and for the one shown while a computer is connected.
- **Save a copy:** the history as a file (`quitlock log verify <file>` checks it on a computer), a plain-text status report for someone helping you, or the app log. The app log says what QuitLock did and where it went wrong; attach it when you report a bug. It says which phone and Android version you have and names the apps QuitLock checked or suspended, but holds nothing about what you browse or how you use your apps. Android's own save dialog asks where; QuitLock needs no storage permission.
- **About:** version and build, package, device ID, key fingerprints, licence.

Animations follow your phone's own setting (on most phones, **Accessibility**, **Remove animations**).

### Protection

Every setting in force, in plain words. Tap one to change it ([Changing a setting on the phone](#changing-a-setting-on-the-phone)).

### Extras

What QuitLock can do besides, each off until you turn it on, except the reminder:

- **Connect over Wi-Fi:** lets a computer that you set up for it connect without a cable, while QuitLock is open ([Without a cable](desktop-app.md#without-a-cable)). It is on or off at once. While it is on, **Forget computers on Wi-Fi** shuts out every computer set up for it, for example one you lost; each can be set up again over a cable.
- **Approve with fingerprint or screen lock:** instead of typing your phone PIN or password ([Keys, PINs and passwords](keys.md#approving-with-your-screen-lock)).
- **Your group** (beta): join a group's own server, or open the one you are in ([A group's own server](group.md)).
- **Weekly update reminder** ([below](#update-reminder)).

## Notifications

While a change that lowers protection counts down, QuitLock can show it in your notifications: what the change is, the time left counting down, and **Cancel this change**, which opens the main screen and asks you to confirm, as the button there does. The notification goes away when the countdown ends or is cancelled. On the lock screen it says only that a change is counting down.

On Android 13 and later QuitLock must be allowed to show notifications. The main screen asks once, after arming; later, **Settings**, **App**, **Countdowns** opens the place to allow them. Allowing them also shows the notice while a computer is connected or USB debugging is on, and for the 3 minutes a computer can still connect over Wi-Fi after you leave QuitLock. If you do not allow them, nothing else changes: the main screen always shows a countdown, and the countdown never depends on the notification.

### Update reminder

QuitLock does not look for updates itself, so once a week it reminds you to. The reminder says when a week has passed, not that there is something new: a new version can be days or months away.

- **On the main screen,** a card says which version you have and since when. **See the newest version** opens QuitLock's release page in your browser, where you can compare. **Remind me in a week** puts the card away. To install a newer version, use the desktop app ([Updating the app](everyday.md#updating-the-app)).
- **In your notifications,** if they are allowed, silently and once a week until you answer the card. Android 12 and earlier allow them from the start.

It shows on a phone that is set up, armed or not, and the week starts again after every update. To turn both off, use **Settings**, **Extras**, **Weekly update reminder**.

## Changing a setting on the phone

Open **Settings**, **Protection**, and tap what you want to change: the delay, the DNS filter and its fallback (from another provider, or none), SafeSearch, incognito, Chrome's filter of adult sites, which apps may run, or a list. What you edited says **Changed**. Nothing changes on the phone until you review and approve it. **Choose apps** blocks or allows the apps on this phone by name ([below](#choosing-apps)), and **Block a service** adds a social media service's app and web sites to the blocked lists in one step ([Everyday use](everyday.md#blocking-a-service)).

Once something is changed, a bar at the bottom says when it would take effect, with **Review** beside it. The review shows:

- **What changes:** each change on a line of its own, marked **tightens** or **loosens**. An app is shown with its name and its package ID, the name Android knows it by.
- **When:** a change that only tightens applies at once. Anything else waits out the delay, and in partner mode needs your partner first.
- **If you mix the two:** everything waits together. To have the stricter part now, send it on its own first.

**Approve and send** asks for your phone PIN or password, the same as your key's, or for your [screen lock](keys.md#approving-with-your-screen-lock) if you turned that on; without one on the phone, the screen says so before you edit anything, and the button stays off. It works like a change the desktop app sends with **Send to approve on the phone**. When the change then waits for your partners, it says how they approve it, on the phone or on their computers, and **OK** opens the main screen, where it is shown.

### Choosing apps

**Choose apps**, in **Settings**, **Protection** and in **Checks and apps**, lists the apps on the phone by name, with a search field:

- **Block** has the apps that run now. Blocking one only tightens, so on its own it applies at once.
- **Allow** has the apps QuitLock keeps from running, each with why. Allowing one loosens, so it waits out the delay.

Tick the apps you want, then **Review**. Tick one again to leave it as it was.

Under each name is where the app came from, such as the Play Store. An app picks its own name, so two can have the same one: then the package ID is shown as well. Apps the phone needs, such as its settings and its keyboard, are not offered for blocking, and neither is an app you cannot open, unless QuitLock has suspended it. For an app that is not on the phone yet, add its package ID to **Blocked apps** or **Allowed apps** in **Settings**, **Protection**.

The list is read when you open the screen. QuitLock does not keep it or log it.

## Dev builds

> [!NOTE]
> These are for testing QuitLock, not for real use.

A **dev build** shows Dev at the top, can be removed instantly even when armed, and has **Developer tools** in Settings:

- **Open developer tools**: the app's inner state, the event log with its chain checked, and buttons to finish or shorten a countdown and to run checks.
- **Tester mode**: the dev build then behaves as a release, and shows Dev · tester mode ([Building](../dev/building.md#tester-mode)). It can be switched while armed.
- **Disarm now (dev build)**: undoes every setting at once and keeps the keys and config, so the phone can be armed again.
- **Remove now (dev build)**: removes QuitLock at once, armed or not, in tester mode too.

None of this exists in a release build.
