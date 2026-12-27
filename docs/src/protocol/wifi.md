---
title: "Wi-Fi link"
description: "The peer connection between a desktop program and the phone over the local network: finding the phone, the Noise handshake, the link certificate, and how frames travel."
---

The Wi-Fi link is a third transport beside the USB accessory and adb ([Connection protocol](sessions.md#transport)). It carries the same [frames](sessions.md#frames), and every change still arrives as a signed bundle, judged as over USB ([One way in](../design/invariants.md#one-way-in)). It is a peer connection between the phone and a computer on the same local network, with nothing in between ([No third-party services](../design/invariants.md#no-third-party-services)).

More than the device in hand can reach a phone on a network, so the phone identifies the computer before it answers anything: the computer must show a [link certificate](#link-certificate) signed by a key enrolled on that phone.

## When the phone listens

The phone listens only while all of these hold:

- Wi-Fi is turned on, by the phone's own switch or by a config that changed `connect.wifi` ([Connecting](../design/connecting.md#wi-fi)). It is off by default. The status says how it stands ([`wifi`](sessions.md#status-response));
- the phone has a device ID, so it is enrolled;
- a QuitLock screen is in front, or was less than 3 minutes ago, or a Wi-Fi connection is open.

It listens over IPv4 only:

- **TCP** on each of its private addresses (10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16) whose network has a broadcast address, and on no other address: never the wildcard address, a public address, or the carrier-grade NAT range 100.64.0.0/10. Wi-Fi, a hotspot and a wired network have one. Mobile data and VPNs, which can have a private address too, should not ([platform facts](../dev/platform-facts.md), item 43).
- **UDP** on the wildcard address, for probes, because Linux delivers broadcasts only to a socket bound to it. A probe from an address outside the private ranges gets no answer.

It closes a connection at once if it comes from outside the private ranges, or if three Wi-Fi connections are already open. A locked phone answers with a `BYE` saying `locked`, as on every transport ([Ending](sessions.md#ending)).

## Port

Port **45617**, for probes (UDP) and connections (TCP). If TCP port 45617 is taken on an address, the phone listens on a port the system picks there, and its reply to a probe names it.

## Finding the phone

A computer tries the address and port where it last reached the phone, then a probe. An address typed by the person is tried alone, instead of both.

**Probe** (computer to phone), 36 bytes:

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | ASCII `QLP1` |
| 4 | 16 | Nonce, random and new for each probe |
| 20 | 16 | The first 16 bytes of HMAC-SHA256, keyed with the phone's 16-byte device ID, over ASCII `probe` followed by the nonce |

The computer sends one to UDP port 45617 at the broadcast address of each of its networks with a private IPv4 address, and at 255.255.255.255, every half second for up to 3 seconds. Each time it uses a new nonce, since the phone answers one only once and that answer can be lost. A program that keeps looking for the phone searches at most once every 10 seconds.

**Reply** (phone to computer), 22 bytes, sent to the address and port the probe came from:

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | ASCII `QLR1` |
| 4 | 16 | The first 16 bytes of HMAC-SHA256, keyed with the device ID, over ASCII `reply`, the probe's nonce and the port |
| 20 | 2 | The TCP port, big-endian |

The phone answers only a probe that is exactly 36 bytes long, with the right magic and the tag of its own device ID (compared in constant time), from a private address, with a nonce it has not answered in the last 10 minutes, and while it has sent fewer than 20 replies in the current second. Anything else gets no answer. A computer accepts only a reply with the right tag for a nonce it sent, and connects to the address the reply came from.

The device ID is not secret: it is in every bundle and in the hello. The probe keeps the phone silent to anyone who does not know it, so the phone does not show on a network as QuitLock. It proves nothing about the computer; the handshake does.

## Handshake

The computer opens a TCP connection and runs **Noise_XX_25519_ChaChaPoly_SHA256** (the Noise Protocol Framework, revision 34), as the initiator:

```
-> e
<- e, ee, s, es
-> s, se
```

- **Prologue:** ASCII `QuitLock wifi 1` (15 bytes), then the phone's 16-byte device ID. A handshake meant for another phone fails.
- **Framing:** every handshake and transport message on the TCP connection is preceded by its length in two bytes, big-endian. A message is at most 65535 bytes.
- **Message 1:** 32 bytes, with an empty payload.
- **Message 2:** 96 bytes, with an empty payload.
- **Message 3:** the computer's static key and, as its payload, the computer's [link certificate](#link-certificate).
- **The phone's static key** is an X25519 key the phone makes the first time it needs one and keeps in its private storage, out of backups. Its public key is the hello's `wifi_key` ([Hello](sessions.md#hello)). A computer remembers it when it is set up, and takes a new one only from a connection over a cable. If a phone answering for that device ID shows another key in message 2, the computer ends the connection before sending message 3, so its certificate never reaches the wrong phone.
- The phone rejects a Diffie-Hellman result of all zeros, and ends a connection whose handshake has not finished within 10 seconds.

## Link certificate

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | ASCII `QLL1` |
| 4 | 2 | `payload_len`, big-endian, at most 512 |
| 6 | `payload_len` | Payload: [canonical JSON](bundles.md#canonical-json) |
| then | 32 | Key ID of the signing key |
| | 64 | Ed25519 signature |

Nothing follows the signature. The payload is an object with exactly these keys:

| Key | Value |
|---|---|
| `device_id` | The phone's device ID, 32 lowercase hex characters |
| `expires` | Unix milliseconds |
| `issued` | Unix milliseconds |
| `link_key` | The computer's Noise static public key, 64 lowercase hex characters |
| `type` | `wifi_link` |
| `v` | `1` |

The signature covers the 22-byte prefix `QuitLock wifi link v1` followed by one zero byte, then the payload bytes exactly as they appear. The prefix differs from a bundle's, so neither kind of signature can stand for the other. A signature whose S value is not reduced is rejected, as for bundles.

The phone checks a certificate in this order, and the first check that fails gives the code:

1. The form above, the payload's keys, `type` and `v`: `malformed`.
2. `device_id` is this phone's: `wrong_device`.
3. `link_key` is the static key the handshake just proved: `key_mismatch`.
4. The key ID names an owner or partner key enrolled on the phone: `unknown_key`.
5. The signature is valid for that key: `bad_signature`.
6. `issued` is at most 5 minutes after the phone's clock: `not_yet`.
7. `expires` is after the phone's clock: `expired`.
8. `expires` − `issued` is at most 400 days: `too_long`.
9. `issued` is not before the time kept by **Forget computers on Wi-Fi**: `forgotten`.

When a check fails, the phone sends one `BYE` with the reason `not_linked`, encrypted as below, and closes the connection. It makes the same checks again before it answers each request or bundle, so a computer that is connected when it is forgotten, or when its key is removed, is cut off the same way. The codes appear only in the [shared vectors](vectors.md) and the phone's developer log; the computer learns only that it is not linked.

A certificate is not a bundle: it changes nothing on the phone, so it needs no sequence number. It stops working when it expires, when its key is removed, or when a re-pair replaces every key. The desktop programs make one for 365 days when a person sets up Wi-Fi on a computer, which needs that person's key unlocked once, and make a new one when the key is unlocked in the last 30 days.

**Forget computers on Wi-Fi**, in the phone's Settings, records the time, and every certificate issued before it stops working. The time kept is the phone's clock, or one millisecond after the newest `issued` the phone has admitted, whichever is later: a computer whose clock runs ahead would otherwise outlast it. It needs no approval, since it only takes access away.

A computer that gets `not_linked` stops trying that phone until a person sets it up again or gives its address. It asks for a cable, and does not delete anything by itself.

## After the handshake

The two transport keys come from the handshake's `Split()`: the first for messages from the computer, the second for messages from the phone, each with nonces counting from 0. The byte stream of [frames](sessions.md#frames) travels in transport messages, split anywhere, with at most 65519 bytes of plaintext in each. A message that does not decrypt ends the connection.

From there the connection runs exactly as over USB: the phone sends the hello (or a `BYE`), then answers requests and bundles. It ends with a `BYE`, or when either side closes the TCP connection. The phone closes a connection that has carried nothing for 5 minutes.
