package org.quitlock.core

import dev.t342.tracemark.logger

/** The developer log (docs/src/dev/debugging.md). */
private val trace = logger("core.DnsMigration")

/**
 * The one-time move off CleanBrowsing's Family filter, the default up to
 * 1.0.0-rc2, which blocked more than adult sites. It changes the config
 * without a bundle or a delay, an exception the owner made for this one
 * update (docs/src/dev/decisions.md, "Moving phones to the new filters (2026-12-20)")
 * to docs/src/design/invariants.md, "One way in", and
 * docs/src/design/invariants.md, "Loosening waits, tightening is immediate".
 * The app runs it once, at the first start of a version that has it.
 *
 * The hosts are written out here, not taken from [Defaults]: this moves
 * from one fixed filter to another, whatever later defaults are.
 */
object DnsMigration {
    const val OLD_HOST = "family-filter-dns.cleanbrowsing.org"
    const val NEW_HOST = "family.cloudflare-dns.com"
    const val NEW_FALLBACK = "adult-filter-dns.cleanbrowsing.org"

    /**
     * [config] on the new filter, with the new fallback unless it has one
     * already, or null when it does not use the old filter. Everything else,
     * unknown keys included, stays as it was. A fallback of its own on the
     * new filter's provider would make the config invalid, so such a config
     * is left alone.
     */
    fun migrate(config: Json.Obj): Json.Obj? {
        val dns = config["dns"] as? Json.Obj ?: return null
        val host = (dns["provider_host"] as? Json.Str)?.value ?: return null
        if (!host.equals(OLD_HOST, ignoreCase = true)) return null
        val fallback = (dns["fallback_host"] as? Json.Str)?.value
        if (fallback != null && Hostnames.sameProvider(NEW_HOST, fallback)) return null
        val moved = dns.fields + ("provider_host" to Json.Str(NEW_HOST)) +
            (if (fallback == null) mapOf("fallback_host" to Json.Str(NEW_FALLBACK)) else emptyMap())
        return Json.Obj(config.fields + ("dns" to Json.Obj(moved)))
    }

    /**
     * Move the stored config off the old filter, and a config change
     * counting down that keeps it, so the change does not bring it back when
     * it applies. A countdown that moves to the old filter from another is
     * the owner's own choice, and is left alone, as is a change waiting for
     * approval, which is signed as it is. Logs `dns_migration` and the new
     * `config`. Returns the config now in force when it moved, else null.
     *
     * The caller holds the bundle processor's lock, enforces the result and
     * remembers that this has run. Running it again changes nothing.
     */
    fun run(store: EnrolmentStore, engine: DelayEngine, log: EventSink): Json.Obj? {
        val enrolment = store.load()
        val config = enrolment.config ?: return null
        val moved = migrate(config) ?: return null
        val pending = engine.current()
        val pendingConfig = pending?.takeIf { it.kind == PendingKind.CONFIG }?.data?.get("config") as? Json.Obj
        val pendingMoved = pendingConfig?.let(::migrate)
        if (pending != null && pendingMoved != null) {
            engine.replaceData(Json.Obj(pending.data.fields + ("config" to pendingMoved)))
        }
        store.save(enrolment.copy(config = moved))
        val fallback = ((moved["dns"] as Json.Obj)["fallback_host"] as Json.Str).value
        trace.info("moved off the old default DNS filter", "to" to NEW_HOST, "fallback" to fallback, "countdown_too" to (pendingMoved != null))
        log.record(
            "dns_migration",
            mapOf(
                "from" to Json.Str(OLD_HOST), "to" to Json.Str(NEW_HOST), "fallback" to Json.Str(fallback),
                "countdown" to Json.Bool(pendingMoved != null),
            ),
        )
        log.record("config", mapOf("config" to moved))
        return moved
    }
}
