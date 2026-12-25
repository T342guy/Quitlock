# Fonts

Inter, by the Inter project, for what is read, and JetBrains Mono, by JetBrains, for titles, timers and codes. Both are under the SIL Open Font License 1.1 (the `OFL-*.txt` files here). The desktop app builds them in. The phone app has the same files in `android/app/src/main/res/font/`, renamed as Android needs (`inter_regular.ttf`, `inter_semibold.ttf`, `jetbrains_mono_medium.ttf`, `jetbrains_mono_extrabold.ttf`); a test in `src/theme/fonts.rs` checks that they stay the same. The phone also has `inter_bold.ttf`, for the titles of its islands.

| File | From | SHA-256 |
|---|---|---|
| `Inter-Regular.ttf` | [rsms/inter v4.1](https://github.com/rsms/inter/releases/tag/v4.1), `Inter-4.1.zip`, `extras/ttf/` | `40d692fce188e4471e2b3cba937be967878f631ad3ebbbdcd587687c7ebe0c82` |
| `Inter-SemiBold.ttf` | same | `78a843fade9d4612a5567302fb595b56976eb5fcebf4fea5a5912d638bafcde3` |
| `Inter-Bold.ttf` (the phone only) | same | `288316099b1e0a47a4716d159098005eef7c0066921f34e3200393dbdb01947f` |
| `JetBrainsMono-Medium.ttf` | [JetBrains/JetBrainsMono v2.304](https://github.com/JetBrains/JetBrainsMono/releases/tag/v2.304), `JetBrainsMono-2.304.zip`, `fonts/ttf/` | `31c92d01a8a08528b718a43addf0ad3df0af2ca4b7b3290a452f70f358e14d3d` |
| `JetBrainsMono-ExtraBold.ttf` | same | `8e501d3a6a883e83ea4f7852804fb0894cebdd67751bb1006b37a476cef34cd6` |

Why these fonts: docs/src/dev/look.md.
