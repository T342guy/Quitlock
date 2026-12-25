/*
 * Making the payload of a QuitLock bundle, for a leader to sign or a member to
 * approve. The format is QuitLock's (docs/src/protocol/bundles.md); nothing
 * here adds to it.
 */
package org.quitlock.circle.protocol

import org.quitlock.core.Bytes
import org.quitlock.core.CanonicalJson
import org.quitlock.core.Json
import org.quitlock.core.Role

object Payloads {
    /** As long as QuitLock lets a change wait for a partner. */
    const val LIFETIME_MS = 7L * 24 * 60 * 60 * 1000

    /** Makes [key] a partner. It must be signed by that same key. */
    fun addPartner(device: Bytes, key: Bytes, now: Long): ByteArray =
        payload("key_add", device, now, jsonOf("public_key" to json(key.toHex()), "role" to json(Role.PARTNER.wire)))

    /** Replaces [current] with [proposed]. Naming the one it replaces ties it to what people were shown. */
    fun config(device: Bytes, current: Json.Obj, proposed: Json.Obj, now: Long): ByteArray =
        payload("config", device, now, jsonOf("config" to proposed, "replaces" to current))

    fun payload(type: String, device: Bytes, now: Long, body: Json.Obj, lifetimeMs: Long = LIFETIME_MS): ByteArray = CanonicalJson.encode(
        jsonOf(
            "body" to body, "device_id" to json(device.toHex()), "expires" to json(now + lifetimeMs),
            "seq" to json(now), "type" to json(type), "v" to json(1),
        )
    )
}
