# Shared test vectors

These files are read by both test suites: the desktop library's tests (`desktop/core/tests/vectors.rs`) and the Kotlin tests (`android/core`, and `android/circle` for `circle.json`). The format of `bundles.json` is described in [Test vectors](../../docs/src/protocol/vectors.md).

| File | Contents |
|---|---|
| `bundles.json` | Bundles as received, the device state they arrive at, and the result the phone must give |
| `keys.json` | Public keys and key IDs of the test keys |
| `classifier.json` | Config pairs with the answer the tightening classifier must give, and configs with whether they are valid |
| `circle.json` | The messages between a phone and a group's own server, with names, addresses and the bundles the server makes |
| `wifi.json` | The Wi-Fi link: a probe and its reply, a handshake with fixed keys, and link certificates with the phone's verdict |

## Generating

`bundles.json` and `keys.json` are produced by `desktop/core/tests/vectors.rs`, `classifier.json` by `desktop/core/tests/classifier_vectors.rs`, where each case states its expected answer by hand, `wifi.json` by `desktop/core/tests/wifi_vectors.rs`, with fixed ephemeral keys for the handshake, and `circle.json` by `desktop/core/tests/circle_vectors.rs`. Ed25519 signatures are deterministic, so the output is reproducible byte for byte, and the same test fails if the files here differ from what it generates.

To regenerate after an intended change:

```
cd desktop
QUITLOCK_REGEN_VECTORS=1 cargo test -p quitlock-core --features circle --test vectors --test classifier_vectors --test wifi_vectors --test circle_vectors
```

Do not edit the JSON by hand. A vector changes only together with the protocol pages of the book (`docs/src/protocol/`).

## Test keys

No private key is stored in this repository. Each test key's 32-byte seed is the SHA-256 of the ASCII string `quitlock test vector key: <name>`, where `<name>` is the name in `keys.json`, or for the Wi-Fi link's X25519 keys a label such as `wifi phone static`. That makes the private keys public knowledge: they protect nothing and must never be enrolled on a real device.
