# Test fixtures

`signed-v2.apk.bin` and `signed-v3.apk.bin` are tiny ZIP files (not working
apps) signed by `apksigner` from Android build-tools 37.0.0, with keys made
for this purpose and then thrown away. `unsigned.zip.bin` is the same ZIP
before signing. The `.bin` suffix keeps them clear of the `*.apk` ignore rule.

The expected certificate digests in `src/apk.rs` come from
`apksigner verify --print-certs`, not from this project's code:

| File | Scheme | Signer certificate SHA-256 |
|---|---|---|
| `signed-v2.apk.bin` | v2 | `fbffa6e2d6b7c354b2b820f76c4939b33d002ede232e5b5cf3d44c62f05637d4` |
| `signed-v3.apk.bin` | v3 (and v2) | `92e54621c3c16b1c1b38c293c71b3a65156c4218d2030aa58d714cee1199387f` |

`dev-manifest.zip.bin` and `release-manifest.zip.bin` are ZIPs holding only
the compiled `AndroidManifest.xml` from this project's dev and release APKs
(rebuilt 2026-11-17 after the package rename), for reading the package name.
`aapt2 dump packagename` (build-tools 37.0.0) on the full APKs gave `dev.t342.quitlock.dev` and
`dev.t342.quitlock`.

`preflight/api36` and `preflight/api29` hold the output of `pm list users`,
`dumpsys account`, `dumpsys device_policy` and `dpm set-device-owner`
(with an extra user, with an owner already set, with an unknown admin),
captured on 2026-11-15 from the project's API 36 and API 29 emulators, which
have no accounts. Package names in them were rewritten from `org.quitlock.app`
after the rename on 2026-11-17; nothing else changed. See `docs/src/dev/platform-facts.md`, item 11. `api36/dpm-error-after-failure.txt`
was copied from the terminal, not redirected, when it showed up unasked.
