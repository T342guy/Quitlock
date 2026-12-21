package org.quitlock.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The one-time move off CleanBrowsing's Family filter. */
class DnsMigrationTest {
    private class MemoryStore(var value: Enrolment) : EnrolmentStore {
        override fun load() = value
        override fun save(enrolment: Enrolment) {
            value = enrolment
        }
    }

    private class MemoryPending(var value: Pending? = null) : PendingStore {
        override fun loadPending() = value
        override fun savePending(pending: Pending?) {
            value = pending
        }
    }

    private object StillClock : Clock {
        override fun wallMs() = 1_800_000_000_000L
        override fun elapsedMs() = 5_000L
        override fun bootCount() = 1L
    }

    private fun config(host: String, fallback: String? = null, tier: DelayTier = DelayTier.LONG) =
        Config.DEFAULT.copy(dnsHost = host, dnsFallback = fallback, delayTier = tier).toJson()

    private fun dns(config: Json.Obj?) = Config.parse(config!!)!!.let { it.dnsHost to it.dnsFallback }

    @Test
    fun theOldFilterMovesToTheNewOneWithItsFallback() {
        val moved = assertNotNull(DnsMigration.migrate(config("family-filter-dns.cleanbrowsing.org")))
        assertEquals("family.cloudflare-dns.com" to "adult-filter-dns.cleanbrowsing.org", dns(moved))
        assertTrue(ConfigRulesV1.isValid(moved))
        // Only the DNS section changes.
        assertEquals(Config.parse(config("x.example.org"))!!.copy(dnsHost = "", dnsFallback = null), Config.parse(moved)!!.copy(dnsHost = "", dnsFallback = null))
    }

    @Test
    fun itsNameIsMatchedInAnyCase() {
        assertNotNull(DnsMigration.migrate(config("Family-Filter-DNS.CleanBrowsing.org")))
    }

    @Test
    fun otherFiltersAreLeftAlone() {
        for (host in listOf("adult-filter-dns.cleanbrowsing.org", "family.cloudflare-dns.com", "dns.example.org")) {
            assertNull(DnsMigration.migrate(config(host)), host)
        }
    }

    @Test
    fun aFallbackOfItsOwnIsKept() {
        val moved = DnsMigration.migrate(config("family-filter-dns.cleanbrowsing.org", fallback = "dns.example.org"))
        assertEquals("family.cloudflare-dns.com" to "dns.example.org", dns(moved))
        // One on the new filter's provider would be refused: nothing moves.
        assertNull(DnsMigration.migrate(config("family-filter-dns.cleanbrowsing.org", fallback = "security.cloudflare-dns.com")))
    }

    @Test
    fun unknownKeysStay() {
        val withUnknown = Json.Obj(config("family-filter-dns.cleanbrowsing.org").fields + ("future" to Json.Num(1)))
        assertEquals(Json.Num(1), DnsMigration.migrate(withUnknown)!!["future"])
    }

    @Test
    fun runMovesTheStoredConfigAndACountdownThatKeepsTheOldFilter() {
        val old = config("family-filter-dns.cleanbrowsing.org")
        val store = MemoryStore(Enrolment(config = old))
        val pendingStore = MemoryPending()
        val engine = DelayEngine(pendingStore, StillClock)
        // A shorter delay, counting down, made from the old config.
        val loosening = config("family-filter-dns.cleanbrowsing.org", tier = DelayTier.SHORT)
        engine.start(PendingKind.CONFIG, Json.Obj(mapOf("config" to loosening)), 60_000)
        val logged = mutableListOf<String>()

        val now = assertNotNull(DnsMigration.run(store, engine) { kind, _ -> logged += kind })

        assertEquals("family.cloudflare-dns.com", dns(store.value.config).first)
        assertEquals(now, store.value.config)
        val pending = assertNotNull(pendingStore.value)
        val pendingConfig = Config.parse(pending.data["config"] as Json.Obj)!!
        assertEquals("family.cloudflare-dns.com", pendingConfig.dnsHost)
        assertEquals(DelayTier.SHORT, pendingConfig.delayTier)
        assertEquals(60_000, pending.countdown.remainingMs)
        assertEquals(listOf("dns_migration", "config"), logged)

        // Once moved, running again changes nothing.
        assertNull(DnsMigration.run(store, engine) { kind, _ -> logged += kind })
        assertEquals(2, logged.size)
    }

    /** A countdown to the old filter from another one is the owner's own choice. */
    @Test
    fun aCountdownThatChoosesTheOldFilterIsLeftAlone() {
        val store = MemoryStore(Enrolment(config = config("dns.example.org")))
        val pendingStore = MemoryPending()
        val engine = DelayEngine(pendingStore, StillClock)
        val choosing = Json.Obj(mapOf("config" to config("family-filter-dns.cleanbrowsing.org")))
        engine.start(PendingKind.CONFIG, choosing, 60_000)

        assertNull(DnsMigration.run(store, engine, EventSink.NONE))
        assertEquals(choosing, pendingStore.value!!.data)
        assertEquals("dns.example.org", dns(store.value.config).first)
    }

    @Test
    fun aPhoneWithNoConfigHasNothingToMove() {
        val engine = DelayEngine(MemoryPending(), StillClock)
        assertNull(DnsMigration.run(MemoryStore(Enrolment()), engine, EventSink.NONE))
        assertFalse(engine.current() != null)
    }
}
