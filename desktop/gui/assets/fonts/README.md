# Fonts

Atkinson Hyperlegible Next and Atkinson Hyperlegible Mono, from the Braille Institute, under the SIL Open Font License 1.1 (the `OFL-*.txt` files here). The desktop app builds them in. The phone app has the same files in `android/app/src/main/res/font/`, renamed as Android needs (`atkinson_regular.ttf`, `atkinson_semibold.ttf`, `atkinson_bold.ttf`, `atkinson_mono.ttf`); a test in `src/theme/fonts.rs` checks that they stay the same.

| File | From | SHA-256 |
|---|---|---|
| `AtkinsonHyperlegibleNext-Regular.ttf` | googlefonts/atkinson-hyperlegible-next @ 7925f50f, `fonts/ttf/` | `88ed5c31a71584c7772963b02d04bef1eb7e3d2e9c8b9cb204339b1f82cf432c` |
| `AtkinsonHyperlegibleNext-SemiBold.ttf` | same | `8e2fff779f35ac25239656bb0f3b2bd35959a2009e3dd21a12141c3b9030362b` |
| `AtkinsonHyperlegibleNext-Bold.ttf` | same | `994414047df66bb4998d01c1cb1eeb4a2ddc4622d1aa56bbb8adbeca7645b041` |
| `AtkinsonHyperlegibleMono-Medium.ttf` | googlefonts/atkinson-hyperlegible-next-mono @ 154d5036, `fonts/ttf/` | `43ee765e4c582789a77a032e0e8fb7ca119684ce99402df5f044f20afe84fb06` |

Why these fonts: docs/src/dev/look.md.
