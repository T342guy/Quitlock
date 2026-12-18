---
title: "Look and feel"
description: "The colours, type, shapes and icons the phone app and the desktop app share, and where each is set in the code."
---

Both apps follow the owner's design system (2026-12-16). This page lists what the code must keep in step between them: the colours, the type, the shapes and the icons. [Decisions](decisions.md#made-for-the-new-look-2026-12-16) says why.

## Colours

The desktop app's are in `desktop/gui/src/theme/palette.rs`, the phone app's in `android/app/src/main/res/values/colors.xml` (light) and `values-night/colors.xml` (dark), where a comment beside each colour names its token. Each token has a light and a dark value; the system's setting chooses, and the phone's Settings can also fix one.

| Token | For | Light | Dark |
|---|---|---|---|
| surface | behind everything | `#F5F3EE` | `#0E1416` |
| surface-raised | cards and dialogs | `#FFFFFF` | `#162024` |
| surface-sunken | wells, tracks, disabled buttons | `#EBE8E1` | `#090D0F` |
| line | card outlines and dividers | `#DDD9D0` | `#24323A` |
| line-strong | the edge of a control | `#7E8789` | `#5F6E74` |
| ink | text | `#121A1D` | `#ECEFEC` |
| ink-muted | secondary text, and "not armed" | `#4E5A5E` | `#A0ABAE` |
| petrol | armed, the brand, the main button | `#1A4F63` | `#79BFCF` |
| on-petrol | text on petrol | `#FFFFFF` | `#06161B` |
| petrol-soft | ground for armed and selected | `#DCEAEE` | `#13323B` |
| amber | a countdown's bar, never text | `#E8A23A` | `#F0B14D` |
| amber-ink | waiting, as text | `#875000` | `#F0B14D` |
| amber-soft | ground for waiting | `#FAEAD0` | `#3A2A12` |
| brick | lowering protection, what cannot be undone | `#A6311E` | `#F08A74` |
| brick-soft | ground for brick | `#F7DDD7` | `#3D1B15` |
| focus | the ring around what the keyboard is on | `#1A4F63` | `#F0B14D` |

- **Contrast:** text reaches 4.5:1 and control edges 3:1 on the grounds they are drawn on. The desktop's `text_and_controls_have_enough_contrast` test checks it.
- **Never colour alone:** a state also has a word, and where there is room an icon.
- **Brick is rare:** only for lowering protection once its delay is over, or for what cannot be undone.

## Type

Atkinson Hyperlegible Next (Regular, SemiBold, Bold) and Atkinson Hyperlegible Mono (Medium), from the Braille Institute, built into both apps. Where the files come from, and their hashes: `desktop/gui/assets/fonts/README.md`. The phone app has copies in `android/app/src/main/res/font/`, and a desktop test fails if they differ. On the phone the theme sets the font for every text, dialogs too, and `Look.kt` has the weights.

| Style | Size | Weight | For |
|---|---|---|---|
| h1 | 32 | bold | page titles |
| h2 | 24 | bold | the phone's state |
| h3 | 19 | bold | card titles |
| body | 16 | regular | text |
| body-sm | 14 | regular | secondary text |
| button | 15 | semibold | buttons |
| label | 13 | semibold | tags and badges |
| timer | 40 | mono, medium | the time left |

Words are in sentence case, buttons and badges too. The phone keeps the same sizes in sp, so they grow with the phone's font size, with buttons at 16 and the state at 30 to fit a narrow screen.

## Shapes

- **Spacing** on a 4 px grid.
- **Corners:** 6 for tags and text fields, 10 for buttons and notices, 16 for cards and dialogs.
- **Outlines, not shadows.** Only what floats, a dialog or a menu, has a shadow.
- **Buttons** are 40 px high on the desktop and 48 dp on the phone, for a finger. One filled button per screen; the others are outlined.
- **Dialogs** on the phone are the platform's, given the look by a dialog theme (`Theme.QuitLock.Dialog` in `themes.xml`), so how each behaves is unchanged.

## Icons

Simple line icons on a 24-unit grid, stroked 1.75 wide with round ends and joins, in the style the design system names (Lucide), but drawn for QuitLock. Each is a short SVG path in `desktop/gui/src/theme/icons.rs`. The desktop app reads the path and paints it; a new icon only needs its path, and the test there checks that it reads whole and stays on the grid.

The phone app has the icons it uses as vector drawables, `android/app/src/main/res/drawable/ic_*.xml`, each holding the same path. An icon changed in one app is copied to the other by hand.

The mark, a padlock whose round body is the bowl of a Q with an amber keyhole, is painted the same way on a 32-unit grid (`paint_logo` on the desktop, `ic_mark.xml` on the phone).

## The phone's parts

The phone app builds its screens in code on the platform's views. The small parts every screen uses (text, cards, buttons, rows) are in `QuitLockActivity.kt`, and the larger ones in `Look.kt`:

- **The state header,** at the top of the main screen: a disc with a lock, the state in large type, what it means, and the settings that matter. Petrol when armed, grey before.
- **A banded card,** with a band of a few words across its top, as for "Counting down" and "Waiting for approval". The time left is in the mono face over an amber bar.
- **The approval bar,** in the card of a change waiting for approval: how many approvals it has of how many it needs, and a disc with a check for each person who approved. The counting is `ApprovalTally` in `android/core`, with the same cases as the desktop's `desktop/core/src/tally.rs`. TalkBack reads the bar as one sentence.
