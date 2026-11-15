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
