---
title: "Look and feel"
description: "The colours, type, shapes, movement, icons and logo the phone app, the desktop app and this site share, and where each is set in the code."
---

Both apps and this site follow the owner's design system of 2026-12-25. This page is the source for what the code must keep in step between them. [Decisions](decisions.md#made-for-the-islands-2026-12-25) says why.

The idea in one paragraph: a screen is a few **islands** on a darker ground. Nothing has an outline or a shadow; what belongs together shares an island. Colour is kept for what matters: violet for what holds, orange for what waits, rose for what lowers protection.

## Colours

The desktop app's are in `desktop/gui/src/theme/palette.rs`, the phone app's in `android/app/src/main/res/values/colors.xml` (light) and `values-night/colors.xml` (dark), and the site's in `docs/site/styles/tokens.css`, under the same names. The system's setting chooses the theme, and the phone's Settings can also fix one.

Three colours carry a meaning. Each has a fill, a soft ground and a colour for words:

| | Held | Waiting | Loosening |
|---|---|---|---|
| Says | armed, chosen, the main button | a countdown, something to approve | lowers protection, or something is wrong |
| Fill, light | `#5A45F2` | `#F08A24` | `#C4204A` |
| Fill, dark | `#6A56FF` | `#FFB05C` | `#FF6B86` |
| On the fill, light | `#FFFFFF` | `#1F1000` | `#FFFFFF` |
| On the fill, dark | `#FFFFFF` | `#2A1600` | `#2E0410` |
| Soft, light | `#E6E1FF` | `#FFEBD2` | `#FFE2E8` |
| Soft, dark | `#2A2549` | `#3A2817` | `#471B2B` |
| On soft, light | `#35219F` | `#5E2F00` | `#7E0E2C` |
| On soft, dark | `#D5CEFF` | `#FFD9AE` | `#FFC2CD` |
| As words, light | `#4A35DB` | `#8F4600` | `#B31A42` |
| As words, dark | `#B3A7FF` | `#FFB05C` | `#FF8DA2` |

The rest have none:

| Name | For | Light | Dark |
|---|---|---|---|
| ground | behind the islands | `#E6E3F0` | `#0E0D12` |
| island | what holds the content; dialogs and sheets | `#FFFFFF` | `#1C1A23` |
| well | sunk into an island: a field, a code | `#F3F1F9` | `#121117` |
| raised | an ordinary button | `#E9E6F4` | `#322F3D` |
| edge | the edge of a field or a tick box | `#7C7790` | `#77738A` |
| track | the ring's part still to come | `#F3DFC6` | `#3B2C22` |
| ink | words; the fill of the button that cancels | `#17151F` | `#F0EEF5` |
| ink soft | sentences under a title | `#443F54` | `#C6C2D0` |
| ink muted | labels and hints | `#5D586D` | `#A9A5B4` |
| focus | the ring around what the keyboard is on | `#5A45F2` | `#FFB05C` |

- **Contrast:** words reach 4.5:1, and the edges of controls 3:1, on the grounds they are drawn on. The desktop's `text_and_controls_have_enough_contrast` test checks it.
- **Never colour alone:** a state also has a word, and where there is room an icon.

## Type

**Inter** (Regular, SemiBold, Bold) for what is read, and **JetBrains Mono** for titles, states and numbers (ExtraBold) and for codes and fingerprints (Medium). Both are built into the apps. Where the files come from, and their hashes: `desktop/gui/assets/fonts/README.md`. The phone app has copies in `android/app/src/main/res/font/`, and a desktop test fails if they differ.

| For | Face | Phone | Desktop |
|---|---|---|---|
| the state, such as Armed | Mono ExtraBold | 40 | 48 |
| the time left | Mono ExtraBold | 37 | 45 |
| a screen's title | Mono ExtraBold | 24 | 28 to 32 |
| a sheet's or dialog's title | Mono ExtraBold | 22 | 28 |
| an island's title | Inter Bold on the phone, Mono ExtraBold on the desktop | 17 | 18 |
| text | Inter Regular | 15 to 16 | 15 to 16 |
| buttons | Inter Bold on the phone, SemiBold on the desktop | 16 | 15 |
| labels, tags | Inter SemiBold | 13 to 14 | 13 |
| fingerprints | Mono Medium on the desktop | | 13 |

ExtraBold is set a little tight, by 0.035 of its size. Words are in sentence case, buttons and tags too. The phone's sizes are in sp, so they grow with the phone's font size; every screen scrolls, and the ring grows with its words.

## Shapes

- **Islands** are 8 apart. Their corners are 24 on the phone and 18 on the desktop.
- **Other corners:** 16 for a button on the phone and 12 on the desktop, 14 for a field and a row, 9 for a tick box, 8 for a tag.
- **No outlines and no shadows.** Only a field, a tick box and the focus ring have a line.
- **Buttons** are 52 dp high on the phone and 42 px on the desktop:

| Button | Looks | For |
|---|---|---|
| Held | violet | the main step; at most one on a screen |
| Raised | grey | everything else |
| Cancel | ink, the strongest contrast there is | stopping a countdown, dropping a change |
| Loosening | soft rose | starting something that lowers protection |
| Plain | rose words, no ground | a way out that lowers no protection, such as leaving a group |

## The ring

A countdown is a rounded square whose outline fills from the middle of the top as time passes. Inside it are the time left, as `14:40:12`, and what happens at the end. It is `CountdownRing.kt` on the phone and `desktop/gui/src/theme/ring.rs` on the desktop, both drawn on the design's 236-unit square. Screen readers hear one sentence instead, with the time in words.

## Sheets

On the phone, a question comes in a **sheet** at the bottom of the screen, near the thumb: a title, what will happen, and buttons under each other (`Sheet.kt`). Back, and a tap beside it, close it and change nothing. The phone PIN or password panel (`SecretPad.kt`) is a sheet too. Two things keep Android's own dialog, given the look by a theme: **Recovery**, which uses as little of QuitLock's own code as it can, and the developer tools.

On the desktop, a dialog is an island in the middle of the window, over a darkened page.

## Motion

Only the phone app and the site move, and nothing they say depends on it. On the phone, `Motion.kt` holds all of it, and none of it runs while the phone's animations are off. On the site, a page rises into place as islands do, and [the glow](#the-site) follows a mouse; neither runs for people who ask for less motion.

| What | How long |
|---|---|
| Islands rise into place when a screen opens | 360 ms, 55 ms apart, from 14 dp below |
| The ring draws itself up to the time already passed | 900 ms; after that it moves once a second |
| A sheet comes up | 320 ms |
| A button gives a little when pressed | 120 ms, to 97 % |

The easing is `cubic-bezier(.2, .8, .2, 1)`. The desktop app does not move at all: egui cannot tell whether the system asks for less motion.

## Icons

Simple line icons on a 24-unit grid, stroked 1.75 wide with round ends and joins, in the style of Lucide but drawn for QuitLock. Each is a short SVG path in `desktop/gui/src/theme/icons.rs`. The desktop app reads the path and paints it; a new icon only needs its path, and the test there checks that it reads whole and stays on the grid.

The phone app has the icons it uses as vector drawables, `android/app/src/main/res/drawable/ic_*.xml`, each holding the same path. An icon changed in one app is copied to the other by hand.

## The logo

A cube with an orange shackle and a keyhole, both a padlock and a box. The shackle's legs go down into two sockets in the top, so it can lift and close. The drawings are in `docs/src/images/logo/`, and every file made from them, for both apps and the site, comes from one script:

```sh
(cd docs && npm ci) && node scripts/make-logos.mjs
```

- **The open padlock** (`padlock-open.svg`) means not armed. It is never the app's icon.
- **Small sizes** (`padlock-small.svg`, up to about 32 px) and **one colour** (`padlock-mono.svg`, for Android's themed icons and notifications) are drawings of their own, with less detail.
- **Beside it,** the name QuitLock is in JetBrains Mono ExtraBold.

## The phone's parts

The phone app builds its screens in code on the platform's views. The small parts every screen uses (text, islands, buttons, rows) are in `QuitLockActivity.kt`, the larger ones in `Look.kt`, and the main screen's islands in `HomeViews.kt`:

- **The state,** at the top of the main screen: a square with a lock, the state in large type, what it means, and what the self-check found. Violet when armed, grey before.
- **A banded island,** with a band of a few words in orange across its top, as for "Waiting for approval".
- **A notice,** a few words on a soft ground with an icon, for what to know before going on.
- **The approval bar,** in the island of a change waiting for approval: how many approvals it has of how many it needs, and a disc with a check for each person who approved. The counting is `ApprovalTally` in `android/core`, with the same cases as the desktop's `desktop/core/src/tally.rs`. TalkBack reads the bar as one sentence.

## The site

The book is built with Starlight, whose own styles are in cascade layers, so the site's plain CSS wins over them without tricks. It is in `docs/site/styles/`:

- **`tokens.css`:** the colours and the type, and which of Starlight's names each stands for.
- **`frame.css`:** what is around a page: the header, the two lists, the page's island and the glow.
- **`content.css`:** what Markdown becomes: notices, tables, code.
- **`home.css`:** the home page. `docs/src/index.md` stays plain Markdown in `<div>`s with a class.

**The glow** is four soft lights on the ground behind the islands, seen in the gaps and through the home page's first island. A mouse draws them after it, orange first. For touch, and for people who ask for less motion, they stay where they are. A second copy lies over the page, cut down to the ground around the header (`.ql-frame` in `frame.css`): the page scrolls out of sight under it with its corners still round, and the glow has no edge there. Both are in `docs/site/components/PageFrame.astro`, the one part of Starlight that is replaced.

**The fonts** come from the `@fontsource` packages and are served by the site itself. A page loads nothing from another host.

A notice that starts with bold words, such as "In short:", has its title already, so the site does not add "Tip" above it (`docs/site/markdown.mjs`). Warnings also have a sign, so that the colour does not say it alone.

## The desktop's parts

In `desktop/gui/src/theme/`: `widgets.rs` has the page, islands, dialogs, notices, tags and change lines, `controls.rs` the buttons, fields, segments and tick boxes, and `parts.rs` what the pages share, such as the state header and the approval bar. `desktop/gui/src/app/frame.rs` draws what is around every page: the header with the connection, the rail of icons, and the footer with the phone's state.
